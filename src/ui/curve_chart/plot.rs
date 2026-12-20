//! Painting of everything in the chart that is not interactive.

use gpui_kit::{point, App, Hsla, PathBuilder, Pixels, Point, SharedString, TextAlign, Window};

use super::geometry::{
    curve_line, live_position, speed_to_y, temp_to_x, Viewport, PLOT_BOTTOM, PLOT_LEFT, PLOT_RIGHT,
    PLOT_TOP,
};
use crate::models::CurvePoint;
use crate::ui::theme::Palette;

const GRID_VALUES: [u8; 6] = [0, 20, 40, 60, 80, 100];
const LABEL_SIZE: f64 = 11.;
const MARKER_RADIUS: f64 = 5.;

/// Grid, axis labels, live marker, and curve line, painted back to front.
pub struct Plot {
    pub curve: Vec<CurvePoint>,
    pub live_temp: Option<f64>,
}

impl Plot {
    pub fn paint(&self, viewport: Viewport, window: &mut Window, cx: &mut App) {
        let palette = Palette::of(cx);
        paint_grid(viewport, palette.grid, window);
        paint_labels(viewport, palette.muted, window, cx);
        if let Some(temp) = self.live_temp {
            let position = live_position(&self.curve, temp);
            paint_marker(viewport, position, palette.marker, window);
        }
        let line = PathBuilder::stroke(viewport.length(2.5));
        stroke(
            line,
            viewport,
            &curve_line(&self.curve),
            palette.line,
            window,
        );
    }
}

fn paint_grid(viewport: Viewport, color: Hsla, window: &mut Window) {
    let mut line = |ends: [Point<f64>; 2]| {
        let path = PathBuilder::stroke(viewport.length(1.));
        stroke(path, viewport, &ends, color, window);
    };
    for value in GRID_VALUES.map(f64::from) {
        let (x, y) = (temp_to_x(value), speed_to_y(value));
        line([PLOT_TOP, PLOT_BOTTOM].map(|y| Point { x, y }));
        line([PLOT_LEFT, PLOT_RIGHT].map(|x| Point { x, y }));
    }
}

fn paint_labels(viewport: Viewport, color: Hsla, window: &mut Window, cx: &mut App) {
    for value in GRID_VALUES {
        let temp = Point {
            x: temp_to_x(f64::from(value)),
            y: PLOT_BOTTOM + 16.,
        };
        let label = format!("{value}\u{b0}");
        paint_label(viewport, temp, label, TextAlign::Center, color, window, cx);

        let speed = Point {
            x: PLOT_LEFT - 8.,
            y: speed_to_y(f64::from(value)) + 4.,
        };
        let label = format!("{value}%");
        paint_label(viewport, speed, label, TextAlign::Right, color, window, cx);
    }
}

/// Paints text whose baseline is centered on or ends at `anchor`.
fn paint_label(
    viewport: Viewport,
    anchor: Point<f64>,
    text: String,
    align: TextAlign,
    color: Hsla,
    window: &mut Window,
    cx: &mut App,
) {
    let mut run = window.text_style().to_run(text.len());
    run.color = color;
    let line = window.text_system().shape_line(
        SharedString::from(text),
        viewport.length(LABEL_SIZE),
        &[run],
        None,
    );
    let shift = match align {
        TextAlign::Center => line.width() / 2.,
        TextAlign::Right => line.width(),
        TextAlign::Left => Pixels::ZERO,
    };
    let origin = viewport.locate(anchor) - point(shift, line.ascent);
    // A label that fails to paint only leaves the axis without it.
    let _ = line.paint(
        origin,
        line.ascent + line.descent,
        TextAlign::Left,
        None,
        window,
        cx,
    );
}

fn paint_marker(viewport: Viewport, position: Point<f64>, color: Hsla, window: &mut Window) {
    let dashes = [viewport.length(4.), viewport.length(3.)];
    let line = PathBuilder::stroke(viewport.length(1.5)).dash_array(&dashes);
    let ends = [PLOT_TOP, PLOT_BOTTOM].map(|y| Point { x: position.x, y });
    stroke(line, viewport, &ends, color, window);

    paint_dot(viewport, position, MARKER_RADIUS, color, window);
}

/// Paints a filled circle. Unlike a rounded box it is not snapped to whole
/// pixels, so it stays round and centered on the line at any scale.
pub fn paint_dot(
    viewport: Viewport,
    center: Point<f64>,
    radius: f64,
    color: Hsla,
    window: &mut Window,
) {
    let radius = viewport.length(radius);
    let center = viewport.locate(center);
    let (left, right) = (center.x - radius, center.x + radius);
    let mut path = PathBuilder::fill();
    path.move_to(point(left, center.y));
    for x in [right, left] {
        let radii = point(radius, radius);
        path.arc_to(radii, Pixels::ZERO, false, true, point(x, center.y));
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// Strokes a line through chart positions.
fn stroke(
    mut path: PathBuilder,
    viewport: Viewport,
    line: &[Point<f64>],
    color: Hsla,
    window: &mut Window,
) {
    let mut positions = line.iter().map(|&position| viewport.locate(position));
    let Some(start) = positions.next() else {
        return;
    };
    path.move_to(start);
    for position in positions {
        path.line_to(position);
    }
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
