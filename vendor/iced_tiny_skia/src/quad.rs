use crate::core::{Color, Rectangle};
use crate::engine::into_color;

pub fn fill(
    pixels: &mut tiny_skia::PixmapMut<'_>,
    bounds: Rectangle,
    radii: [f32; 4],
    color: Color,
    clip: Rectangle,
) {
    draw(pixels, Rounded { bounds, radii }, None, color, clip);
}

pub fn outline(
    pixels: &mut tiny_skia::PixmapMut<'_>,
    bounds: Rectangle,
    radii: [f32; 4],
    width: f32,
    color: Color,
    clip: Rectangle,
) {
    let inner = Rounded {
        bounds: bounds.shrink(width),
        radii: radii.map(|radius| (radius - width).max(0.0)),
    };
    draw(pixels, Rounded { bounds, radii }, Some(inner), color, clip);
}

struct Rounded {
    bounds: Rectangle,
    radii: [f32; 4],
}

impl Rounded {
    fn coverage(&self, x: f32, y: f32) -> f32 {
        let Rectangle {
            x: left,
            y: top,
            width,
            height,
        } = self.bounds;
        let (right, bottom) = (left + width, top + height);
        let (center_x, center_y) = (x + 0.5, y + 0.5);
        let [top_left, top_right, bottom_right, bottom_left] = self.radii;

        for (radius, across, down) in [
            (
                top_left,
                left + top_left - center_x,
                top + top_left - center_y,
            ),
            (
                top_right,
                center_x - right + top_right,
                top + top_right - center_y,
            ),
            (
                bottom_right,
                center_x - right + bottom_right,
                center_y - bottom + bottom_right,
            ),
            (
                bottom_left,
                left + bottom_left - center_x,
                center_y - bottom + bottom_left,
            ),
        ] {
            if radius > 0.0 && across > 0.0 && down > 0.0 {
                return (radius + 0.5 - across.hypot(down)).clamp(0.0, 1.0);
            }
        }

        overlap(x, left, right) * overlap(y, top, bottom)
    }

    fn corner(&self) -> f32 {
        self.radii.into_iter().fold(0.0, f32::max)
    }
}

fn overlap(pixel: f32, start: f32, end: f32) -> f32 {
    ((pixel + 1.0).min(end) - pixel.max(start)).clamp(0.0, 1.0)
}

fn draw(
    pixels: &mut tiny_skia::PixmapMut<'_>,
    shape: Rounded,
    hole: Option<Rounded>,
    color: Color,
    clip: Rectangle,
) {
    if color.a <= 0.0 {
        return;
    }

    let Rectangle {
        x,
        y,
        width,
        height,
    } = shape.bounds;
    let (stride, rows) = (pixels.width() as usize, pixels.height() as usize);
    let first = |shape: f32, clip: f32| shape.floor().max(clip).max(0.0);
    let last = |shape: f32, clip: f32, limit: usize| {
        shape.ceil().min(clip).min(limit as f32)
    };
    let left = first(x, clip.x) as usize;
    let right = last(x + width, clip.x + clip.width, stride) as usize;
    let top = first(y, clip.y) as usize;
    let bottom = last(y + height, clip.y + clip.height, rows) as usize;

    if left >= right || top >= bottom {
        return;
    }

    let edge = shape.corner().max(
        hole.as_ref()
            .map_or(0.0, |hole| hole.bounds.x - x + hole.corner()),
    ) + 1.0;
    let middle_start = ((x + edge).ceil() as usize).clamp(left, right);
    let middle_end = ((x + width - edge).floor().max(0.0) as usize)
        .clamp(middle_start, right);

    let color = into_color(color).premultiply();
    let color = [color.red(), color.green(), color.blue(), color.alpha()];
    let coverage = |column: usize, row: usize| {
        let (x, y) = (column as f32, row as f32);
        let hole = hole.as_ref().map_or(0.0, |hole| hole.coverage(x, y));

        shape.coverage(x, y) - hole
    };
    let data = pixels.data_mut();

    for row in top..bottom {
        let line = &mut data[row * stride * 4..][..stride * 4];

        for column in (left..middle_start).chain(middle_end..right) {
            blend(&mut line[column * 4..][..4], color, coverage(column, row));
        }

        if middle_start < middle_end {
            blend(
                &mut line[middle_start * 4..middle_end * 4],
                color,
                coverage(middle_start, row),
            );
        }
    }
}

fn blend(line: &mut [u8], color: [f32; 4], coverage: f32) {
    if coverage <= 0.0 {
        return;
    }

    let source = color.map(|channel| (channel * coverage * 255.0 + 0.5) as u8);

    if source[3] == 255 {
        for pixel in line.chunks_exact_mut(4) {
            pixel.copy_from_slice(&source);
        }
        return;
    }

    let kept = 255 - u16::from(source[3]);

    for pixel in line.chunks_exact_mut(4) {
        for (below, above) in pixel.iter_mut().zip(source) {
            let product = u16::from(*below) * kept + 128;

            *below =
                above.saturating_add(((product + (product >> 8)) >> 8) as u8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exact(shape: &Rounded, radius: f32, x: usize, y: usize) -> f32 {
        const STEPS: usize = 16;
        let Rectangle {
            x: left,
            y: top,
            width,
            height,
        } = shape.bounds;
        let inside = |step: usize| {
            let x = x as f32 + ((step % STEPS) as f32 + 0.5) / STEPS as f32;
            let y = y as f32 + ((step / STEPS) as f32 + 0.5) / STEPS as f32;
            let nearest_x = x.clamp(left + radius, left + width - radius);
            let nearest_y = y.clamp(top + radius, top + height - radius);
            let (across, down) = (x - nearest_x, y - nearest_y);

            across.hypot(down) <= radius
        };
        let hits = (0..STEPS * STEPS).filter(|step| inside(*step)).count();

        hits as f32 / (STEPS * STEPS) as f32
    }

    #[test]
    fn matches_the_exact_shape() {
        for (start, size, radius) in
            [(7.5, 50.0, 12.5), (8.25, 40.0, 20.0), (6.0, 61.25, 0.0)]
        {
            let shape = Rounded {
                bounds: Rectangle {
                    x: start,
                    y: start,
                    width: size,
                    height: size,
                },
                radii: [radius; 4],
            };
            for y in 0..80 {
                for x in 0..80 {
                    let error = shape.coverage(x as f32, y as f32)
                        - exact(&shape, radius, x, y);
                    assert!(error.abs() < 0.07, "{start} {x} {y} {error}");
                }
            }
        }
    }

    #[test]
    fn an_outline_leaves_the_middle_alone() {
        let mut pixmap = tiny_skia::Pixmap::new(80, 80).unwrap();
        let bounds = Rectangle {
            x: 7.5,
            y: 7.5,
            width: 60.0,
            height: 60.0,
        };
        outline(
            &mut pixmap.as_mut(),
            bounds,
            [22.5; 4],
            1.25,
            Color::WHITE,
            Rectangle::INFINITE,
        );
        let drawn = |x, y| pixmap.pixel(x, y).unwrap().alpha();
        assert_eq!((drawn(40, 7), drawn(40, 8), drawn(40, 9)), (128, 191, 0));
        assert_eq!(
            (drawn(7, 40), drawn(66, 40), drawn(67, 40)),
            (128, 191, 128)
        );
        assert_eq!((drawn(40, 40), drawn(7, 7)), (0, 0));
    }

    #[test]
    fn stays_inside_the_clip() {
        let mut pixmap = tiny_skia::Pixmap::new(80, 80).unwrap();
        let clip = Rectangle {
            x: 10.0,
            y: 20.0,
            width: 5.0,
            height: 6.0,
        };
        fill(
            &mut pixmap.as_mut(),
            Rectangle::with_size(crate::core::Size::new(80.0, 80.0)),
            [9.0; 4],
            Color::WHITE,
            clip,
        );
        let changed = pixmap
            .pixels()
            .iter()
            .filter(|pixel| pixel.red() == 255)
            .count();
        assert_eq!(changed, 30);
    }
}
