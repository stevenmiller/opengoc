// SPDX-License-Identifier: GPL-3.0-or-later
use std::path::{Path, PathBuf};

const HEADLESS_ARGS: &[&str] = &["--png", "--menu-png", "--menu-click", "--save-out"];

pub(crate) fn version_line(app_name: &str, version: &str, build_id: &str) -> String {
    format!("{app_name} {version} (build {build_id})")
}

/// Whether a message box may be shown at all: not in a headless run (`--png`, `--menu-png`, `--menu-click`,
/// `--save-out`) and not with `--no-message-box` (the launcher's probes pass it).
pub(crate) fn show_message_boxes(args: &[String]) -> bool {
    !args.iter().any(|arg| arg == "--no-message-box" || HEADLESS_ARGS.contains(&arg.as_str()))
}

pub(crate) fn show_missing_install_dialog(args: &[String]) -> bool {
    show_message_boxes(args)
}

pub(crate) fn crash_log_path(local_app_data: &Path, timestamp_ms: u128, pid: u32) -> PathBuf {
    local_app_data
        .join("OpenGOC")
        .join("crash-logs")
        .join(format!("crash-{timestamp_ms}-{pid}.log"))
}

pub(crate) fn panic_report(build_id: &str, location: Option<&str>, mods_profile: Option<&str>, backtrace: &str) -> String {
    let location = location.unwrap_or("location unavailable");
    let profile = mods_profile
        .filter(|name| !name.is_empty() && name.len() <= 64 && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_'))
        .map(|name| format!("Mods profile: {name}\n"))
        .unwrap_or_default();
    format!(
        "OpenGOC panic report\nBuild: {build_id}\nLocation: {location}\n{profile}Panic message omitted to avoid recording player or game data.\n\nBacktrace:\n{backtrace}\n"
    )
}

pub(crate) fn panic_notice(path: &Path, write_error: Option<&str>) -> String {
    match write_error {
        Some(error) => format!(
            "OpenGOC encountered an unexpected error. It could not write the diagnostic log to:\n{}\n\n{error}",
            path.display()
        ),
        None => format!(
            "OpenGOC encountered an unexpected error. A diagnostic log was saved to:\n{}\n\nPlease include this file when reporting the problem.",
            path.display()
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_line_includes_build_id() {
        assert_eq!(version_line("OpenGOC", "0.1.0", "abc123def456"), "OpenGOC 0.1.0 (build abc123def456)");
    }

    #[test]
    fn missing_install_dialog_is_disabled_for_automation_only() {
        assert!(show_missing_install_dialog(&[]));
        assert!(show_missing_install_dialog(&["--game-dir".into(), "missing".into()]));
        assert!(!show_missing_install_dialog(&["--png".into(), "out.png".into()]));
        assert!(!show_missing_install_dialog(&["--no-message-box".into()]));
    }

    #[test]
    fn crash_log_path_is_confined_to_app_data() {
        let path = crash_log_path(Path::new("local-app-data"), 1234, 56);
        assert_eq!(path, Path::new("local-app-data/OpenGOC/crash-logs/crash-1234-56.log"));
    }

    #[test]
    fn panic_report_omits_dynamic_game_data() {
        let report = panic_report("abc123", Some("src/main.rs:42:3"), Some("custom"), "frame 0");
        assert!(report.contains("Build: abc123"));
        assert!(report.contains("Location: src/main.rs:42:3"));
        assert!(report.contains("Mods profile: custom"));
        assert!(report.starts_with("OpenGOC panic report\nBuild: abc123"));
        assert!(report.contains("Backtrace:\nframe 0"));
        assert!(!panic_report("abc123", None, Some("bad\\nprofile"), "").contains("Mods profile:"));
    }

    #[test]
    fn panic_notice_names_the_log_path_on_success_and_failure() {
        let path = Path::new("local-app-data/OpenGOC/crash-logs/crash-1-2.log");
        assert!(panic_notice(path, None).contains(&path.display().to_string()));
        let failed = panic_notice(path, Some("write-failure-marker"));
        assert!(failed.contains(&path.display().to_string()));
        assert!(failed.contains("write-failure-marker"));
    }
}
