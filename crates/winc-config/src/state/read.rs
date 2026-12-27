//! 状态文件的读取：把 `state.json` 的内容读成 [`State`]。
//!
//! 各项读出来后先做范围与类型的检查，不合格的丢掉，其余照常读入。

use super::*;

impl State {
    /// 解析状态文件内容；格式错误或顶层不是对象时返回 `None`。
    pub(super) fn try_parse(text: &str) -> Option<State> {
        let root = Json::parse(text)?;
        let root = root.as_object()?;

        let paths = |value: Option<&Json>| -> Vec<PathBuf> {
            value
                .and_then(Json::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Json::as_str)
                        .filter(|s| !s.is_empty())
                        .map(PathBuf::from)
                        .collect()
                })
                .unwrap_or_default()
        };

        let mut recent = Vec::new();
        for path in paths(root.get("recent")) {
            if !recent.contains(&path) && recent.len() < MAX_RECENT {
                recent.push(path);
            }
        }
        let mut recent_files = Vec::new();
        for path in paths(root.get("recentFiles")) {
            if !recent_files.contains(&path) && recent_files.len() < MAX_RECENT_FILES {
                recent_files.push(path);
            }
        }

        let mut earlier = Vec::new();
        let badges = root
            .get("badges")
            .and_then(Json::as_object)
            .map(|items| {
                items
                    .iter()
                    .filter_map(|(path, color)| {
                        let color = color.as_number().filter(|n| n.fract() == 0.0)?;
                        Some((PathBuf::from(path), color as usize))
                    })
                    .collect()
            })
            .unwrap_or_default();

        let tool_choices = root
            .get("toolChoices")
            .and_then(Json::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(|item| {
                let item = item.as_object()?;
                let folder = item.get("folder")?.as_str().filter(|f| !f.is_empty())?;
                Some((PathBuf::from(folder), item.get("run")?.as_bool()?))
            })
            .take(MAX_TOOL_CHOICES)
            .collect();

        let approved_commands = root
            .get("approvedCommands")
            .and_then(Json::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(|item| {
                let item = item.as_object()?;
                let folder = item.get("folder")?.as_str().filter(|f| !f.is_empty())?;
                let command = item.get("command")?.as_str()?;
                Some((PathBuf::from(folder), command.to_owned()))
            })
            .take(MAX_TOOL_CHOICES)
            .collect();

        let approved_plugins = read_approved_plugins(root);
        let plugin_sources = read_plugin_sources(root);
        let plugin_trees = read_plugin_trees(root, &plugin_sources);
        let plugin_updates = read_plugin_updates(root);
        let plugin_inputs = read_plugin_inputs(root, "pluginInputs");
        let plugin_settings = read_plugin_inputs(root, "pluginSettings");

        // 指纹是 64 位，存成十六进制字符串：JSON 的数字按 f64 读，精度不够，装不下。
        let trusted_repos = root
            .get("trustedRepos")
            .and_then(Json::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(|item| {
                let item = item.as_object()?;
                let folder = item.get("folder")?.as_str().filter(|f| !f.is_empty())?;
                let fingerprint =
                    u64::from_str_radix(item.get("fingerprint")?.as_str()?, 16).ok()?;
                Some((PathBuf::from(folder), fingerprint))
            })
            .take(MAX_TOOL_CHOICES)
            .collect();

        let remote_keys = root
            .get("remoteKeys")
            .and_then(Json::as_object)
            .map(|items| {
                (items.iter())
                    .filter_map(|(target, key)| Some((target.clone(), key.as_str()?.to_owned())))
                    .filter(|(_, key)| !key.is_empty())
                    .collect()
            })
            .unwrap_or_default();

        let vim_marks = vim_marks(root);
        let vim_commands = vim_history(root, "vimCommands");
        let vim_searches = vim_history(root, "vimSearches");

        let mut state = State {
            recent,
            recent_files,
            badges,
            tool_choices,
            approved_commands,
            approved_plugins,
            plugin_sources,
            plugin_trees,
            plugin_updates,
            community_plugins_allowed: root
                .get("communityPluginsAllowed")
                .and_then(Json::as_bool)
                .unwrap_or(false),
            language_plugins: root
                .get("languagePlugins")
                .and_then(Json::as_array)
                .map(|ids| (ids.iter().filter_map(Json::as_str).map(str::to_owned)).collect()),
            plugin_inputs,
            plugin_settings,
            file_pages_off: read_file_pages_off(root),
            file_page_defaults: file_pages::defaults(root, "filePageDefaults"),
            preview_defaults: file_pages::defaults(root, "previewDefaults"),
            trusted_repos,
            remote_keys,
            vim_marks,
            vim_commands,
            vim_searches,
            ..State::default()
        };
        state.lsp.approved = root
            .get("lspApproved")
            .and_then(Json::as_array)
            .unwrap_or_default()
            .iter()
            .filter_map(Json::as_str)
            .map(str::to_owned)
            .collect();
        let project_paths = |key| {
            root.get(key)
                .and_then(Json::as_array)
                .unwrap_or_default()
                .iter()
                .filter_map(Json::as_str)
                .map(PathBuf::from)
                .collect()
        };
        state.lsp.ignored = project_paths("lspIgnored");
        state.lsp.disabled = project_paths("lspDisabled");
        // 目录的现场：没有记目录的不认。
        let folder_session = |value: &Json, earlier: &mut Vec<_>| {
            let folder = value.get("folder")?.as_str().filter(|f| !f.is_empty())?;
            read_session(value, PathBuf::from(folder), earlier)
        };
        state.standalone = root
            .get("standalone")
            .and_then(|value| read_session(value, PathBuf::new(), &mut earlier))
            .filter(|session| !session.tabs.is_empty());
        let sessions = root.get("sessions").and_then(Json::as_array);
        for s in (sessions.unwrap_or_default().iter())
            .filter_map(|value| folder_session(value, &mut earlier))
        {
            if !state.sessions.iter().any(|old| old.folder == s.folder)
                && state.sessions.len() < MAX_SESSIONS
            {
                state.sessions.push(s);
            }
        }
        state.last = root
            .get("last")
            .and_then(Json::as_str)
            .filter(|s| !s.is_empty())
            .map(PathBuf::from);
        // 旧版曾默认排成树，只记录选了平铺（`commitFlat`）；默认平铺后该项不再读入。
        state.commit_tree = root
            .get("commitTree")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        state.commit_sort = root
            .get("commitSort")
            .and_then(Json::as_str)
            .unwrap_or_default()
            .to_owned();
        state.commit_all_repositories = root.get("commitAllRepositories").and_then(Json::as_bool);
        state.log_branches = root.get("logBranches").and_then(Json::as_bool);
        state.log_details = root.get("logDetails").and_then(Json::as_bool);
        state.log_files_tree = root.get("logFilesTree").and_then(Json::as_bool);
        state.diff_files_tree = root.get("diffFilesTree").and_then(Json::as_bool);
        state.search_tree = (root.get("searchTree").and_then(Json::as_bool)).unwrap_or(false);
        state.log_columns = (root.get("logColumns").and_then(Json::as_array)).map(|columns| {
            let names = columns.iter().filter_map(Json::as_str);
            names.map(str::to_owned).collect()
        });
        state.commit_messages = (root.get("commitMessages").and_then(Json::as_array))
            .unwrap_or_default()
            .iter()
            .filter_map(Json::as_str)
            .filter(|m| !m.is_empty())
            .take(MAX_COMMIT_MESSAGES)
            .map(str::to_owned)
            .collect();
        state.search_history = (root.get("searchHistory").and_then(Json::as_array))
            .unwrap_or_default()
            .iter()
            .filter_map(Json::as_str)
            .filter(|q| !q.is_empty())
            .take(MAX_COMMIT_MESSAGES)
            .map(str::to_owned)
            .collect();
        state.search_panel_right = root.get("searchPanelRight").and_then(Json::as_bool);
        state.commit_check_todo = root.get("commitCheckTodo").and_then(Json::as_bool) == Some(true);
        state.commit_reformat = root.get("commitReformat").and_then(Json::as_bool) == Some(true);
        state.commit_fix = root.get("commitFix").and_then(Json::as_bool) == Some(true);
        state.pdf_thumbnails_hidden = root
            .get("pdfThumbnailsHidden")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        state.pdf_original_colors =
            root.get("pdfOriginalColors").and_then(Json::as_bool) == Some(true);
        state.markdown_toc_pinned =
            root.get("markdownTocPinned").and_then(Json::as_bool) == Some(true);
        state.markdown_toc_width = widths::read(root, "markdownTocWidth");
        state.markdown_code_nowrap =
            root.get("markdownCodeNowrap").and_then(Json::as_bool) == Some(true);
        state.vim_keys_noticed = root.get("vimKeysNoticed").and_then(Json::as_bool) == Some(true);
        state.recent_languages = (root.get("recentLanguages").and_then(Json::as_array))
            .unwrap_or_default()
            .iter()
            .filter_map(Json::as_str)
            .take(Self::RECENT_LANGUAGES)
            .map(str::to_owned)
            .collect();
        state.stay_outside_applications = root
            .get("stayOutsideApplications")
            .and_then(Json::as_bool)
            .unwrap_or(false);
        state.panel_width = widths::read(root, "panelWidth");
        state.plugin_panel_width = widths::read(root, "pluginPanelWidth");
        state.section_heights = sections::read_heights(root.get("sectionHeights"));
        state.panel_sizes = PanelSizes::read(root);
        state.window = root
            .get("window")
            .and_then(Json::as_object)
            .and_then(window_frame);
        state.settings_window = root
            .get("settingsWindow")
            .and_then(Json::as_object)
            .and_then(window_frame);
        state.settings_view = root
            .get("settingsView")
            .and_then(Json::as_object)
            .and_then(settings_view);
        state.setup_pending = root.get("setupPending").and_then(Json::as_bool) == Some(true);
        state.version = root
            .get("version")
            .and_then(Json::as_str)
            .filter(|v| !v.is_empty())
            .map(str::to_owned);
        state.preview_modes = preview_modes(root.get("previewMode"));
        // 一个窗口开着的工作区：开了哪些项目、顺序如何、当时打开的是哪一个。
        state.workspaces = root
            .get("workspaces")
            .map(workspace_set)
            .unwrap_or_default();
        for set in workspace_sets(root.get("otherWindows")) {
            if !state.others.contains(&set) && state.others.len() < MAX_SESSIONS {
                state.others.push(set);
            }
        }
        for path in paths(root.get("signOffRepos")) {
            if !state.sign_off_repos.contains(&path) {
                state.sign_off_repos.push(path);
            }
        }
        state.favorite_branches = favorite_branches(root.get("favoriteBranches"));
        state.changelists = changelists::read_changelists(root.get("changelists"));

        // 旧格式只记单个 `session`，即上次退出时的目录。
        if let Some(old) =
            (root.get("session")).and_then(|value| folder_session(value, &mut earlier))
            && state.sessions.is_empty()
        {
            state.last = Some(old.folder.clone());
            state.sessions.push(old);
        }

        // 早先记在现场里的阅读位置排在后面：已有记录的文件以新的为准。
        state.places = read_file_places(root.get("places"));
        for (path, view) in earlier {
            let known = state.places.iter().any(|(file, _)| *file == path);
            if !known && state.places.len() < MAX_PLACES {
                let view = Some(view);
                state.places.push((path, FilePlace { text: None, view }));
            }
        }
        state.read_recent_details(root);
        // 旧文件和手工修改过的文件里，颜色可能缺失、重复或越界；读入后统一理顺。
        state.assign_badges();
        Some(state)
    }
}
