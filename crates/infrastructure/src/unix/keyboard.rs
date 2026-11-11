use enigo::Direction::{Click, Press, Release};
use enigo::{Direction, Enigo, Key, Keyboard, Settings};

#[cfg(target_os = "macos")]
const MODIFIER: Key = Key::Meta;
#[cfg(not(target_os = "macos"))]
const MODIFIER: Key = Key::Control;

// Unicode('c') makes enigo call TSM (layout lookup), which asserts the main queue on macOS;
// we run on a worker thread, so use the raw ANSI C keycode (kVK_ANSI_C = 8) instead.
#[cfg(target_os = "macos")]
const C: Key = Key::Other(8);
#[cfg(not(target_os = "macos"))]
const C: Key = Key::Unicode('c');

const COPY: [(Key, Direction); 3] = [
    (MODIFIER, Press),
    (C, Click),
    (MODIFIER, Release),
];

pub fn send_copy_shortcut() {
    let Ok(mut enigo) = Enigo::new(&Settings::default()) else {
        return;
    };
    for (key, direction) in COPY {
        let _ = enigo.key(key, direction);
    }
}
