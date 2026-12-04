use std::collections::BTreeMap;
use std::process::Command;

use active_win_pos_rs::get_active_window;
use domain::program::Program;

use super::program_title::describe;
use crate::exe_name::exe_name;

pub fn foreground_program() -> Option<String> {
    let window = get_active_window().ok()?;
    // On macOS the window reports its .app bundle; the picker lists the executable inside, so look that up.
    let output = Command::new("ps")
        .args(["-p", &window.process_id.to_string(), "-o", "comm="])
        .output()
        .ok()?;
    let path = String::from_utf8_lossy(&output.stdout);
    let name = exe_name(path.trim());
    Some(if name.is_empty() {
        exe_name(&window.process_path.to_string_lossy())
    } else {
        name
    })
}

/// macOS: only the main executable of an app bundle (what has windows), not helpers, agents or command-line tools.
#[cfg(target_os = "macos")]
fn is_app(path: &str) -> bool {
    path.matches(".app/").count() == 1 && path.contains(".app/Contents/MacOS/")
}

#[cfg(not(target_os = "macos"))]
fn is_app(_: &str) -> bool {
    true
}

// shortcut: apps are told apart by their bundle path, not by owning a window; use the window list if that is not enough
pub fn running_programs() -> Vec<Program> {
    let Ok(output) = Command::new("ps").args(["-x", "-o", "comm="]).output() else {
        return Vec::new();
    };
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(str::trim)
        .filter(|path| is_app(path))
        .map(describe)
        .filter(|program| !program.exe.is_empty())
        .map(|program| (program.exe.clone(), program))
        .collect::<BTreeMap<_, _>>()
        .into_values()
        .collect()
}
