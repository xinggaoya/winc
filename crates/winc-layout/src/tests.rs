//! `layout` 的测试：折行时标点的处理。

use super::*;
use winc_config::Panel;

/// 按测试用的参数计算布局：左栏放着文件树，右栏空着。
#[allow(clippy::too_many_arguments)]
fn compute(
    width: f32,
    height: f32,
    panel_width: f32,
    shown: f32,
    search_rows: (f32, f32),
    picker_rows: usize,
    gutter_width: f32,
    status_height: f32,
) -> Layout {
    compute_with(
        width,
        height,
        panel_width,
        shown,
        search_rows,
        picker_rows,
        0.0,
        gutter_width,
        status_height,
        0.0,
    )
}

/// 同 [`compute`]，另外给出全局搜索卡片的高度（0 为没有卡片）和左端窗口按钮的右端位置。
#[allow(clippy::too_many_arguments)]
fn compute_with(
    width: f32,
    height: f32,
    panel_width: f32,
    shown: f32,
    search_rows: (f32, f32),
    picker_rows: usize,
    search_height: f32,
    gutter_width: f32,
    status_height: f32,
    left_end: f32,
) -> Layout {
    Layout::compute(
        width,
        height,
        panel_width,
        shown,
        0.0,
        0.0,
        &[Panel::Files],
        &[],
        search_rows,
        picker_rows,
        search_height,
        gutter_width,
        status_height,
        (left_end, 0),
    )
}

/// 条件区（标题行到统计行）的高度必须等于卡片里结果列表上沿的位置：
/// 卡片高度按它算，卡片内部的几何也按同一套数算，两者不能打架。
#[test]
fn the_chrome_height_matches_the_parts() {
    for replace in [0.0_f32, 0.5, 1.0] {
        for details in [0.0_f32, 1.0] {
            for summary in [false, true] {
                let rect = Rect::new(0.0, 0.0, 720.0, 400.0);
                let parts = PanelParts::new(rect, replace, details, summary, (24.0, 24.0), true);
                let chrome = PanelParts::chrome(replace, details, summary, (24.0, 24.0));
                assert_eq!(
                    parts.results.y - rect.y,
                    chrome,
                    "replace={replace} details={details} summary={summary}"
                );
            }
        }
    }
}

/// 全局搜索卡片浮在编辑区顶部居中，宽度不超过编辑区；高度为 0 时没有卡片。
#[test]
fn the_search_card_sits_at_the_top_of_the_editor() {
    let layout = compute(
        1000.0,
        600.0,
        260.0,
        1.0,
        (0.0, 0.0),
        0,
        40.0,
        STATUS_HEIGHT,
    );
    assert_eq!(layout.search_card, Rect::default());

    let layout = compute_with(
        1000.0,
        600.0,
        260.0,
        1.0,
        (0.0, 0.0),
        0,
        320.0,
        40.0,
        STATUS_HEIGHT,
        0.0,
    );
    let card = layout.search_card;
    assert_eq!(card.y, layout.editor.y + 8.0);
    assert_eq!(card.h, 320.0);
    assert!(card.x >= layout.editor.x && card.right() <= layout.editor.right());
    // 宽度以编辑区为基准：编辑区窄时卡片跟着收窄。
    assert_eq!(card.w, SEARCH_DIALOG_WIDTH.min(layout.editor.w - 48.0));
}

/// 结束标点不放在行首，开始括号不留在行尾；每个字符按 1 个单位宽计算。
#[test]
fn wrapped_text_keeps_punctuation_with_its_neighbours() {
    for (text, width, lines) in [
        ("你好，世界。", 2.0, &["你", "好，", "世", "界。"][..]),
        ("运行（测试）完成", 3.0, &["运行", "（测", "试）完", "成"]),
        (
            "已开启「Python」插件",
            9.0,
            &["已开启", "「Python」插", "件"],
        ),
    ] {
        let wrapped = wrap::wrap_text(text, width, |s| s.chars().count() as f32);
        assert_eq!(wrapped, lines, "{text}");
    }
}

#[test]
fn picker_rows_are_drawn_where_they_are_clicked() {
    let card = Rect::new(
        100.0,
        50.0,
        560.0,
        BAR_HEIGHT + 5.0 * PICKER_ROW + 2.0 * PICKER_PAD,
    );
    let parts = PickerParts::new(card);
    // 第一条与输入框之间、最后一条与卡片底边之间都留有 `PICKER_PAD` 的空白。
    assert_eq!(parts.row(0, 0.0).y, card.y + BAR_HEIGHT + PICKER_PAD);
    assert_eq!(parts.row(4, 0.0).bottom(), card.bottom() - PICKER_PAD);

    // 滚动 2.5 行：第 2 条（从 0 起）只露出下半截，贴着列表顶边；第 7 条只露出上半截。
    let scroll = 2.5 * PICKER_ROW;
    assert_eq!(parts.visible(scroll, 100), 2..8);
    assert_eq!(parts.row(2, scroll).y, parts.list.y - PICKER_ROW / 2.0);
    assert_eq!(parts.row(3, scroll).y, parts.list.y + PICKER_ROW / 2.0);

    // 每一条结果的绘制位置，点击其中点时命中的就是该条。
    for index in parts.visible(scroll, 100) {
        let row = parts.row(index, scroll).intersect(parts.list);
        assert_eq!(parts.row_at(row.y + row.h / 2.0, scroll), Some(index));
    }
    assert_eq!(parts.row_at(parts.list.y - 1.0, scroll), None);
    assert_eq!(parts.row_at(parts.list.bottom(), scroll), None);

    // 结果比列表短时只到最后一条。
    assert_eq!(parts.visible(0.0, 3), 0..3);
    assert_eq!(parts.visible(0.0, 0), 0..0);
}

#[test]
fn scroll_to_show_moves_only_as_far_as_needed() {
    // 可见范围 100..200。
    assert_eq!(scroll_to_show(100.0, 120.0, 140.0, 100.0), 100.0);
    assert_eq!(scroll_to_show(100.0, 80.0, 100.0, 100.0), 80.0);
    assert_eq!(scroll_to_show(100.0, 190.0, 210.0, 100.0), 110.0);
}

#[test]
fn thumb_spans_track_from_top_to_bottom() {
    let track = Rect::new(0.0, 100.0, 10.0, 200.0);
    assert!(scrollbar_thumb(track, 0.0, 150.0).is_none());

    // 滑块的活动范围比轨道两端各短 `SCROLLBAR_END`，长度按「可见 / 内容」的比例分配。
    let room = 200.0 - 2.0 * SCROLLBAR_END;
    let top = scrollbar_thumb(track, 0.0, 800.0).unwrap();
    let bottom = scrollbar_thumb(track, 600.0, 800.0).unwrap();
    assert_eq!(top.y, 100.0 + SCROLLBAR_END);
    assert_eq!(top.h, room / 4.0);
    assert_eq!(bottom.bottom(), 300.0 - SCROLLBAR_END);

    // 水平的滑块贴着下边。内容放得下时没有滑块。
    let wide = Rect::new(0.0, 100.0, 200.0, 400.0);
    assert!(hscrollbar_thumb(wide, 0.0, 150.0).is_none());

    // 滑块的长度按「可见宽度 / 内容宽度」的比例计算。
    let left = hscrollbar_thumb(wide, 0.0, 400.0).unwrap();
    assert_eq!((left.x, left.w), (SCROLLBAR_END, room / 2.0));
    assert_eq!(hscrollbar_thumb(wide, 0.0, 200.0), None);
    // 紧贴着下边，只留 `SCROLLBAR_INSET`。
    assert_eq!(left.bottom(), 500.0 - SCROLLBAR_INSET);

    // 滚动量最大为「内容宽度减文件树的宽度」，滚到底时滑块右端停在活动范围的右端。
    let end = hscrollbar_thumb(wide, 200.0, 400.0).unwrap();
    assert_eq!(end.right(), 200.0 - SCROLLBAR_END);

    // 拖动按同样的比例：点在滑块左端，拖到滑块贴住右端时滚到底。
    assert_eq!(
        scroll_for_thumb(0.0, 200.0, end.w, 100.0, 0.0, 200.0),
        200.0
    );
    assert_eq!(
        scroll_for_thumb(100.0, 200.0, 50.0, 400.0, 0.0, 600.0),
        600.0
    );
    assert_eq!(scroll_for_thumb(100.0, 200.0, 50.0, 100.0, 0.0, 600.0), 0.0);
}

#[test]
fn tree_tools_end_at_header_right() {
    let header = Rect::new(0.0, 40.0, 260.0, 32.0);
    let (tools, more) = tree_tools(header, 90.0);
    assert!(more.is_none());
    assert_eq!(tools.len(), 5);
    assert_eq!(tools[4].0.right(), 252.0);
    assert_eq!(tools[0].1, TreeTool::NewFile);
    assert!(
        tools
            .windows(2)
            .all(|w| w[0].0.right() + BUTTON_GAP == w[1].0.x)
    );
}

#[test]
fn tree_tools_fold_from_the_right_into_more() {
    let header = Rect::new(0.0, 40.0, 260.0, 32.0);
    let right = header.right() - 8.0;

    // 每少一个格子收起一个，从右往左收：定位最先进「⋯」，新建文件最后。
    for (room, kept) in [(4, 3), (3, 2), (2, 1), (1, 0)] {
        let name_right = right - room as f32 * (BUTTON_SMALL + BUTTON_GAP) + BUTTON_GAP;
        let (tools, more) = tree_tools(header, name_right);
        let more = more.unwrap();
        assert_eq!(tools.len(), kept);
        assert_eq!(more.right(), right);
        assert!(
            tools
                .iter()
                .all(|(r, _)| r.x >= name_right && r.right() <= more.x)
        );
        let order: Vec<_> = tools.iter().map(|&(_, t)| t).collect();
        assert_eq!(order, TreeTool::ALL[..kept]);
        assert_eq!(folded_tools(kept), &TreeTool::ALL[kept..]);
    }

    // 一个格子都没有：工具栏整个不画，项目名优先。
    let (tools, more) = tree_tools(header, right - 10.0);
    assert!(tools.is_empty() && more.is_none());
}

#[test]
fn folding_tools_slide_into_more() {
    let header = Rect::new(0.0, 40.0, 260.0, 32.0);
    let right = header.right() - 8.0;
    let step = BUTTON_SMALL + BUTTON_GAP;

    // 停下来时与终点布局一致：全部显示，或者留三个加「⋯」。
    let (all, _) = tree_tools(header, 0.0);
    let (tools, more) = folding_tools(header, &[1.0; 5], 0.0);
    assert!(more.is_none());
    assert_eq!(
        tools.iter().map(|&(r, t, _)| (r, t)).collect::<Vec<_>>(),
        all
    );
    let (kept, end_more) = tree_tools(header, right - 4.0 * step + BUTTON_GAP);
    let (tools, more) = folding_tools(header, &[1.0, 1.0, 1.0, 0.0, 0.0], 1.0);
    assert_eq!(more, end_more);
    assert_eq!(
        tools.iter().map(|&(r, t, _)| (r, t)).collect::<Vec<_>>(),
        kept
    );

    // 收到一半：定位原本就在「⋯」那一格，和「⋯」叠在一起交替淡入淡出；全部折叠往右挪向
    // 「⋯」；左边的按钮跟着右移，但还没到终点。
    let (tools, more) = folding_tools(header, &[1.0, 1.0, 1.0, 0.5, 0.5], 0.5);
    let more = more.unwrap();
    assert_eq!(tools.len(), 5);
    assert_eq!(tools[4].0.x, more.x);
    let collapse = tools[3].0;
    assert!(collapse.x > all[3].0.x && collapse.x < more.x);
    assert!(tools[0].0.x > all[0].0.x && tools[0].0.x < kept[0].0.x);

    // 快收完时，全部折叠也几乎叠在「⋯」上。
    let (tools, _) = folding_tools(header, &[1.0, 1.0, 1.0, 0.01, 0.01], 1.0);
    assert!((tools[3].0.x - more.x).abs() < 1.0);
}

#[test]
fn the_sidebar_toggle_stays_next_to_the_traffic_lights() {
    // 侧栏展开、收起、动画途中，开关都在同一个位置：图标可见的左边缘与红绿灯右端相隔
    // `LEFT_BUTTONS_GAP`；macOS 26 的红绿灯右端是 80。
    let layouts = [1.0, 0.5, 0.1, 0.0].map(|shown| {
        compute_with(
            1000.0,
            600.0,
            260.0,
            shown,
            (0.0, 0.0),
            0,
            0.0,
            40.0,
            STATUS_HEIGHT,
            TRAFFIC_LIGHTS_END,
        )
    });
    for l in &layouts {
        assert_eq!(l.sidebar_button, layouts[0].sidebar_button);
    }
    let toggle = layouts[0].sidebar_button.x + (BUTTON - SIDEBAR_WIDTH) / 2.0;
    if cfg!(target_os = "macos") {
        assert_eq!(TRAFFIC_LIGHTS_END, 80.0);
        assert_eq!(toggle, 80.0 + LEFT_BUTTONS_GAP);
    }

    // 侧栏收起时标签从开关右边开始。
    let closed = layouts[3];
    assert_eq!(closed.tabs.x - closed.sidebar_button.right(), TAB_GAP);
}

#[test]
fn hidden_sidebar_moves_button_next_to_traffic_lights() {
    let layout = compute(
        1000.0,
        600.0,
        260.0,
        0.0,
        (0.0, 0.0),
        0,
        40.0,
        STATUS_HEIGHT,
    );
    assert!(layout.sidebar.right() <= 0.0);
    assert_eq!(layout.editor.x, ISLAND_MARGIN);
    assert_eq!(layout.sidebar_button.x, first_button_x(SIDEBAR_WIDTH, 0.0));
    assert!(layout.tabs.x > layout.sidebar_button.right());
    // 顶栏右端不放按钮，标签栏延伸到编辑区卡片的右端，只留出边距。
    assert_eq!(layout.tabs.right(), layout.top_bar.right() - 8.0);
    assert_eq!(
        layout.top_bar.right(),
        layout.window.right() - ISLAND_MARGIN
    );
    assert_eq!(layout.editor.bottom(), layout.status.y);
}

#[test]
fn sidebar_slides_during_animation() {
    let open = compute(
        1000.0,
        600.0,
        260.0,
        1.0,
        (0.0, 0.0),
        0,
        40.0,
        STATUS_HEIGHT,
    );
    let half = compute(
        1000.0,
        600.0,
        260.0,
        0.5,
        (0.0, 0.0),
        0,
        40.0,
        STATUS_HEIGHT,
    );
    let tiny = compute(
        1000.0,
        600.0,
        260.0,
        0.1,
        (0.0, 0.0),
        0,
        40.0,
        STATUS_HEIGHT,
    );
    let closed = compute(
        1000.0,
        600.0,
        260.0,
        0.0,
        (0.0, 0.0),
        0,
        40.0,
        STATUS_HEIGHT,
    );

    // 侧栏卡片保持原宽滑出，与编辑区卡片之间始终隔 `ISLAND_GAP`。
    let card_w = 260.0 - ISLAND_MARGIN - ISLAND_GAP / 2.0;
    assert_eq!(
        (half.sidebar.w, half.sidebar.right()),
        (card_w, 130.0 - ISLAND_GAP / 2.0)
    );
    assert_eq!(half.editor.x - half.sidebar.right(), ISLAND_GAP);
    assert_eq!(half.splitter.w, 0.0);
    assert!(open.splitter.w > 0.0);

    // 开关不动；标签始终在开关右侧，位置不跳变。
    assert_eq!(tiny.sidebar_button.x, closed.sidebar_button.x);
    for l in [open, half, tiny, closed] {
        assert!(l.tabs.x >= l.sidebar_button.right() + TAB_GAP);
        assert!(l.tabs.x >= l.editor.x + TAB_INSET);
    }
    assert!(open.tabs.x > half.tabs.x && half.tabs.x > closed.tabs.x);
}

#[test]
fn dragging_the_splitter_keeps_the_sidebar_in_place() {
    // 拖动分隔条时宽度带小数（来自鼠标位置）。侧栏卡片的左边缘始终离窗口左边缘
    // `ISLAND_MARGIN`，右边缘与编辑区卡片相隔 `ISLAND_GAP`，都在整像素上；宽度逐步增大时编辑区
    // 只向右移动，不会回跳。
    let mut last = 0.0;
    for i in 0..=40 {
        let width = 260.0 + i as f32 * 0.125;
        let l = compute(
            1000.0,
            600.0,
            width,
            1.0,
            (0.0, 0.0),
            0,
            40.0,
            STATUS_HEIGHT,
        );
        for rect in [l.sidebar, l.sidebar_header, l.tree] {
            assert_eq!(rect.x, ISLAND_MARGIN, "{width}");
        }
        assert_eq!(l.sidebar.right() + ISLAND_GAP, l.editor.x, "{width}");
        assert_eq!(l.editor.x, l.editor.x.round(), "{width}");
        assert!(l.editor.x >= last, "{width}");
        last = l.editor.x;
    }
}

#[test]
fn tree_rows_during_folder_animation() {
    let tree = Rect::new(0.0, 100.0, 200.0, 400.0);
    // 第 2 行（从 0 起）的目录有 3 个子行，即第 3 到 5 行。
    let block = Some((3, 6));
    let slot = |v, hidden| tree_row_slot(tree, 0.0, v, block, hidden);

    // 刚开始展开：子行全部隐藏，其后的行仍在展开前的位置。
    let (row, clip) = slot(4, 3.0 * TREE_ROW);
    assert_eq!(row.y, 100.0 + 4.0 * TREE_ROW);
    assert_eq!(clip.h, 0.0);
    assert_eq!(slot(6, 3.0 * TREE_ROW).0.y, 100.0 + 3.0 * TREE_ROW);
    assert_eq!(slot(2, 3.0 * TREE_ROW).0.y, 100.0 + 2.0 * TREE_ROW);

    // 露出一半：已露出一行半，其后的行相应下移一行半。
    let (_, clip) = slot(3, 1.5 * TREE_ROW);
    assert_eq!((clip.y, clip.h), (100.0 + 3.0 * TREE_ROW, 1.5 * TREE_ROW));
    assert_eq!(slot(6, 1.5 * TREE_ROW).0.y, 100.0 + 4.5 * TREE_ROW);

    // 动画结束（`hidden` 为 0）：与没有动画时相同。
    for v in 0..10 {
        assert_eq!(slot(v, 0.0).0, tree_row_slot(tree, 0.0, v, None, 0.0).0);
    }
}

#[test]
fn search_floats_inside_editor() {
    let layout = compute(
        1000.0,
        600.0,
        260.0,
        1.0,
        (BAR_HEIGHT, 0.0),
        0,
        40.0,
        STATUS_HEIGHT,
    );
    assert!(layout.search.x > layout.editor.x && layout.search.right() < layout.editor.right());
    assert_eq!(layout.text.y, layout.editor.y);
    assert!(layout.sidebar_button.right() <= layout.sidebar.right());

    // 部件从左到右排开，互不重叠，都在查找条里。
    let bar = layout.search;
    let parts = SearchParts::new(bar, BAR_HEIGHT);
    let row = [
        parts.expand,
        parts.field,
        parts.case_toggle,
        parts.word_toggle,
        parts.regex_toggle,
        parts.divider,
        parts.prev,
        parts.next,
        parts.filter,
        parts.close,
    ];
    assert!(row[0].x > bar.x && row[9].right() < bar.right());
    assert!(row.windows(2).all(|w| w[0].right() <= w[1].x));
    assert_eq!(parts.replace_field.w, 0.0);

    let (cx, cy) = (parts.next.x + 12.0, parts.next.y + 12.0);
    assert_eq!(parts.button_at(cx, cy), Some(SearchButton::Next));
    assert_eq!(parts.button_at(parts.field.x + 20.0, cy), None);

    // 展开替换后第二行在第一行下面，按钮和第一行右端对齐。
    let layout = compute(
        1000.0,
        600.0,
        260.0,
        1.0,
        (BAR_HEIGHT, BAR_HEIGHT),
        0,
        40.0,
        STATUS_HEIGHT,
    );
    let parts = SearchParts::new(layout.search, BAR_HEIGHT);
    assert_eq!(layout.search.h, 2.0 * BAR_HEIGHT);
    assert_eq!(parts.replace_field.y, layout.search.y + BAR_HEIGHT);
    assert!(parts.replace_field.right() <= parts.replace_one.x);
    assert!(parts.replace_one.right() <= parts.replace_all.x);
    assert_eq!(parts.replace_all.right(), parts.close.right());
    assert_eq!(parts.replace_one.x, parts.filter.x);
    assert_eq!(parts.replace_all.x, parts.close.x);
    let (cx, cy) = (parts.replace_all.x + 12.0, parts.replace_all.y + 12.0);
    assert_eq!(parts.button_at(cx, cy), Some(SearchButton::ReplaceAll));
}

#[test]
fn keys_header_matches_the_full_keys_layout() {
    // 悬停只算搜索框和「录制按键」，位置必须与整页布局一致，与列表内容和滚动无关。
    let body = Rect::new(200.0, 60.0, 640.0, 500.0);
    let settings = SettingsLayout {
        body,
        header: Rect::new(200.0, 16.0, 640.0, 40.0),
        close: Rect::new(816.0, 24.0, 24.0, 24.0),
        ..SettingsLayout::default()
    };
    let keys = KeysLayout::compute(
        &settings,
        (
            winc_keymap::current_rows(),
            std::sync::Arc::<[winc_keymap::Row]>::from(Vec::new()),
        ),
        |_| true,
        KeyRows::default(),
        120.0,
    );
    assert!(!keys.rows.is_empty());
    let header = keys.header;
    assert_eq!(KeysLayout::header(&settings), header);
    assert!(header.search.contains(header.record.x, header.record.y));
    // 搜索框在标题行中，键位方案一行在标题下方，它的值靠右，在这一行之内。
    assert!(header.search.bottom() <= body.y && header.keymap.y >= body.y);
    assert!(header.value.x > header.keymap.x + header.keymap.w / 2.0);
    assert!(header.value.y >= header.keymap.y && header.value.bottom() <= header.keymap.bottom());
}

#[test]
fn the_minimap_moves_only_when_the_document_does_not_fit() {
    assert_eq!(minimap_first_row(100, 200, 50.0, 80.0), 0);
    assert_eq!(minimap_first_row(1000, 200, 0.0, 950.0), 0);
    assert_eq!(minimap_first_row(1000, 200, 950.0, 950.0), 800);
    assert_eq!(minimap_first_row(1000, 200, 475.0, 950.0), 400);
}

#[test]
fn setting_descriptions_wrap_up_to_a_limit() {
    // 每个字宽 10：宽 30 时每行 3 个字。
    let mut measure = |s: &str| s.chars().count() as f32 * 10.0;
    let lines = description_lines(Setting::AutoSave, "一二三四五六", 30.0, &mut measure);
    assert_eq!(lines, ["一二三", "四五六"]);
    // 超过行数上限时，最后一行是剩下的全部文字，由绘制时截短。
    let lines = description_lines(
        Setting::AutoSave,
        "一二三四五六七八九十",
        30.0,
        &mut measure,
    );
    assert_eq!(lines, ["一二三", "四五六", "七八九十"]);
    // 「软件更新」下方是单行的状态，不折行。
    let lines = description_lines(Setting::Updates, "一二三四五六", 30.0, &mut measure);
    assert_eq!(lines, ["一二三四五六"]);
}

/// 绘制用的滚动位置取整到整像素：与原位置相差不到半个像素，按行计的换成像素后也是整数。
#[test]
fn drawn_scroll_positions_are_whole_pixels() {
    assert_eq!(
        (drawn_scroll(12.4), drawn_scroll(12.6), drawn_scroll(0.0)),
        (12.0, 13.0, 0.0)
    );
    for line in [0.0, 3.37, 3.5, 12.999, 1234.01] {
        let lh = 20.0;
        let px = drawn_scroll_line(line, lh) * f64::from(lh);
        assert_eq!(px.fract(), 0.0, "{line}");
        assert!((px - line * f64::from(lh)).abs() <= 0.5, "{line}");
    }
}

/// 三栏之间的卡片间距一致：左栏与中栏、中栏与右栏都隔 `ISLAND_GAP`。
#[test]
fn the_columns_have_the_same_gap_on_both_sides() {
    let layout = Layout::compute(
        1280.0,
        820.0,
        300.0,
        1.0,
        320.0,
        1.0,
        &[Panel::Files],
        &[Panel::Commit],
        (0.0, 0.0),
        0,
        0.0,
        60.0,
        STATUS_HEIGHT,
        (0.0, 0),
    );
    let left_gap = layout.editor.x - layout.sidebar.right();
    let right_gap = layout.right.x - layout.editor.right();
    assert_eq!(left_gap, ISLAND_GAP);
    assert_eq!(right_gap, ISLAND_GAP);
}

/// 两栏都收起时，中栏卡片与窗口两端都隔 `ISLAND_MARGIN`。
#[test]
fn the_middle_card_keeps_a_margin_when_both_columns_hide() {
    let layout = Layout::compute(
        1280.0,
        820.0,
        300.0,
        0.0,
        320.0,
        0.0,
        &[Panel::Files],
        &[Panel::Commit],
        (0.0, 0.0),
        0,
        0.0,
        60.0,
        STATUS_HEIGHT,
        (0.0, 0),
    );
    assert_eq!(layout.editor.x, ISLAND_MARGIN);
    assert_eq!(layout.window.right() - layout.editor.right(), ISLAND_MARGIN);
}
