//! The window's pages.

mod performance;
mod processes;
mod settings;
mod widgets;

use nsh_base::{button, tab, tabs, theme};
use nsh_core::prelude::*;

use crate::strings;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Performance,
    Processes,
    Settings,
}

/// The window's content: the tab bar and the page it shows.
pub fn main_view() -> impl IntoElement {
    let page = signal(Page::Performance);
    let page_tab = move |p: Page, label: &'static str| {
        tab()
            .test_id(label)
            .selected(move || page.get() == p)
            .on_press(move |_: &()| page.set(p))
            .px_4()
            .py_2()
            .child(text(label).text_sm().font_weight(FontWeight::MEDIUM).text_color(move || {
                if page.get() == p { theme().foreground } else { theme().muted_foreground }
            }))
    };
    view()
        .flex_1()
        .bg(move || theme().background)
        .text_color(move || theme().foreground)
        .child(
            view()
                .flex_row()
                .items_center()
                .px_2()
                .border_b_1()
                .border_color(move || theme().border)
                .child(
                    tabs()
                        .flex_row()
                        .indicator_style(|s| s.bottom(px(0.0)).h(px(2.0)).bg(move || theme().primary))
                        .child(page_tab(Page::Performance, strings::TAB_PERFORMANCE))
                        .child(page_tab(Page::Processes, strings::TAB_PROCESSES)),
                )
                .child(view().flex_1())
                .child(
                    button()
                        .test_id("settings")
                        .accessibility_label(strings::SETTINGS)
                        .selected(move || page.get() == Page::Settings)
                        .on_press(move || page.set(if page.get_untracked() == Page::Settings { Page::Performance } else { Page::Settings }))
                        .px_3()
                        .py_1()
                        .rounded_md()
                        .hover(|s| s.bg(move || theme().accent))
                        .child(text("⚙").text_lg()),
                ),
        )
        .child(dynamic(move || match page.get() {
            Page::Performance => performance::performance_page().into_element(),
            Page::Processes => processes::processes_page().into_element(),
            Page::Settings => settings::settings_page().into_element(),
        }))
}
