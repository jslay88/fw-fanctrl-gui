use gpui_kit::{
    div, prelude::*, px, Context, ElementId, FontWeight, IntoElement, Render, TestSupportExt,
    Window,
};

use crate::ui::theme::Palette;
use crate::ui::widgets::{card, link};
use crate::ui::TITLE;

const LINKS: [(&str, &str, &str); 4] = [
    (
        "link-homepage",
        "https://github.com/jslay88/fw-fanctrl-gui",
        "Project homepage",
    ),
    (
        "link-issues",
        "https://github.com/jslay88/fw-fanctrl-gui/issues",
        "Report an issue",
    ),
    (
        "link-releases",
        "https://github.com/jslay88/fw-fanctrl-gui/releases",
        "Release notes",
    ),
    (
        "link-upstream",
        "https://github.com/TamtamHero/fw-fanctrl",
        "fw-fanctrl (the service this app controls)",
    ),
];

/// App identity, version, license, and useful links.
pub struct AboutPage;

impl AboutPage {
    pub fn new(_window: &mut Window, _cx: &mut Context<Self>) -> Self {
        Self
    }
}

impl Render for AboutPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        let identity = card(None, cx)
            .gap_1()
            .child(
                div()
                    .text_lg()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(TITLE),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(palette.muted)
                    .child(concat!("Version ", env!("CARGO_PKG_VERSION"))),
            )
            .child(div().mt_2().text_sm().child(
                "A desktop companion for fw-fanctrl on Framework laptops: edit fan curves \
                 graphically, watch live temperatures and fan speeds, switch strategies from the \
                 tray, and manage the service.",
            ));
        let links = div()
            .flex()
            .flex_col()
            .items_start()
            .gap_1p5()
            .text_sm()
            .children(LINKS.map(|(id, url, label)| {
                link(ElementId::from(id), url, label)
                    .test_support()
                    .text_color(palette.accent_text)
                    .hover(|style| style.text_color(palette.accent_hover))
            }));
        div()
            .max_w(px(576.))
            .flex()
            .flex_col()
            .gap_3()
            .child(identity)
            .child(card(Some("Links"), cx).child(links))
            .child(card(Some("License"), cx).child(div().text_sm().child(
                "Released under the MIT License. Copyright © 2026 jslay. This project is not \
                 affiliated with Framework Computer Inc.",
            )))
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::test::TestWindowExt;
    use gpui_kit::{AppContext, TestAppContext};

    use super::{AboutPage, LINKS};
    use crate::ui::testing::{self, act};

    #[gpui_kit::test]
    fn links_open_in_the_browser(cx: &mut TestAppContext) {
        cx.update(gpui_kit::init);
        let (window, _) = testing::open(cx, |window, cx| cx.new(|cx| AboutPage::new(window, cx)));
        for (id, url, label) in LINKS {
            act(window, cx, |window, cx| {
                assert_eq!(window.find(id).label(), Some(label));
                window.click(id, cx);
            });
            assert_eq!(cx.opened_url().as_deref(), Some(url));
        }
    }
}
