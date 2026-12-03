use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use application::session::Session;
use gpui_kit::component::theme::{Theme, ThemeMode};
use gpui_kit::{AnyWindowHandle, App, QuitMode, application, assets, init};
use infrastructure::{mouse_hook, working_set};
use ui::tray::{Tray, TrayCommand};
use ui::{anchor, settings_window, toast, tray_menu};

use domain::update::Release;
use ui::update_window;

use crate::actions::{settings_actions, update_actions};

/// Lightness added to the Kit's dark palette.
const LIFT: f32 = 0.05;
const TICK: Duration = Duration::from_millis(16);
/// Ticks without a window (about 5 s) before idle memory is handed back to Windows.
const TRIM_AFTER: u32 = 300;

pub fn run(session: Arc<Session>, toasts: Receiver<(i32, i32)>, updates: Receiver<Release>) {
    application()
        .with_assets(assets::Assets)
        // the tray, not a window, keeps the app alive
        .with_quit_mode(QuitMode::Explicit)
        .run(move |cx: &mut App| {
            init(cx);
            // macOS needs NSApplication running before a status item exists
            let tray = match Tray::new(session.is_enabled()) {
                Ok(tray) => tray,
                Err(error) => {
                    eprintln!("{error}");
                    cx.quit();
                    return;
                }
            };
            Theme::change(ThemeMode::Dark, None, cx);
            Theme::update(cx, |theme| {
                theme.background.l += LIFT;
                theme.group_box.l += LIFT;
            });
            let (commands, menu_commands) = mpsc::channel();
            tray_menu::on_command(cx, move |command| {
                commands.send(command).ok();
            });
            let mut window: Option<AnyWindowHandle> = None;
            // opened up front: creating it on the first right-click delays the menu and lets the cursor drift
            let anchor: Option<AnyWindowHandle> = anchor::open(cx);
            // where the tray was right-clicked: by the time "Settings" is picked the cursor is down in the menu
            let mut menu_at = (0, 0);
            let mut quiet = 0u32;
            cx.spawn(async move |cx| {
                loop {
                    cx.background_executor().timer(TICK).await;
                    cx.update(|cx| {
                        while let Ok(at) = toasts.try_recv() {
                            toast::show(cx, at);
                        }
                        while let Ok(release) = updates.try_recv() {
                            update_window::open(
                                cx,
                                update_actions(&session, release),
                                mouse_hook::cursor_position(),
                            );
                        }
                        while let Some(command) =
                            tray.poll().or_else(|| menu_commands.try_recv().ok())
                        {
                            if command == TrayCommand::Menu {
                                if let Some(anchor) = anchor {
                                    let at = mouse_hook::cursor_position();
                                    menu_at = at;
                                    tray_menu::show(cx, anchor, at, session.is_enabled());
                                }
                                continue;
                            }
                            handle(command, &session, &tray, &mut window, menu_at, cx);
                        }
                        let shown = cx.windows().len() > usize::from(anchor.is_some());
                        quiet = if shown { 0 } else { quiet.saturating_add(1) };
                        if quiet == TRIM_AFTER {
                            working_set::trim();
                        }
                    });
                }
            })
            .detach();
        });
}

fn handle(
    command: TrayCommand,
    session: &Arc<Session>,
    tray: &Tray,
    window: &mut Option<AnyWindowHandle>,
    menu_at: (i32, i32),
    cx: &mut App,
) {
    match command {
        TrayCommand::Toggle => {
            tray.set_enabled(session.toggle()).ok();
        }
        TrayCommand::Settings => open_settings(session, window, menu_at, cx),
        TrayCommand::Exit => cx.quit(),
        TrayCommand::Menu => {}
    }
}

fn open_settings(
    session: &Arc<Session>,
    window: &mut Option<AnyWindowHandle>,
    at: (i32, i32),
    cx: &mut App,
) {
    // The tray app is never the active app, so macOS would otherwise leave the window behind others.
    cx.activate(true);
    let open = window.filter(|handle| cx.windows().contains(handle));
    match open {
        Some(handle) => {
            handle
                .update(cx, |_, window, _| window.activate_window())
                .ok();
        }
        None => *window = settings_window::open(cx, settings_actions(session), at),
    }
}
