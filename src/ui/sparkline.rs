//! Area sparkline drawn behind dashboard metrics.

use std::collections::VecDeque;

use gpui_kit::{
    canvas, div, point, prelude::*, px, App, Bounds, Hsla, IntoElement, PathBuilder, Pixels, Point,
    SharedString, TestSupportExt, Window,
};

use super::theme::Palette;

const LINE_WIDTH: Pixels = px(1.5);
/// Straight pieces that approximate each rounded corner.
const CORNER_STEPS: u32 = 16;

/// Decorative area chart that fills its (relative) parent, clipped to corners
/// of the given radius. The scale runs from zero to `max`, or to the largest
/// value without one. `None` until there are two values to connect.
pub fn sparkline(
    id: impl Into<SharedString>,
    values: &VecDeque<f64>,
    max: Option<f64>,
    radius: Pixels,
    cx: &App,
) -> Option<impl IntoElement> {
    let ratios = ratios(values, max)?;
    let color = Palette::of(cx).accent_hover;
    Some(
        div()
            .id(id.into())
            .test_support()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .child(
                canvas(
                    |_, _, _| (),
                    move |bounds, (), window, _| paint(&ratios, bounds, radius, color, window),
                )
                .size_full(),
            ),
    )
}

/// Values as fractions of the scale.
fn ratios(values: &VecDeque<f64>, max: Option<f64>) -> Option<Vec<f64>> {
    if values.len() < 2 {
        return None;
    }
    let max = max
        .unwrap_or_else(|| values.iter().copied().fold(0., f64::max))
        .max(1.);
    Some(
        values
            .iter()
            .map(|value| (value / max).clamp(0., 1.))
            .collect(),
    )
}

fn paint(ratios: &[f64], bounds: Bounds<Pixels>, radius: Pixels, color: Hsla, window: &mut Window) {
    let shape = Shape {
        width: bounds.size.width.into(),
        height: bounds.size.height.into(),
        radius: radius.into(),
    };
    let line = shape.line(ratios);
    let place = |&(x, y): &(f64, f64)| bounds.origin + point(Pixels::from(x), Pixels::from(y));

    let area: Vec<_> = shape.area(&line).iter().map(place).collect();
    fill(PathBuilder::fill(), &area, true, color.opacity(0.1), window);
    for run in line.chunk_by(|a, b| shape.contains(*a) && shape.contains(*b)) {
        let run: Vec<_> = run.iter().map(place).collect();
        let stroke = PathBuilder::stroke(LINE_WIDTH);
        fill(stroke, &run, false, color.opacity(0.4), window);
    }
}

fn fill(
    mut path: PathBuilder,
    points: &[Point<Pixels>],
    closed: bool,
    color: Hsla,
    window: &mut Window,
) {
    if points.len() < 2 {
        return;
    }
    path.add_polygon(points, closed);
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// The rounded rectangle to draw in, with its origin at the top left.
struct Shape {
    width: f64,
    height: f64,
    radius: f64,
}

impl Shape {
    /// The chart line, with extra vertices where it passes the corners so that
    /// it can be cut along them.
    fn line(&self, ratios: &[f64]) -> Vec<(f64, f64)> {
        let corner = (0..=CORNER_STEPS).map(|step| {
            let angle = f64::from(step) / f64::from(CORNER_STEPS) * std::f64::consts::FRAC_PI_2;
            self.radius * (1. - angle.cos())
        });
        let mut cuts: Vec<f64> = corner.flat_map(|x| [x, self.width - x]).collect();
        cuts.sort_by(f64::total_cmp);

        let intervals = f64::from(u32::try_from(ratios.len() - 1).unwrap_or(u32::MAX));
        let vertices: Vec<(f64, f64)> = (0_u32..)
            .zip(ratios)
            .map(|(index, ratio)| {
                (
                    f64::from(index) / intervals * self.width,
                    (1. - ratio) * self.height,
                )
            })
            .collect();

        let mut line = vec![vertices[0]];
        for pair in vertices.windows(2) {
            let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
            line.extend(
                cuts.iter()
                    .filter(|x| (x0..x1).contains(*x) && **x > x0)
                    .map(|x| (*x, y0 + (y1 - y0) * (x - x0) / (x1 - x0))),
            );
            line.push((x1, y1));
        }
        line
    }

    /// Outline of the region below the line.
    fn area(&self, line: &[(f64, f64)]) -> Vec<(f64, f64)> {
        let top = line.iter().map(|&(x, y)| {
            let inset = self.inset(x);
            (x, y.clamp(inset, self.height - inset))
        });
        let bottom = line
            .iter()
            .rev()
            .map(|&(x, _)| (x, self.height - self.inset(x)));
        top.chain(bottom).collect()
    }

    fn contains(&self, (x, y): (f64, f64)) -> bool {
        let inset = self.inset(x);
        (inset..=self.height - inset).contains(&y)
    }

    /// How far the rounded corners reach in from the top and bottom at `x`.
    fn inset(&self, x: f64) -> f64 {
        let into_corner = (self.radius - x.min(self.width - x)).clamp(0., self.radius);
        self.radius - (self.radius.powi(2) - into_corner.powi(2)).sqrt()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHAPE: Shape = Shape {
        width: 100.,
        height: 50.,
        radius: 10.,
    };

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-6
    }

    #[test]
    fn needs_two_values() {
        assert_eq!(ratios(&VecDeque::new(), None), None);
        assert_eq!(ratios(&VecDeque::from([50.]), Some(100.)), None);
    }

    #[test]
    fn scales_to_the_maximum() {
        let values = VecDeque::from([-5., 50., 200.]);
        assert_eq!(ratios(&values, Some(100.)), Some(vec![0., 0.5, 1.]));
        assert_eq!(ratios(&values, None), Some(vec![0., 0.25, 1.]));
        // All-zero readings stay on the floor instead of dividing by zero.
        assert_eq!(ratios(&VecDeque::from([0., 0.]), None), Some(vec![0., 0.]));
    }

    #[test]
    fn the_line_spans_the_width_through_every_value() {
        let line = SHAPE.line(&[0., 1., 0.5]);
        assert_eq!(line.first(), Some(&(0., 50.)));
        assert!(line.contains(&(50., 0.)));
        assert_eq!(line.last(), Some(&(100., 25.)));
        assert!(line.is_sorted_by(|a, b| a.0 < b.0));
        assert!(line
            .iter()
            .filter(|(x, _)| *x <= 50.)
            .all(|&(x, y)| close(y, 50. - x)));
    }

    #[test]
    fn the_area_stays_inside_the_rounded_corners() {
        for ratios in [[0., 1.], [1., 1.], [0., 0.]] {
            for (x, y) in SHAPE.area(&SHAPE.line(&ratios)) {
                let (dx, dy) = (
                    (10. - x.min(100. - x)).max(0.),
                    (10. - y.min(50. - y)).max(0.),
                );
                assert!(dx.hypot(dy) < 10. + 1e-6, "({x}, {y})");
            }
        }
    }

    #[test]
    fn cuts_the_line_where_it_leaves_the_corners() {
        assert!(!SHAPE.contains((0., 0.)));
        assert!(!SHAPE.contains((99., 49.)));
        assert!(SHAPE.contains((0., 25.)));
        assert!(SHAPE.contains((50., 0.)));
    }
}
