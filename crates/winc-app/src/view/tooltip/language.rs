//! 语言服务器提示的画法：代码块按词法着色，其余按语言服务器给的排版。

use super::*;

/// 根据代码块围栏语言或当前文档语言解析词法高亮规则。
fn resolve_code_language(
    lang: Option<&str>,
    fallback: Option<&'static winc_syntax::Language>,
) -> Option<&'static winc_syntax::Language> {
    if let Some(name) = lang.filter(|name| !name.is_empty()) {
        if let Some(found) = winc_syntax::find(name) {
            return Some(found);
        }
        let by_ext = winc_syntax::detect(&format!("x.{name}"));
        if by_ext.compiled.is_some() {
            return Some(by_ext);
        }
    }
    fallback.filter(|lang| lang.compiled.is_some())
}

/// 按词法标记使用等宽字体绘制一段代码，返回绘制结束时的横坐标。
pub(super) fn draw_code_tokens(
    frame: &mut Frame<'_>,
    app: &App,
    size: f32,
    (mut x, y): (f32, f32),
    (text, tokens, offset): (&str, &[winc_syntax::Token], usize),
    clip: Rect,
) -> f32 {
    let p = &*app.palette;
    if tokens.is_empty() {
        return frame.text(Font::mono(size), (x, y), text, p.text, clip);
    }
    let italic_comments = app.italic_comments();
    let mut token = tokens.partition_point(|item| item.end <= offset);
    let mut run_start = 0;
    let mut run_kind: Option<winc_syntax::TokenKind> = None;
    for (col, (byte, _)) in text.char_indices().enumerate() {
        let at = offset + col;
        while tokens.get(token).is_some_and(|item| item.end <= at) {
            token += 1;
        }
        let kind = tokens
            .get(token)
            .filter(|item| item.start <= at)
            .map_or(winc_syntax::TokenKind::Text, |item| item.kind);
        if let Some(current) = run_kind
            && current != kind
        {
            x = frame.text(
                editor::token_font(current, size, italic_comments),
                (x, y),
                &text[run_start..byte],
                p.token(current),
                clip,
            );
            run_start = byte;
        }
        run_kind = Some(kind);
    }
    if let Some(kind) = run_kind {
        x = frame.text(
            editor::token_font(kind, size, italic_comments),
            (x, y),
            &text[run_start..],
            p.token(kind),
            clip,
        );
    }
    x
}

/// 沿用悬停提示的折行规则，代码块使用等宽字体与词法着色，分隔线绘制为细横线；间距见 `popover`。
///
/// 卡片限制在编辑区的文字区域内，不遮挡标签栏；高度不超过文字区域的一半，超出的内容在卡片内
/// 滚动。返回卡片及其命中范围，没有可绘制的内容时为 `None`。折行、着色和测量的结果缓存在
/// [`TipLayout`] 中，说明内容与排版条件不变时只绘制，滚动只改变绘制的起点。
pub(super) fn draw_language_tip(
    app: &App,
    frame: &mut Frame<'_>,
    anchor: Rect,
    (lines, emphasis): (&[HoverLine], Option<std::ops::Range<usize>>),
    card: TipCard,
) -> Option<(Rect, TipHit)> {
    let above = card == TipCard::Signature;
    let area = app.layout.text;
    let max_width = TOOLTIP_MAX_WIDTH.min(app.layout.window.w - 8.0);
    let pad_y = pad_y(TIP_LINE);
    // 高度不超过文字区域的一半，锚点在任何一行时都至少有一侧放得下。
    let max_h = (area.h / 2.0 - 2.0 * pad_y).max(TIP_LINE);
    let cache = app.lsp_tip_layout();
    let layout = tip_layout(
        app,
        cache,
        frame,
        lines,
        max_width,
        (above, emphasis.is_some()),
    );
    if layout.rows.is_empty() {
        return None;
    }
    let view_h = layout.height.min(max_h);
    let width = (layout.width + 2.0 * PAD_X).min(max_width).ceil();
    let rect = language_rect(app, anchor, above, (width, 2.0 * pad_y + view_h));
    let view = Rect::new(rect.x, rect.y + pad_y, rect.w, view_h);
    let hit = TipHit {
        card,
        stamp: layout.stamp,
        zone: Rect::new(rect.x, rect.y - EDGE, rect.w, rect.h + 2.0 * EDGE),
        view,
        content: layout.height,
        sections: [
            Some(TipSection {
                source: TipSource::Tip,
                x: rect.x + PAD_X,
                y: 0.0,
            }),
            None,
        ],
    };
    let scroll = app.lsp_tip_scroll(card, hit.stamp).min(hit.max_scroll());
    let p = &*app.palette;
    draw_card(frame, p, rect, RADIUS_POPUP, p.popup_bg);
    let select = tip_span(app, &hit, 0);
    let text = (&*layout, emphasis, above);
    draw_tip_rows(
        app,
        frame,
        text,
        (rect.x + PAD_X, view.y - scroll),
        (rect, select),
    );
    Some((rect, hit))
}

/// 按 `key` 中的宽度折行并为代码块着色，结果写入 `layout`。全部内容都排入，不受卡片高度限制；
/// 同时记下每个字符边界的位置，供选择和点击链接使用。
pub(super) fn layout_language_tip(
    frame: &mut Frame<'_>,
    layout: &mut TipLayout,
    lines: &[HoverLine],
    key: TipKey,
    fallback: Option<&'static winc_syntax::Language>,
) {
    use crate::app::lsp::hover::HoverKind;
    use std::hash::{Hash, Hasher};

    let TipKey {
        size,
        width: max_width,
        above,
        emphasis,
        ..
    } = key;
    let room = (max_width - 2.0 * PAD_X).max(1.0);
    if layout.lines != lines {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        lines.hash(&mut hasher);
        layout.stamp = hasher.finish();
        layout.lines.clear();
        layout.lines.extend_from_slice(lines);
    }
    layout.key = Some(key);
    layout.rows.clear();
    layout.tops.clear();
    layout.map.clear();
    layout.tokens.clear();
    layout.tokens.resize_with(lines.len(), Vec::new);
    let (rows, tokens, map) = (&mut layout.rows, &mut layout.tokens, &mut layout.map);
    let tops = &mut layout.tops;
    let (mut width, mut height) = (0.0_f32, 0.0_f32);
    let mut code_state = winc_syntax::LineState::Normal;
    let mut chars = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        let para = map.push_para((!line.is_rule()).then_some(line.text.as_str()), &line.links);
        let (font, code) = match &line.kind {
            HoverKind::Rule => {
                rows.push(TipRow::Rule);
                tops.push(height);
                height += RULE_GAP;
                continue;
            }
            HoverKind::Text => (Font::ui(size), false),
            HoverKind::Code { lang, first } => {
                let language = resolve_code_language(lang.as_deref(), fallback);
                if *first {
                    code_state =
                        language.map_or(winc_syntax::LineState::Normal, |l| l.start_state());
                }
                if let Some(language) = language
                    && !(above && rows.is_empty() && emphasis)
                {
                    let out = &mut tokens[index];
                    code_state = winc_syntax::highlight_text(language, &line.text, code_state, out);
                }
                (Font::mono(size), true)
            }
        };
        // 签名帮助的首行不折行，活动参数的字节范围以整行为准。
        let wrap = if code && above && rows.is_empty() {
            vec![line.text.as_str()]
        } else {
            crate::layout::wrap_text(&line.text, room, |text| frame.measure(font, text))
        };
        for text in wrap {
            width = width.max(frame.measure(font, text));
            let start = text.as_ptr() as usize - line.text.as_ptr() as usize;
            let bytes = start..start + text.len();
            chars.clear();
            chars.extend(text.chars());
            let advances = frame.advances(font, &chars);
            map.push_row(para, bytes.clone(), (height, TIP_LINE), &advances);
            rows.push(if code {
                let offset = line.text[..start].chars().count();
                TipRow::Code {
                    line: index,
                    bytes,
                    offset,
                }
            } else {
                TipRow::Text { line: index, bytes }
            });
            tops.push(height);
            height += TIP_LINE;
        }
    }
    while matches!(rows.last(), Some(TipRow::Rule)) {
        rows.pop();
        tops.pop();
        height -= RULE_GAP;
    }
    (layout.width, layout.height) = (width, height);
}
