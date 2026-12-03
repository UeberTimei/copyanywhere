use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use domain::program::Program;
use domain::settings::Settings;
use gpui_kit::{
    AnyWindowHandle, App, BackgroundExecutor, Bounds, Context, Window, WindowBounds, WindowOptions,
    open_window, prelude::*, px, size,
};

use crate::native_window::{Shape, Spot, animate_open, handle_of, opening_origin, show_at};
use crate::placement::centered_above;
use crate::settings_logic::{self, Feature};
use crate::theme;

const BROWSE_SETTLE: Duration = Duration::from_millis(500);

pub struct SettingsActions {
    pub settings: Settings,
    pub enabled: bool,
    pub save: Rc<dyn Fn(Settings)>,
    pub running_programs: Arc<dyn Fn() -> Vec<Program>>,
    pub pick_program: Rc<dyn Fn() -> Option<Program>>,
}

pub struct SettingsView {
    pub(crate) settings: Settings,
    pub(crate) enabled: bool,
    pub(crate) picker_open: bool,
    pub(crate) picker_toggles: usize,
    browsing: bool,
    closing: bool,
    shape: Option<Shape>,
    programs: Vec<Program>,
    save: Rc<dyn Fn(Settings)>,
    running_programs: Arc<dyn Fn() -> Vec<Program>>,
    pick_program: Rc<dyn Fn() -> Option<Program>>,
}

pub fn open(cx: &mut App, actions: SettingsActions, at: (i32, i32)) -> Option<AnyWindowHandle> {
    let logical_size = (theme::WINDOW_WIDTH, theme::WINDOW_HEIGHT);
    let spot = Spot {
        at,
        logical_size,
        origin: centered_above,
        activate: true,
    };
    let bounds = Bounds::new(
        opening_origin(cx, &spot),
        size(px(logical_size.0), px(logical_size.1)),
    );
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: None,
        is_resizable: false,
        is_movable: false,
        // macOS animates a window only when it is ordered front after its animation behavior is set
        show: !cfg!(target_os = "macos"),
        ..Default::default()
    };
    let mut shape = None;
    let (handle, _) = open_window(options, cx, |window, cx| {
        shape = animate_open(window);
        cx.new(|cx| {
            cx.observe_window_activation(window, |this: &mut SettingsView, window, cx| {
                // The browse dialog takes focus on purpose; every other focus loss means a click elsewhere.
                if !window.is_window_active() && !this.browsing {
                    this.close(window, cx);
                }
            })
            .detach();
            SettingsView::new(actions, shape)
        })
    })
    .ok()?;
    cx.spawn(async move |cx| {
        if let Ok(Some(hwnd)) = handle.update(cx, |_, window, _| handle_of(window)) {
            show_at(hwnd, &spot);
        }
        #[cfg(target_os = "macos")]
        handle
            .update(cx, |_, window, _| window.activate_window())
            .ok();
        if let Some(shape) = shape {
            shape.raise();
            let executor = cx.background_executor().clone();
            tween(&executor, shape, true, || {
                handle.update(cx, |_, _, _| ()).is_ok()
            })
            .await;
        }
    })
    .detach();
    Some(handle)
}

/// Grows (or shrinks) the window's height from (or to) nothing, stopping early if the window goes away.
async fn tween(
    executor: &BackgroundExecutor,
    shape: Shape,
    grow: bool,
    mut alive: impl FnMut() -> bool,
) {
    const FRAME: Duration = Duration::from_millis(8);
    let total = Duration::from_millis(theme::WINDOW_ANIMATION_MS);
    // Progress follows the clock, not the tick count, so a late tick does not make a visible hitch.
    let start = Instant::now();
    loop {
        executor.timer(FRAME).await;
        if !alive() {
            return;
        }
        let t = (start.elapsed().as_secs_f64() / total.as_secs_f64()).min(1.0);
        let eased = 1.0 - (1.0 - t).powi(3);
        shape.set_fraction(if grow { eased } else { 1.0 - eased });
        if t >= 1.0 {
            return;
        }
    }
}

impl SettingsView {
    fn new(actions: SettingsActions, shape: Option<Shape>) -> Self {
        let programs = (actions.running_programs)();
        Self {
            programs,
            settings: actions.settings,
            enabled: actions.enabled,
            picker_open: false,
            picker_toggles: 0,
            browsing: false,
            closing: false,
            shape,
            save: actions.save,
            running_programs: actions.running_programs,
            pick_program: actions.pick_program,
        }
    }

    /// Shrinks the window shut (or just closes it where it cannot shrink).
    pub(crate) fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.closing {
            return;
        }
        self.closing = true;
        match self.shape {
            Some(shape) => window
                .spawn(cx, async move |cx| {
                    let executor = cx.background_executor().clone();
                    tween(&executor, shape, false, || cx.update(|_, _| ()).is_ok()).await;
                    cx.update(|window, _| window.remove_window()).ok();
                })
                .detach(),
            None => window.remove_window(),
        }
    }

    pub(crate) fn pickable(&self) -> Vec<Program> {
        settings_logic::pickable_programs(self.programs.clone(), &self.settings.excluded)
    }

    /// Excluded programs, titled whenever a running or browsed program told us their name.
    pub(crate) fn excluded_programs(&self) -> Vec<Program> {
        self.settings
            .excluded
            .iter()
            .map(|exe| {
                let known = self
                    .programs
                    .iter()
                    .find(|p| p.exe.eq_ignore_ascii_case(exe));
                known.cloned().unwrap_or_else(|| Program::bare(exe))
            })
            .collect()
    }

    fn remember(&mut self, program: Program) {
        match self.programs.iter_mut().find(|p| p.exe == program.exe) {
            Some(known) => *known = program,
            None => self.programs.push(program),
        }
    }

    pub(crate) fn toggle_feature(&mut self, feature: Feature, cx: &mut Context<Self>) {
        self.change(
            |settings| settings_logic::apply_toggle(settings, feature),
            cx,
        );
    }

    pub(crate) fn remove_program(&mut self, name: &str, cx: &mut Context<Self>) {
        self.change(|settings| settings.excluded.remove(name), cx);
    }

    pub(crate) fn add_program(&mut self, name: &str, cx: &mut Context<Self>) {
        self.picker_open = false;
        self.change(
            |settings| {
                settings.excluded.add(name);
            },
            cx,
        );
    }

    pub(crate) fn browse_program(&mut self, cx: &mut Context<Self>) {
        // Native dialogs must open on the main thread (AppKit on macOS), which foreground tasks run on.
        let pick = Rc::clone(&self.pick_program);
        self.browsing = true;
        cx.spawn(async move |this, cx| {
            let picked = pick();
            // The dialog's close reports the window as inactive a moment later; that is not a click elsewhere.
            cx.background_executor().timer(BROWSE_SETTLE).await;
            this.update(cx, |this, _| this.browsing = false).ok();
            if let Some(program) = picked {
                this.update(cx, |this, cx| {
                    let exe = program.exe.clone();
                    this.remember(program);
                    this.add_program(&exe, cx);
                })
                .ok();
            }
        })
        .detach();
    }

    pub(crate) fn toggle_picker(&mut self, cx: &mut Context<Self>) {
        self.picker_open = !self.picker_open;
        if self.picker_open {
            for program in (self.running_programs)() {
                self.remember(program);
            }
        }
        self.picker_toggles += 1;
        cx.notify();
    }

    fn change(&mut self, change: impl FnOnce(&mut Settings), cx: &mut Context<Self>) {
        change(&mut self.settings);
        (self.save)(self.settings.clone());
        cx.notify();
    }
}
