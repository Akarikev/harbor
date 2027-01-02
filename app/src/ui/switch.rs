use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path};
use iced::{Color, Element, Point, Rectangle, Renderer, Size, Theme, mouse};

use super::look::Palette;

const SIZE: Size = Size::new(34.0, 20.0);
const GAP: f32 = 2.0;

struct Switch {
    progress: f32,
    colors: &'static Palette,
    on: Color,
}

pub fn switch<'a, Message: 'a>(
    progress: f32,
    colors: &'static Palette,
    on: Color,
) -> Element<'a, Message> {
    Canvas::new(Switch {
        progress,
        colors,
        on,
    })
    .width(SIZE.width)
    .height(SIZE.height)
    .into()
}

impl<Message> canvas::Program<Message> for Switch {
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
        let middle = SIZE.height / 2.0;
        let travel = SIZE.width - SIZE.height;
        let track = Path::rounded_rectangle(Point::ORIGIN, SIZE, middle.into());
        let handle = Path::circle(
            Point::new(middle + travel * self.progress, middle),
            middle - GAP,
        );
        frame.fill(&track, mix(self.colors.switch, self.on, self.progress));
        frame.fill(
            &handle,
            mix(self.colors.handle, Color::WHITE, self.progress),
        );
        vec![frame.into_geometry()]
    }
}

fn mix(from: Color, to: Color, amount: f32) -> Color {
    let part = |from: f32, to: f32| from + (to - from) * amount;
    Color {
        r: part(from.r, to.r),
        g: part(from.g, to.g),
        b: part(from.b, to.b),
        a: part(from.a, to.a),
    }
}
