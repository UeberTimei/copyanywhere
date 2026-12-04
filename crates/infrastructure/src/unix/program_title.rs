use domain::program::Program;

use crate::exe_name::exe_name;

// shortcut: the title is the enclosing .app bundle name (macOS only), read .desktop / Info.plist names if that is not enough
pub fn describe(path: &str) -> Program {
    Program {
        exe: exe_name(path),
        title: bundle_name(path),
    }
}

fn bundle_name(path: &str) -> Option<String> {
    path.split('/')
        .filter_map(|part| part.strip_suffix(".app"))
        .next_back()
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::bundle_name;

    #[test]
    fn bundle_name_is_the_app_directory_without_extension() {
        let path = "/Applications/Ghostty.app/Contents/MacOS/ghostty";
        assert_eq!(bundle_name(path).as_deref(), Some("Ghostty"));
    }

    #[test]
    fn bundle_name_is_none_for_plain_binaries() {
        assert_eq!(bundle_name("/usr/bin/ps"), None);
    }
}
