//! Coordinate mapping between curve values, chart units, and the window.
//!
//! The chart is laid out in a fixed 640x400 unit space that scales with the
//! rendered width. The y axis points down, like the window's.

use gpui_kit::{point, Bounds, Pixels, Point, Size};

use crate::curve::{speed_at, MAX_SPEED, MAX_TEMP};
use crate::models::CurvePoint;

pub const VIEW_WIDTH: f64 = 640.;
pub const VIEW_HEIGHT: f64 = 400.;

/// Edges of the plot area inside the axis margins.
pub const PLOT_LEFT: f64 = 44.;
pub const PLOT_RIGHT: f64 = VIEW_WIDTH - 16.;
pub const PLOT_TOP: f64 = 16.;
pub const PLOT_BOTTOM: f64 = VIEW_HEIGHT - 36.;

const PLOT_WIDTH: f64 = PLOT_RIGHT - PLOT_LEFT;
const PLOT_HEIGHT: f64 = PLOT_BOTTOM - PLOT_TOP;

pub fn temp_to_x(temp: f64) -> f64 {
    PLOT_LEFT + temp / f64::from(MAX_TEMP) * PLOT_WIDTH
}

pub fn speed_to_y(speed: f64) -> f64 {
    PLOT_BOTTOM - speed / f64::from(MAX_SPEED) * PLOT_HEIGHT
}

/// Chart position of a curve point.
pub fn position_of(point: CurvePoint) -> Point<f64> {
    Point {
        x: temp_to_x(f64::from(point.temp)),
        y: speed_to_y(f64::from(point.speed)),
    }
}

/// The curve's line, extended flat to both edges of the plot.
pub fn curve_line(curve: &[CurvePoint]) -> Vec<Point<f64>> {
    let (Some(first), Some(last)) = (curve.first(), curve.last()) else {
        return Vec::new();
    };
    let start = CurvePoint { temp: 0, ..*first };
    let end = CurvePoint {
        temp: MAX_TEMP,
        ..*last
    };
    std::iter::once(start)
        .chain(curve.iter().copied())
        .chain(std::iter::once(end))
        .map(position_of)
        .collect()
}

/// Where a live temperature sits on the curve, kept inside the plot.
pub fn live_position(curve: &[CurvePoint], temp: f64) -> Point<f64> {
    Point {
        x: temp_to_x(temp.clamp(0., f64::from(MAX_TEMP))),
        y: speed_to_y(speed_at(curve, temp)),
    }
}

/// The chart as rendered in the window.
#[derive(Debug, Clone, Copy, Default)]
pub struct Viewport {
    pub bounds: Bounds<Pixels>,
}

impl Viewport {
    fn scale(self) -> f64 {
        f64::from(self.bounds.size.width) / VIEW_WIDTH
    }

    /// Window length of a length in chart units.
    pub fn length(self, units: f64) -> Pixels {
        Pixels::from(units * self.scale())
    }

    /// Window position of a chart position.
    pub fn locate(self, position: Point<f64>) -> Point<Pixels> {
        self.bounds.origin + point(self.length(position.x), self.length(position.y))
    }

    /// Temperature and speed under a window position; outside the plot they
    /// run past the axis ranges.
    pub fn values_at(self, position: Point<Pixels>) -> (f64, f64) {
        let offset = position - self.bounds.origin;
        let x = f64::from(offset.x) / self.scale();
        let y = f64::from(offset.y) / self.scale();
        (
            (x - PLOT_LEFT) / PLOT_WIDTH * f64::from(MAX_TEMP),
            (PLOT_BOTTOM - y) / PLOT_HEIGHT * f64::from(MAX_SPEED),
        )
    }

    /// Offset from the chart's corner that opens a popup at a window position
    /// without it leaving the chart.
    pub fn popup_offset(self, position: Point<Pixels>, popup: Size<Pixels>) -> Point<Pixels> {
        let offset = position - self.bounds.origin;
        let chart = self.bounds.size;
        point(
            offset.x.min(chart.width - popup.width).max(Pixels::ZERO),
            offset.y.min(chart.height - popup.height).max(Pixels::ZERO),
        )
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{px, size};

    use super::*;

    const CURVE: [CurvePoint; 2] = [
        CurvePoint {
            temp: 40,
            speed: 20,
        },
        CurvePoint {
            temp: 80,
            speed: 100,
        },
    ];

    /// Rendered at twice the nominal size, away from the window's corner.
    fn viewport() -> Viewport {
        Viewport {
            bounds: Bounds::new(point(px(100.), px(50.)), size(px(1280.), px(800.))),
        }
    }

    fn assert_near(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 0.001,
            "{actual} is not {expected}"
        );
    }

    #[test]
    fn axis_extremes_map_to_the_plot_edges() {
        assert_near(temp_to_x(0.), PLOT_LEFT);
        assert_near(temp_to_x(100.), PLOT_RIGHT);
        assert_near(speed_to_y(0.), PLOT_BOTTOM);
        assert_near(speed_to_y(100.), PLOT_TOP);
    }

    #[test]
    fn window_positions_map_back_to_curve_values() {
        let position = viewport().locate(Point {
            x: temp_to_x(70.),
            y: speed_to_y(40.),
        });
        let (temp, speed) = viewport().values_at(position);
        assert_near(temp, 70.);
        assert_near(speed, 40.);
    }

    #[test]
    fn positions_outside_the_plot_run_past_the_axes() {
        let (temp, speed) = viewport().values_at(viewport().bounds.origin);
        assert!(temp < 0.);
        assert!(speed > 100.);
    }

    #[test]
    fn lengths_scale_with_the_rendered_width() {
        assert_eq!(viewport().length(8.), px(16.));
    }

    #[test]
    fn the_line_runs_flat_to_both_edges() {
        let line = curve_line(&CURVE);
        assert_eq!(line.len(), 4);
        assert_near(line[0].x, PLOT_LEFT);
        assert_near(line[0].y, line[1].y);
        assert_near(line[3].x, PLOT_RIGHT);
        assert_near(line[3].y, line[2].y);
        assert_eq!(curve_line(&[]), []);
    }

    #[test]
    fn the_live_position_follows_the_curve_inside_the_plot() {
        let middle = live_position(&CURVE, 60.);
        assert_near(middle.x, temp_to_x(60.));
        assert_near(middle.y, speed_to_y(60.));
        assert_near(live_position(&CURVE, 120.).x, PLOT_RIGHT);
        assert_near(live_position(&CURVE, -5.).x, PLOT_LEFT);
    }

    #[test]
    fn popups_stay_inside_the_chart() {
        let popup = size(px(176.), px(130.));
        let origin = viewport().bounds.origin;
        let offset_for = |x, y| viewport().popup_offset(origin + point(px(x), px(y)), popup);

        assert_eq!(offset_for(300., 200.), point(px(300.), px(200.)));
        assert_eq!(offset_for(1276., 796.), point(px(1104.), px(670.)));

        let tiny = Viewport {
            bounds: Bounds::new(origin, size(px(100.), px(62.5))),
        };
        assert_eq!(
            tiny.popup_offset(origin + point(px(50.), px(50.)), popup),
            Point::default()
        );
    }
}
