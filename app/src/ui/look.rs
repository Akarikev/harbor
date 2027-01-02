use iced::Color;

use super::fonts::Fonts;
use crate::format::Energy;

#[derive(Clone, Copy)]
pub struct Look {
    pub fonts: Fonts,
    pub colors: &'static Palette,
    pub blurred: bool,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            fonts: Fonts::default(),
            colors: &DARK,
            blurred: false,
        }
    }
}

impl Look {
    pub fn surface(self) -> Color {
        if self.blurred {
            self.colors.glass
        } else {
            self.colors.solid
        }
    }
}

impl Palette {
    pub fn energy(&self, energy: Energy) -> Color {
        match energy {
            Energy::Measuring => self.port,
            Energy::Low => self.low,
            Energy::Medium => self.medium,
            Energy::High => self.high,
        }
    }
}

pub struct Palette {
    pub glass: Color,
    pub solid: Color,
    pub outline: Color,
    pub divider: Color,
    pub tooltip: Color,
    pub text: Color,
    pub strong: Color,
    pub soft: Color,
    pub quiet: Color,
    pub port: Color,
    pub low: Color,
    pub medium: Color,
    pub high: Color,
    pub warning: Color,
    pub running: Color,
    pub asking: Color,
    pub raised: Color,
    pub tag: Color,
    pub button: Color,
    pub button_hover: Color,
    pub icon_hover: Color,
    pub locked: Color,
    pub scroller: Color,
    pub command: Color,
    pub command_text: Color,
    pub switch: Color,
    pub handle: Color,
}

pub const ACCENT: Color = Color::from_rgb8(0x35, 0x84, 0xe4);
pub const SELECTED: Color = Color::from_rgba8(0x35, 0x84, 0xe4, 0.18);
pub const SELECTION: Color = Color::from_rgb8(0x1c, 0x71, 0xd8);
pub const DANGER: Color = Color::from_rgb8(0xc0, 0x1c, 0x28);
pub const DANGER_HOVER: Color = Color::from_rgb8(0xd4, 0x2a, 0x37);

pub static DARK: Palette = Palette {
    glass: Color::from_rgba8(0x24, 0x24, 0x28, 0.8),
    solid: Color::from_rgb8(0x1c, 0x1b, 0x22),
    outline: white(0.12),
    divider: white(0.08),
    tooltip: Color::from_rgb8(0x1d, 0x1d, 0x20),
    text: Color::WHITE,
    strong: white(0.9),
    soft: white(0.82),
    quiet: white(0.76),
    port: Color::from_rgb8(0xb9, 0xd6, 0xfb),
    low: Color::from_rgb8(0x7f, 0xdc, 0x9c),
    medium: Color::from_rgb8(0xff, 0xc4, 0x56),
    high: Color::from_rgb8(0xff, 0x8b, 0x82),
    warning: Color::from_rgb8(0xff, 0xc0, 0x78),
    running: Color::from_rgba8(0xff, 0xa3, 0x48, 0.1),
    asking: white(0.04),
    raised: white(0.06),
    tag: white(0.08),
    button: white(0.1),
    button_hover: white(0.18),
    icon_hover: white(0.1),
    locked: white(0.5),
    scroller: white(0.3),
    command: black(0.4),
    command_text: Color::from_rgb8(0xde, 0xdd, 0xda),
    switch: white(0.16),
    handle: white(0.8),
};

pub static LIGHT: Palette = Palette {
    glass: Color::from_rgba8(0xfa, 0xfa, 0xfb, 0.88),
    solid: Color::from_rgb8(0xf7, 0xf5, 0xf2),
    outline: black(0.14),
    divider: black(0.1),
    tooltip: Color::WHITE,
    text: Color::from_rgb8(0x1d, 0x1d, 0x20),
    strong: black(0.8),
    soft: Color::from_rgb8(0x5e, 0x5c, 0x64),
    quiet: black(0.68),
    port: Color::from_rgb8(0x1a, 0x5f, 0xb4),
    low: Color::from_rgb8(0x17, 0x73, 0x3a),
    medium: Color::from_rgb8(0x8a, 0x50, 0x00),
    high: Color::from_rgb8(0xb5, 0x12, 0x1f),
    warning: Color::from_rgb8(0x9c, 0x43, 0x00),
    running: Color::from_rgba8(0xe6, 0x61, 0x00, 0.1),
    asking: black(0.04),
    raised: black(0.05),
    tag: black(0.07),
    button: black(0.09),
    button_hover: black(0.15),
    icon_hover: black(0.08),
    locked: Color::from_rgb8(0x8d, 0x8c, 0x93),
    scroller: black(0.3),
    command: black(0.07),
    command_text: Color::from_rgb8(0x3d, 0x3c, 0x42),
    switch: black(0.18),
    handle: Color::WHITE,
};

const fn white(alpha: f32) -> Color {
    Color {
        a: alpha,
        ..Color::WHITE
    }
}

const fn black(alpha: f32) -> Color {
    Color {
        a: alpha,
        ..Color::BLACK
    }
}
