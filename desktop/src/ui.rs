//! Small reusable visual primitives shared by the Mission Control views.

use crate::theme::{self, Palette};
use rune::tok::radius;
use rune::{col, el, rich, row, text, Color, El, Span, TextStyle};

pub fn fs(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight)
}

pub fn label_style(size: f32, weight: f32) -> TextStyle {
    TextStyle::new(size, weight).tracking(0.9)
}

pub fn dot(color: Color, size: f32) -> El {
    el().size(size, size).radius(size / 2.0).fill(color)
}

pub fn soft_dot(p: &Palette, color: Color, size: f32) -> El {
    let glow = rune::Shadow {
        x: 0.0,
        y: 0.0,
        blur: 10.0,
        spread: 0.0,
        color: color.alpha(0.55),
        inset: false,
    };
    dot(color, size)
        .box_shadow(glow)
        .fill(color)
        .border(1.0, p.bg.alpha(0.2))
}

pub fn avatar(p: &Palette, name: &str, size: f32) -> El {
    let bg = theme::agent_color(p, name);
    el().size(size, size)
        .radius(size / 2.0)
        .fill(bg)
        .center()
        .child(
            text(theme::initial(name))
                .font(fs(size * 0.44, 800.0))
                .color(p.dark_ink),
        )
}

pub fn status_chip(p: &Palette, status: &str, pastel: bool) -> El {
    let st = theme::status_style(p, status);
    let (bg, fg) = if pastel {
        (st.chip_bg, st.chip_text)
    } else {
        (st.chip_dot.alpha(0.15), st.chip_dot)
    };
    row()
        .h(21.0)
        .px(7.0)
        .gap(5.0)
        .center_y()
        .radius(999.0)
        .fill(bg)
        .child(dot(st.chip_dot, 5.5))
        .child(text(st.label).font(fs(9.5, 700.0)).color(fg))
}

pub fn phase_chip(p: &Palette, phase: &str) -> El {
    let ph = theme::phase_meta(p, phase);
    row()
        .h(21.0)
        .px(7.0)
        .gap(5.0)
        .center_y()
        .radius(999.0)
        .fill(ph.color.alpha(0.14))
        .child(dot(ph.color, 5.5))
        .child(text(ph.label).font(fs(9.5, 700.0)).color(ph.color))
}

pub fn agent_pill(p: &Palette, agent: &str) -> El {
    row()
        .h(22.0)
        .pl(3.0)
        .pr(8.0)
        .gap(5.0)
        .center_y()
        .radius(999.0)
        .fill(p.surface2)
        .child(avatar(p, agent, 16.0))
        .child(text(agent).font(fs(10.0, 600.0)).color(p.ink_soft))
}

pub fn eyebrow(_p: &Palette, label: &str, color: Color) -> El {
    text(label)
        .font(label_style(9.5, 800.0))
        .color(color)
        .a11y_hidden()
}

pub fn kbd(p: &Palette, label: &str) -> El {
    row()
        .h(18.0)
        .px(5.0)
        .center()
        .radius(5.0)
        .fill(p.surface3)
        .child(text(label).font(fs(9.5, 700.0).mono()).color(p.muted))
}

pub fn meter(p: &Palette, ratio: f32, color: Color, height: f32) -> El {
    let width = ratio.clamp(0.0, 1.0);
    el().w_full()
        .h(height)
        .radius(height / 2.0)
        .fill(p.surface3.alpha(0.9))
        .child(
            el().w_frac(width)
                .h(height)
                .radius(height / 2.0)
                .fill(color),
        )
}

pub fn command_pill(p: &Palette, command: &str, fg: Color) -> El {
    row()
        .px(11.0)
        .py(7.0)
        .radius(9.0)
        .fill(p.surface2)
        .border(1.0, p.line)
        .child(text(command).font(fs(10.5, 600.0).mono()).color(fg))
}

pub fn divider(p: &Palette) -> El {
    el().w_full().h(1.0).fill(p.line)
}

pub fn section_label(p: &Palette, label: &str, right: Option<String>) -> El {
    let mut head = row()
        .w_full()
        .items_center()
        .gap(8.0)
        .child(eyebrow(p, label, p.faint));
    head = head.child(el().grow(1.0).h(1.0).fill(p.line));
    if let Some(right) = right {
        head = head.child(text(right).font(fs(9.5, 700.0).mono()).color(p.faint));
    }
    head
}

pub fn empty_note(p: &Palette, title: &str, body: &str) -> El {
    col()
        .w_full()
        .py(26.0)
        .px(16.0)
        .center()
        .gap(4.0)
        .radius(14.0)
        .border(1.0, p.line)
        .border_dash(4.0, 4.0)
        .child(text(title).font(fs(12.0, 700.0)).color(p.ink_soft))
        .child(
            text(body)
                .font(fs(10.5, 500.0))
                .color(p.faint)
                .wrap()
                .max_lines(2),
        )
}

pub fn rounded_tile(p: &Palette, color: Color, size: f32, radius: f32, glyph: &str) -> El {
    el().size(size, size)
        .radius(radius)
        .fill(color)
        .center()
        .child(
            text(glyph.to_string())
                .font(fs(size * 0.42, 800.0))
                .color(p.dark_ink),
        )
}

/// Parse a small subset of inline Markdown (`**bold**`, `` `code` ``, `_(italic)_`) into a
/// single wrapped rich-text line. Returns plain text when no styling is present.
pub fn inline_md(
    p: &Palette,
    source: &str,
    size: f32,
    color: Color,
    strong: Color,
    code_bg: Color,
) -> El {
    let (content, spans) = parse_inline(source, strong, code_bg, p.cream_muted);
    let style = TextStyle::new(size, 500.0).lh((size * 1.5).round());
    if spans.is_empty() {
        text(content).font(style).color(color).wrap()
    } else {
        rich(content, spans).font(style).color(color).wrap()
    }
}

fn parse_inline(
    source: &str,
    strong: Color,
    code_bg: Color,
    italic_color: Color,
) -> (String, Vec<Span>) {
    let mut out = String::with_capacity(source.len());
    let mut spans: Vec<Span> = Vec::new();
    let mut bold = false;
    let mut code = false;
    let mut italic = false;
    let mut chars = source.char_indices().peekable();
    while let Some((index, ch)) = chars.next() {
        let rest = &source[index..];
        if !code && rest.starts_with("**") {
            bold = !bold;
            chars.next();
            continue;
        }
        if ch == '`' {
            code = !code;
            continue;
        }
        if !code && rest.starts_with("_(") {
            italic = true;
            chars.next();
            continue;
        }
        if !code && rest.starts_with(")_") {
            italic = false;
            chars.next();
            continue;
        }
        let start = out.len();
        out.push(ch);
        let end = out.len();
        if code {
            spans.push(Span::new(start, end).mono().color(strong).bg(code_bg, 2.0));
        } else if bold {
            spans.push(Span::new(start, end).weight(800.0).color(strong));
        } else if italic {
            spans.push(Span::new(start, end).italic().color(italic_color));
        }
    }
    (out, spans)
}

pub fn header_title(p: &Palette, title: &str, sub: &str) -> El {
    col()
        .w_full()
        .gap(3.0)
        .child(text(title.to_string()).font(fs(23.0, 800.0)).color(p.ink))
        .child(
            text(sub.to_string())
                .font(fs(12.0, 500.0))
                .color(p.muted)
                .wrap(),
        )
}

pub fn ghost_button(
    p: &Palette,
    key: &'static str,
    label: &'static str,
    on_press: impl Fn(&mut crate::state::AppState) + 'static,
) -> El {
    row()
        .key(key)
        .role("button")
        .label(label)
        .focusable(true)
        .h(30.0)
        .px(10.0)
        .gap(6.0)
        .center_y()
        .radius(radius::MD)
        .fill(p.surface)
        .border(1.0, p.line)
        .hover(p.surface2)
        .press_scale(0.97)
        .on_press(on_press)
        .child(text(label).font(fs(11.0, 600.0)).color(p.ink_soft))
}
