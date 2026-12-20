//! Window shell: header navigation, the active page, and theme syncing.

use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::TitleBar;
use gpui_kit::{
    div, prelude::*, relative, App, Context, Decorations, Entity, FontWeight, IntoElement, Render,
    Role, ScrollHandle, Subscription, TestSupportExt, Window,
};

use super::gear::gear_backdrop;
use super::model::AppModel;
use super::pages::{AboutPage, CurvesPage, DashboardPage, ServicePage, SettingsPage};
use super::theme::{self, Palette};
use super::widgets::{banner, focus_ring, Tone};
use super::TITLE;
use crate::models::ProbeStatus;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Dashboard,
    Curves,
    Service,
    Settings,
    About,
}

impl Tab {
    const ALL: [Self; 5] = [
        Self::Dashboard,
        Self::Curves,
        Self::Service,
        Self::Settings,
        Self::About,
    ];

    fn id(self) -> &'static str {
        match self {
            Self::Dashboard => "tab-dashboard",
            Self::Curves => "tab-curves",
            Self::Service => "tab-service",
            Self::Settings => "tab-settings",
            Self::About => "tab-about",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Dashboard => "Dashboard",
            Self::Curves => "Fan Curves",
            Self::Service => "Service",
            Self::Settings => "Settings",
            Self::About => "About",
        }
    }
}

/// Root view of the window.
pub struct AppView {
    model: Entity<AppModel>,
    tab: Tab,
    dashboard: Entity<DashboardPage>,
    curves: Entity<CurvesPage>,
    service: Entity<ServicePage>,
    settings: Entity<SettingsPage>,
    about: Entity<AboutPage>,
    scroll: ScrollHandle,
    _subscriptions: Vec<Subscription>,
}

impl AppView {
    pub fn new(model: Entity<AppModel>, window: &mut Window, cx: &mut App) -> Entity<Self> {
        cx.new(|cx| {
            let mut preference = model.read(cx).settings().theme;
            theme::apply(preference, Some(window), cx);
            let subscriptions = vec![
                cx.observe_in(&model, window, move |_, model, window, cx| {
                    let next = model.read(cx).settings().theme;
                    if next != preference {
                        preference = next;
                        theme::apply(next, Some(window), cx);
                    }
                    cx.notify();
                }),
                cx.observe_window_appearance(window, |this: &mut Self, window, cx| {
                    theme::apply(this.model.read(cx).settings().theme, Some(window), cx);
                }),
            ];
            Self {
                tab: Tab::Dashboard,
                dashboard: cx.new(|cx| DashboardPage::new(model.clone(), window, cx)),
                curves: cx.new(|cx| CurvesPage::new(model.clone(), window, cx)),
                service: cx.new(|cx| ServicePage::new(model.clone(), window, cx)),
                settings: cx.new(|cx| SettingsPage::new(model.clone(), window, cx)),
                about: cx.new(|cx| AboutPage::new(window, cx)),
                model,
                scroll: ScrollHandle::new(),
                _subscriptions: subscriptions,
            }
        })
    }

    fn select(&mut self, tab: Tab, cx: &mut Context<Self>) {
        self.tab = tab;
        match tab {
            Tab::Service => self.service.update(cx, ServicePage::refresh),
            Tab::Settings => self.settings.update(cx, SettingsPage::refresh),
            Tab::Dashboard => self.dashboard.update(cx, DashboardPage::refresh),
            Tab::Curves | Tab::About => {}
        }
        cx.notify();
    }

    fn header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap_1()
            .border_b_1()
            .border_color(palette.border)
            .px_3()
            .py_2()
            .child(
                div()
                    .mr_4()
                    .text_base()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(TITLE),
            )
            .child(self.tabs(cx))
    }

    fn tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        div()
            .id("tabs")
            .role(Role::TabList)
            .aria_label("Pages")
            .flex()
            .gap_1()
            .children(Tab::ALL.map(|tab| {
                let selected = tab == self.tab;
                div()
                    .id(tab.id())
                    .tab_index(0)
                    .focus_visible(|style| style.shadow(focus_ring(cx)))
                    .role(Role::Tab)
                    .aria_label(tab.label())
                    .aria_selected(selected)
                    .test_support()
                    .rounded_md()
                    .px_3()
                    .py_1p5()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .map(|this| {
                        if selected {
                            this.bg(palette.accent).text_color(palette.on_accent)
                        } else {
                            this.text_color(palette.label)
                                .hover(|style| style.bg(palette.hover))
                        }
                    })
                    .child(tab.label())
                    .on_click(cx.listener(move |this, _, _, cx| this.select(tab, cx)))
            }))
    }

    fn unavailable_banner(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let probe = self.model.read(cx).snapshot()?.probe;
        let label = match probe {
            ProbeStatus::Ready => return None,
            ProbeStatus::ServiceDown => "service-down",
            ProbeStatus::Unsupported => "unsupported",
            ProbeStatus::NotInstalled => "not-installed",
        };
        (self.tab != Tab::Service).then(|| {
            banner("unavailable", Tone::Error, cx)
                .test_support()
                .mb_3()
                .flex()
                .flex_wrap()
                .gap_x_1()
                .child(format!("fw-fanctrl is unavailable ({label}). See the"))
                .child(
                    div()
                        .id("go-to-service")
                        .role(Role::Link)
                        .aria_label("Service page")
                        .tab_index(0)
                        .test_support()
                        .rounded_sm()
                        .focus_visible(|style| style.shadow(focus_ring(cx)))
                        .underline()
                        .cursor_pointer()
                        .child("Service page")
                        .on_click(cx.listener(|this, _, _, cx| this.select(Tab::Service, cx))),
                )
                .child("for details.")
        })
    }

    fn page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("page")
            .test_support()
            .track_scroll(&self.scroll)
            .size_full()
            .overflow_y_scroll()
            .p_4()
            .children(self.unavailable_banner(cx))
            .map(|page| match self.tab {
                Tab::Dashboard => page.child(self.dashboard.clone()),
                Tab::Curves => page.child(self.curves.clone()),
                Tab::Service => page.child(self.service.clone()),
                Tab::Settings => page.child(self.settings.clone()),
                Tab::About => page.child(self.about.clone()),
            })
    }
}

impl Render for AppView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = Palette::of(cx);
        div()
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .bg(palette.background)
            .text_color(palette.foreground)
            .line_height(relative(10. / 7.))
            .child(gear_backdrop(cx))
            // Some desktops, GNOME among them, leave the title bar to the app.
            .when(
                matches!(window.window_decorations(), Decorations::Client { .. }),
                |view| view.child(TitleBar::new().child(div().text_sm().child(TITLE))),
            )
            .child(self.header(cx))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(self.page(cx))
                    .vertical_scrollbar(&self.scroll),
            )
    }
}

#[cfg(test)]
mod tests;
