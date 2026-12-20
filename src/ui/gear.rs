//! Decorative gear watermark behind the page content.

use std::borrow::Cow;

use gpui_kit::{prelude::*, px, svg, App, AssetSource, IntoElement, Result, SharedString};

use super::theme::Palette;

const GEAR_PATH: &str = "gear.svg";
const GEAR_SVG: &[u8] = include_bytes!("gear.svg");

/// The library's icons plus the gear.
pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if path == GEAR_PATH {
            return Ok(Some(Cow::Borrowed(GEAR_SVG)));
        }
        gpui_kit::assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        gpui_kit::assets::Assets.list(path)
    }
}

/// Gear bleeding off the bottom right corner of its (relative) parent.
pub fn gear_backdrop(cx: &App) -> impl IntoElement {
    svg()
        .path(GEAR_PATH)
        .absolute()
        .right(px(-160.))
        .bottom(px(-176.))
        .size(px(736.))
        .text_color(Palette::of(cx).watermark)
}
