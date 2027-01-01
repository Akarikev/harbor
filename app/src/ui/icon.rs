use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path};
use iced::{Color, Element, Point, Rectangle, Renderer, Theme, mouse};

const SIZE: f32 = 16.0;

pub const STOP: &str = include_str!("../../../extension/icons/harbor-stop-symbolic.svg");
pub const OPEN: &str = include_str!("../../../extension/icons/harbor-open-symbolic.svg");
pub const LOCK: &str = include_str!("../../../extension/icons/harbor-lock-symbolic.svg");

pub const COPY: &str = include_str!("../../../extension/icons/harbor-copy-symbolic.svg");
pub const CHECK: &str = include_str!("../../../extension/icons/harbor-check-symbolic.svg");

struct Icon {
    path: Path,
    color: Color,
}

pub fn icon<'a, Message: 'a>(svg: &str, color: Color) -> Element<'a, Message> {
    let path = parse(svg).expect("a bundled icon");
    Canvas::new(Icon { path, color })
        .width(SIZE)
        .height(SIZE)
        .into()
}

impl<Message> canvas::Program<Message> for Icon {
    type State = ();

    fn draw(
        &self,
        _state: &(),
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        frame.fill(&self.path, self.color);
        vec![frame.into_geometry()]
    }
}

fn parse(svg: &str) -> Option<Path> {
    let (_, data) = svg.split_once(" d=\"")?;
    let (data, _) = data.split_once('"')?;
    let mut valid = true;
    let path = Path::new(|path| {
        for (command, numbers) in steps(data) {
            match (command, numbers.as_slice()) {
                ('M', [x, y]) => path.move_to(Point::new(*x, *y)),
                ('L', [x, y]) => path.line_to(Point::new(*x, *y)),
                ('Q', [a, b, x, y]) => {
                    path.quadratic_curve_to(Point::new(*a, *b), Point::new(*x, *y));
                }
                ('Z', []) => path.close(),
                _ => valid = false,
            }
        }
    });
    valid.then_some(path)
}

fn steps(data: &str) -> impl Iterator<Item = (char, Vec<f32>)> {
    let starts: Vec<_> = data
        .match_indices(|letter: char| letter.is_ascii_alphabetic())
        .collect();
    let ends: Vec<_> = starts
        .iter()
        .skip(1)
        .map(|(index, _)| *index)
        .chain([data.len()])
        .collect();
    starts.into_iter().zip(ends).map(|((start, command), end)| {
        let numbers = data[start + 1..end]
            .split_whitespace()
            .flat_map(str::parse)
            .collect();
        (command.chars().next().unwrap_or_default(), numbers)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_bundled_icon_can_be_drawn() {
        for svg in [STOP, OPEN, LOCK, COPY, CHECK] {
            assert!(parse(svg).is_some());
        }
    }

    #[test]
    fn unknown_drawing_commands_are_refused() {
        assert!(parse("<path d=\"M1 2C1 2 3 4 5 6Z\"/>").is_none());
        assert!(parse("<path/>").is_none());
    }
}
