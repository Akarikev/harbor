use std::cell::RefCell;
use std::collections::HashMap;

use iced::advanced::graphics::text::{Paragraph, font_system};
use iced::advanced::text::{self, Paragraph as _};
use iced::font::{Family, Weight};
use iced::{Font, Pixels, Size, alignment};

use crate::platform::desktop::Families;

const WEIGHTS: [Weight; 5] = [
    Weight::Normal,
    Weight::Medium,
    Weight::Semibold,
    Weight::Bold,
    Weight::ExtraBold,
];

const REMEMBERED: usize = 512;

#[derive(Clone, Copy, Debug, Default)]
pub struct Fonts {
    pub text: Font,
    pub name: Font,
    pub heading: Font,
    pub port: Font,
    pub command: Font,
}

impl Fonts {
    pub fn load(families: Families) -> Self {
        let text: &'static str = families.text.leak();
        let mono: &'static str = families.mono.leak();
        Self {
            text: closest(text, Weight::Normal),
            name: closest(text, Weight::Medium),
            heading: closest(text, Weight::Bold),
            port: closest(mono, Weight::Semibold),
            command: closest(mono, Weight::Normal),
        }
    }
}

type Wanted = (String, Font, [u32; 2]);

thread_local! {
    static SHORTENED: RefCell<HashMap<Wanted, String>> = RefCell::default();
}

pub fn shorten(content: &str, font: Font, size: f32, width: f32) -> String {
    let wanted = (content.to_owned(), font, [size.to_bits(), width.to_bits()]);
    SHORTENED.with_borrow_mut(|known| {
        if known.len() >= REMEMBERED && !known.contains_key(&wanted) {
            known.clear();
        }
        known
            .entry(wanted)
            .or_insert_with(|| cut(content, font, size, width))
            .clone()
    })
}

fn cut(content: &str, font: Font, size: f32, width: f32) -> String {
    if measure(content, font, size) <= width {
        return content.into();
    }
    let ends: Vec<_> = content.char_indices().map(|(index, _)| index).collect();
    let fits = ends.partition_point(|end| {
        measure(&format!("{}…", content[..*end].trim_end()), font, size) <= width
    });
    let end = ends.get(fits.saturating_sub(1)).copied().unwrap_or(0);
    format!("{}…", content[..end].trim_end())
}

fn measure(content: &str, font: Font, size: f32) -> f32 {
    paragraph(content, font, size).min_width()
}

fn paragraph(content: &str, font: Font, size: f32) -> Paragraph {
    Paragraph::with_text(text::Text {
        content,
        bounds: Size::INFINITE,
        size: Pixels(size),
        line_height: text::LineHeight::default(),
        font,
        align_x: text::Alignment::Default,
        align_y: alignment::Vertical::Top,
        shaping: text::Shaping::Advanced,
        wrapping: text::Wrapping::None,
    })
}

fn closest(family: &'static str, wanted: Weight) -> Font {
    let mut weights = WEIGHTS;
    weights.sort_by_key(|weight| number(*weight).abs_diff(number(wanted)));
    weights
        .into_iter()
        .map(|weight| Font {
            family: Family::Name(family),
            weight,
            ..Font::DEFAULT
        })
        .find(|font| draws(family, *font))
        .unwrap_or_default()
}

fn draws(family: &str, font: Font) -> bool {
    let sample = paragraph("Harbor", font, 12.0);
    let used: Vec<_> = sample
        .buffer()
        .layout_runs()
        .flat_map(|run| run.glyphs.iter().map(|glyph| glyph.font_id))
        .collect();
    let mut system = font_system().write().expect("font system");
    let faces = system.raw().db();
    !used.is_empty()
        && used.into_iter().all(|id| {
            faces
                .face(id)
                .is_some_and(|face| face.families.iter().any(|(name, _)| name == family))
        })
}

fn number(weight: Weight) -> u16 {
    match weight {
        Weight::Thin => 100,
        Weight::ExtraLight => 200,
        Weight::Light => 300,
        Weight::Normal => 400,
        Weight::Medium => 500,
        Weight::Semibold => 600,
        Weight::Bold => 700,
        Weight::ExtraBold => 800,
        Weight::Black => 900,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_family_falls_back_to_the_default_font() {
        assert_eq!(closest("No Such Family", Weight::Bold), Font::DEFAULT);
    }

    #[test]
    fn shortens_only_text_that_does_not_fit() {
        let width = measure("a-long-folder", Font::DEFAULT, 12.0);
        assert_eq!(
            shorten("a-long-folder", Font::DEFAULT, 12.0, width),
            "a-long-folder"
        );
        let short = shorten("a-long-folder", Font::DEFAULT, 12.0, width - 1.0);
        assert!(short.ends_with('…') && short.starts_with("a-long"));
        assert!(measure(&short, Font::DEFAULT, 12.0) < width);
    }
}
