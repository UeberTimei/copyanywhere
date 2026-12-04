use gpui_kit::component::ActiveTheme;
use gpui_kit::{App, Div, div, prelude::*};

pub const LAUNCH_AT_LOGIN: &str = if cfg!(target_os = "windows") {
    "Launch with Windows"
} else {
    "Launch at login"
};

pub fn muted(text: &'static str, cx: &App) -> Div {
    div()
        .text_xs()
        .text_color(cx.theme().muted_foreground)
        .child(text)
}
