//! Shared Mission Control palette, phase tokens and card styling for ForgeFlow Desktop.
//!
//! Mirrors the warm-charcoal Notice Board design: deep charcoal surfaces, an indigo/violet
//! hero, one focal orange stat card, pastel status cards, and a cream paper context viewer.

use rune::{Color, Shadow};

fn c(hex: u32) -> Color {
    Color::srgb(hex)
}

fn ca(hex: u32, a: f32) -> Color {
    Color::srgb(hex).alpha(a)
}

#[derive(Clone, Copy)]
pub struct Palette {
    pub bg: Color,
    pub rail: Color,
    pub surface: Color,
    pub surface2: Color,
    pub surface3: Color,
    pub line: Color,
    pub line_strong: Color,
    pub ink: Color,
    pub ink_soft: Color,
    pub muted: Color,
    pub faint: Color,
    pub cream: Color,
    pub cream2: Color,
    pub ink_on_cream: Color,
    pub cream_muted: Color,
    pub cream_line: Color,
    pub orange: Color,
    pub orange_deep: Color,
    pub orange_light: Color,
    pub mint: Color,
    pub lilac: Color,
    pub sky: Color,
    pub pink: Color,
    pub red: Color,
    pub avatar: [Color; 6],
    pub dark_ink: Color,
}

pub fn palette() -> Palette {
    Palette {
        bg: c(0x0b0a0c),
        rail: c(0x0d0c0f),
        surface: c(0x151417),
        surface2: c(0x1c1a1f),
        surface3: c(0x262229),
        line: ca(0xffffff, 0.07),
        line_strong: ca(0xffffff, 0.14),
        ink: c(0xf4efe6),
        ink_soft: c(0xc9c2b6),
        muted: c(0xaba498),
        faint: c(0x948c82),
        cream: c(0xf4eee2),
        cream2: c(0xece2cf),
        ink_on_cream: c(0x211a12),
        cream_muted: c(0x6f6354),
        cream_line: ca(0x211a12, 0.12),
        orange: c(0xff9a3d),
        orange_deep: c(0xff7d1f),
        orange_light: c(0xffc88b),
        mint: c(0x8fe3d1),
        lilac: c(0xb9a8ff),
        sky: c(0x8bc4ff),
        pink: c(0xffb2d2),
        red: c(0xff827a),
        avatar: [
            c(0xffd9ae),
            c(0xbfe9df),
            c(0xdcd5ff),
            c(0xffd0d8),
            c(0xc9e4ff),
            c(0xf2e6b8),
        ],
        dark_ink: c(0x211a12),
    }
}

pub fn shadow(_p: &Palette, y: f32, blur: f32, alpha: f32) -> Shadow {
    Shadow {
        x: 0.0,
        y,
        blur,
        spread: 0.0,
        color: Color::BLACK.alpha(alpha),
        inset: false,
    }
}

#[derive(Clone, Copy)]
pub struct Phase {
    pub key: &'static str,
    pub label: &'static str,
    pub sub: &'static str,
    pub color: Color,
}

pub const PHASE_KEYS: [&str; 5] = ["scope", "architect", "develop", "verify", "done"];

pub fn phase_list(p: &Palette) -> [Phase; 5] {
    [
        Phase {
            key: "scope",
            label: "Scope",
            sub: "Planned & framed",
            color: p.lilac,
        },
        Phase {
            key: "architect",
            label: "Architect",
            sub: "Spec & design",
            color: p.sky,
        },
        Phase {
            key: "develop",
            label: "Develop",
            sub: "Building now",
            color: p.orange,
        },
        Phase {
            key: "verify",
            label: "Verify",
            sub: "Review & test",
            color: p.pink,
        },
        Phase {
            key: "done",
            label: "Done",
            sub: "Shipped & accepted",
            color: p.mint,
        },
    ]
}

pub fn phase_meta(p: &Palette, key: &str) -> Phase {
    let phases = phase_list(p);
    phases
        .iter()
        .copied()
        .find(|ph| ph.key.eq_ignore_ascii_case(key))
        .unwrap_or(phases[0])
}

/// Card-and-chip colors for a tracker status. `open` cards stay charcoal while the working
/// statuses become the pastel paper cards (peach, coral, lavender, mint) from the web board.
#[derive(Clone, Copy)]
pub struct StatusStyle {
    pub label: &'static str,
    pub top: Color,
    pub bottom: Color,
    pub ink: Color,
    pub muted: Color,
    pub line: Color,
    pub chip_bg: Color,
    pub chip_dot: Color,
    pub chip_text: Color,
    pub pastel: bool,
}

pub fn status_style(p: &Palette, status: &str) -> StatusStyle {
    match status.to_ascii_lowercase().as_str() {
        "in_progress" => StatusStyle {
            label: "In progress",
            top: c(0xffe1bf),
            bottom: c(0xffd2a0),
            ink: c(0x2c1a07),
            muted: c(0x5f3f17),
            line: ca(0x2c1a07, 0.10),
            chip_bg: ca(0x2c1a07, 0.09),
            chip_dot: c(0xc25e0a),
            chip_text: c(0x5a3208),
            pastel: true,
        },
        "blocked" => StatusStyle {
            label: "Blocked",
            top: c(0xffd3cc),
            bottom: c(0xffbdb4),
            ink: c(0x3a0f0a),
            muted: c(0x632720),
            line: ca(0x3a0f0a, 0.10),
            chip_bg: ca(0x3a0f0a, 0.09),
            chip_dot: c(0xcc3028),
            chip_text: c(0x6a1c14),
            pastel: true,
        },
        "accepted" => StatusStyle {
            label: "Accepted",
            top: c(0xe6e0ff),
            bottom: c(0xd5ccff),
            ink: c(0x1b1445),
            muted: c(0x443c78),
            line: ca(0x1b1445, 0.10),
            chip_bg: ca(0x1b1445, 0.09),
            chip_dot: c(0x5b45e0),
            chip_text: c(0x352a8f),
            pastel: true,
        },
        "done" => StatusStyle {
            label: "Done",
            top: c(0xcff1e8),
            bottom: c(0xb7e5da),
            ink: c(0x0b2b25),
            muted: c(0x28574d),
            line: ca(0x0b2b25, 0.10),
            chip_bg: ca(0x0b2b25, 0.09),
            chip_dot: c(0x0e7c70),
            chip_text: c(0x124a42),
            pastel: true,
        },
        _ => StatusStyle {
            label: "Open",
            top: c(0x211e26),
            bottom: c(0x19171d),
            ink: p.ink,
            muted: c(0x9c958a),
            line: ca(0xffffff, 0.08),
            chip_bg: ca(0xffffff, 0.08),
            chip_dot: c(0xb3aca0),
            chip_text: c(0xd8d1c5),
            pastel: false,
        },
    }
}

/// Colored status chip for dark surfaces (history rows, detail panel, filters).
pub fn status_dot(p: &Palette, status: &str) -> Color {
    match status.to_ascii_lowercase().as_str() {
        "in_progress" => p.orange,
        "blocked" => p.red,
        "accepted" => p.lilac,
        "done" => p.mint,
        _ => c(0xb3aca0),
    }
}

pub fn agent_color(p: &Palette, agent: &str) -> Color {
    let mut hash: u32 = 2166136261;
    for byte in agent.bytes() {
        hash ^= u32::from(byte);
        hash = hash.wrapping_mul(16777619);
    }
    p.avatar[(hash as usize) % p.avatar.len()]
}

pub fn initial(name: &str) -> String {
    name.chars()
        .find(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_uppercase().to_string())
        .unwrap_or_else(|| "?".to_string())
}
