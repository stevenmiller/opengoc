// SPDX-License-Identifier: GPL-3.0-or-later
//! Starting the game: which program, which arguments, which environment, and how the launcher tells
//! whether that program was built with the mod layer.
//!
//! The profile is handed over through the mechanism the game already has
//! (`crates/game/src/mods_glue.rs`): `OPEN_GOC_MODS_PROFILE` names the profile and `OPEN_GOC_MODS_DIR`
//! overrides the profiles directory. Nothing new is invented in the game for the launcher, and a vanilla
//! start passes neither: the game's default is `vanilla`.
//!
//! Mod support is read out of the program's own answer, and the program is **not started** to find it:
//! both build variants carry a one-line constant (`crates/game/src/main.rs`: `mods-supported: yes` with
//! the `mods` feature, `mods-supported: no` without), stored in the binary as it is. The launcher scans
//! the file for that line. A build too old to carry one is reported "unknown" and cannot enable the mod
//! start. (An earlier version ran `game.exe --mods-supported` instead; a game build that predates the
//! option ignores it and starts the game — the owner saw exactly that, so the launcher no longer executes
//! a program it has not been told to run. Decision D21.)

use std::path::{Path, PathBuf};

/// The line a build with the mod layer carries (`game.exe --mods-supported` prints the same line).
pub const MARKER_YES: &[u8] = b"mods-supported: yes";
/// The line a plain build carries.
pub const MARKER_NO: &[u8] = b"mods-supported: no";

/// What the program's answer line said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModSupport {
    /// The program has the mod layer (`--features mods`).
    Yes,
    /// The program has no mod layer: a plain build. Only a vanilla start makes sense.
    No,
    /// No answer in the file (no program found, a build too old to carry the line, or an unreadable file).
    Unknown(String),
}

impl ModSupport {
    pub fn is_yes(&self) -> bool {
        matches!(self, ModSupport::Yes)
    }

    /// The line the launcher shows under the fields.
    pub fn message(&self) -> String {
        match self {
            ModSupport::Yes => "This game program has mod support.".into(),
            ModSupport::No => "No mod support — select the mods-enabled build. Vanilla Play still works.".into(),
            ModSupport::Unknown(why) => {
                format!("Could not tell whether this game program has the mod layer ({why}); 'Play vanilla' still works.")
            }
        }
    }
}

/// One launch mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaunchMode {
    /// Start with the selected profile (`OPEN_GOC_MODS_PROFILE`); needs a program with mod support.
    Mods,
    /// Start with the empty `vanilla` profile: no environment override at all, the game's own default.
    Vanilla,
}

/// Everything needed to start the game: the program, its arguments, the environment additions, where it
/// runs, and the profile it was asked to load (`None` for a vanilla start).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchPlan {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub working_dir: PathBuf,
    pub profile: Option<String>,
}

/// A path from a text field: trimmed, surrounding quotes removed, trailing separators dropped.
pub fn clean_path(s: &str) -> String {
    let t = s.trim().trim_matches('"').trim();
    let trimmed = t.trim_end_matches(['\\', '/']);
    if trimmed.is_empty() {
        t.to_string()
    } else {
        trimmed.to_string()
    }
}

/// The last selected executable, when it still exists; no location is auto-detected.
pub fn initial_game_exe(saved: &str) -> String {
    let saved = clean_path(saved);
    if !saved.is_empty() && Path::new(&saved).is_file() { saved } else { String::new() }
}

/// The bundled mod-support build, when the full launcher package includes `mods/game.exe`.
pub fn bundled_mod_program(exe_dir: &Path) -> Option<PathBuf> {
    let path = exe_dir.join("mods").join("game.exe");
    path.is_file().then_some(path)
}

/// The game program: the explicit field when it names a file, else `game.exe` next to the launcher, then a
/// `mods` subfolder of it (a dev layout: `target-mods\release\game.exe` copied beside the launcher).
pub fn resolve_program(explicit: &str, exe_dir: &Path) -> Result<PathBuf, String> {
    let explicit = clean_path(explicit);
    if !explicit.is_empty() {
        let p = PathBuf::from(&explicit);
        return if p.is_file() {
            Ok(p)
        } else {
            Err(format!("Game program not found: {explicit}"))
        };
    }
    let candidates = [exe_dir.join("game.exe"), exe_dir.join("mods").join("game.exe")];
    for c in candidates {
        if c.is_file() {
            return Ok(c);
        }
    }
    Err("No game.exe next to the launcher (or in a 'mods' subfolder): set the Game program field.".into())
}

/// The arguments for the game: `--game-exe <the selected executable>` selects the exact data executable, while
/// `--game-dir <its folder>` selects the install root independently; the launcher's working directory remains the
/// per-user data folder. `--view-size <WxH>` names a larger view (empty: the game's own frame, no argument - docs/design/hires-street.md).
pub fn game_args(game_exe: &Path) -> Vec<String> {
    game_args_with(game_exe, "")
}

/// [`game_args`] with the launcher's view-size choice (`""` = native, no argument).
pub fn game_args_with(game_exe: &Path, view_size: &str) -> Vec<String> {
    game_args_scaled(game_exe, view_size, "")
}

/// [`game_args_with`] plus the hi-res view's UI scale (`""` = Auto, the default, no argument; `"1"` / `"2"` =
/// `--ui-scale 1` / `2`, only passed with a chosen view size because the game's scale is the hi-res view's option).
pub fn game_args_scaled(game_exe: &Path, view_size: &str, ui_scale: &str) -> Vec<String> {
    let install_dir = game_exe.parent().unwrap_or_else(|| Path::new("."));
    let mut v = vec![
        "--game-exe".to_string(),
        clean_path(&game_exe.to_string_lossy()),
        "--game-dir".to_string(),
        clean_path(&install_dir.to_string_lossy()),
    ];
    let size = view_size.trim();
    if !size.is_empty() && crate::settings::valid_view_size(size) {
        v.push("--view-size".to_string());
        v.push(size.to_string());
        let k = ui_scale.trim();
        if k == "1" || k == "2" {
            v.push("--ui-scale".to_string());
            v.push(k.to_string());
        }
    }
    v
}

/// The environment additions for a mode: the profile (and the profiles directory when it is not the
/// game's own default) for [`LaunchMode::Mods`]; nothing for vanilla.
pub fn extra_env(mode: LaunchMode, profile: &str, profiles_dir: Option<&Path>) -> Vec<(String, String)> {
    match mode {
        LaunchMode::Vanilla => Vec::new(),
        LaunchMode::Mods => {
            let mut v = vec![("OPEN_GOC_MODS_PROFILE".to_string(), profile.to_string())];
            if let Some(dir) = profiles_dir {
                v.push(("OPEN_GOC_MODS_DIR".to_string(), dir.to_string_lossy().into_owned()));
            }
            v
        }
    }
}

/// The per-user working folder for OpenGOC. Save files live under its `Saved Games` subfolder; the install is
/// only a secondary read source and is never the working directory.
pub fn user_data_dir_from(local_app_data: Option<&Path>, user_profile: Option<&Path>, temp: &Path) -> PathBuf {
    if let Some(root) = local_app_data.filter(|p| !p.as_os_str().is_empty()) {
        return root.join("OpenGOC");
    }
    if let Some(root) = user_profile.filter(|p| !p.as_os_str().is_empty()) {
        return root.join("Documents").join("OpenGOC");
    }
    temp.join("OpenGOC")
}

/// The current user's writable data folder (`%LOCALAPPDATA%\OpenGOC`, with per-user fallbacks).
pub fn user_data_dir() -> PathBuf {
    #[cfg(target_os = "macos")]
    let root = platform::registry::application_support().join("OpenGOC");
    #[cfg(not(target_os = "macos"))]
    let root = user_data_dir_from(
        std::env::var_os("LOCALAPPDATA").as_deref().map(Path::new),
        std::env::var_os("USERPROFILE").as_deref().map(Path::new),
        &std::env::temp_dir(),
    );
    root
}

/// Builds the plan for one start.
pub fn plan(
    program: &Path,
    game_exe: &Path,
    mode: LaunchMode,
    profile: &str,
    profiles_dir: Option<&Path>,
) -> LaunchPlan {
    plan_with(program, game_exe, mode, profile, profiles_dir, "")
}

/// [`plan`] with the launcher's view-size choice (passed to the game as `--view-size`).
pub fn plan_with(
    program: &Path,
    game_exe: &Path,
    mode: LaunchMode,
    profile: &str,
    profiles_dir: Option<&Path>,
    view_size: &str,
) -> LaunchPlan {
    plan_scaled(program, game_exe, mode, profile, profiles_dir, view_size, "")
}

/// [`plan_with`] plus the hi-res view's UI scale (`""` = Auto; `"1"` / `"2"` = `--ui-scale 1` / `2`, only with a view
/// size).
pub fn plan_scaled(
    program: &Path,
    game_exe: &Path,
    mode: LaunchMode,
    profile: &str,
    profiles_dir: Option<&Path>,
    view_size: &str,
    ui_scale: &str,
) -> LaunchPlan {
    LaunchPlan {
        program: program.to_path_buf(),
        args: game_args_scaled(game_exe, view_size, ui_scale),
        env: extra_env(mode, profile, profiles_dir),
        working_dir: user_data_dir(),
        profile: match mode {
            LaunchMode::Mods => Some(profile.to_string()),
            LaunchMode::Vanilla => None,
        },
    }
}

/// The game's switch that turns the mouse-wheel zoom off (the Extras page's **Mouse wheel zoom** unticked; the game
/// reads it in `wheel_zoom::from_args`).
pub const NO_WHEEL_ZOOM: &str = "--no-wheel-zoom";

/// The arguments for the Mouse wheel zoom setting: nothing when on (the game's default), `--no-wheel-zoom` when off.
pub fn wheel_zoom_args(on: bool) -> Vec<String> {
    if on { Vec::new() } else { vec![NO_WHEEL_ZOOM.to_string()] }
}

/// Quotes one argument the way Windows' `CommandLineToArgvW` splits it back (backslashes before a quote
/// are doubled, a closing quote terminates the run of backslashes doubled).
fn push_arg(out: &mut String, arg: &str) {
    let needs_quotes = arg.is_empty() || arg.chars().any(|c| c == ' ' || c == '\t' || c == '"');
    if !needs_quotes {
        out.push_str(arg);
        return;
    }
    out.push('"');
    let mut backslashes = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => backslashes += 1,
            '"' => {
                out.extend(std::iter::repeat_n('\\', backslashes * 2 + 1));
                out.push('"');
                backslashes = 0;
            }
            _ => {
                out.extend(std::iter::repeat_n('\\', backslashes));
                out.push(c);
                backslashes = 0;
            }
        }
    }
    out.extend(std::iter::repeat_n('\\', backslashes * 2));
    out.push('"');
}

/// The full command line for a plan (the program first, quoted when needed).
pub fn command_line(plan: &LaunchPlan) -> String {
    let mut out = String::new();
    push_arg(&mut out, &plan.program.to_string_lossy());
    for a in &plan.args {
        out.push(' ');
        push_arg(&mut out, a);
    }
    out
}

/// Overrides `extra` on top of `base`: a key that already exists (compared without case) takes the new
/// value, a new key is added. Sorted by key, which is what a Windows environment block wants.
pub fn merge_env(base: &[(String, String)], extra: &[(String, String)]) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = base.to_vec();
    for (k, v) in extra {
        match out.iter_mut().find(|(bk, _)| bk.eq_ignore_ascii_case(k)) {
            Some(slot) => slot.1 = v.clone(),
            None => out.push((k.clone(), v.clone())),
        }
    }
    out.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()).then(a.0.cmp(&b.0)));
    out
}

/// The UTF-16 environment block for `CreateProcessW` (`CREATE_UNICODE_ENVIRONMENT`): every variable of
/// this process, the plan's additions on top, `KEY=VALUE` NUL-terminated entries and a final NUL.
#[cfg(windows)]
pub fn environment_block(extra: &[(String, String)]) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;

    // The environment as wide strings, so a value this process cannot read as UTF-8 is passed on intact.
    let mut vars: Vec<(std::ffi::OsString, std::ffi::OsString)> = std::env::vars_os()
        .filter(|(k, _)| !k.to_string_lossy().starts_with('=')) // hidden per-drive current-directory entries
        .collect();
    for (k, v) in extra {
        let key = std::ffi::OsString::from(k);
        match vars.iter_mut().find(|(bk, _)| bk.eq_ignore_ascii_case(&key)) {
            Some(slot) => slot.1 = std::ffi::OsString::from(v),
            None => vars.push((key, std::ffi::OsString::from(v))),
        }
    }
    vars.sort_by(|a, b| a.0.to_string_lossy().to_lowercase().cmp(&b.0.to_string_lossy().to_lowercase()));
    let mut block: Vec<u16> = Vec::new();
    for (k, v) in &vars {
        block.extend(k.encode_wide());
        block.push(u16::from(b'='));
        block.extend(v.encode_wide());
        block.push(0);
    }
    block.push(0); // the block's extra terminator
    block
}

fn contains(haystack: &[u8], needle: &[u8]) -> bool {
    !needle.is_empty() && haystack.windows(needle.len()).any(|w| w == needle)
}

/// Reads the program's own answer line out of its file (see the module comment). The program is never
/// run: reading a file cannot start it. `Err`-free by design — every failure is an [`ModSupport::Unknown`]
/// with the reason, and the caller keeps the vanilla start available.
pub fn detect_support(program: &Path) -> ModSupport {
    let bytes = match std::fs::read(program) {
        Ok(b) => b,
        Err(e) => return ModSupport::Unknown(format!("could not read {}: {e}", program.display())),
    };
    if contains(&bytes, MARKER_YES) {
        ModSupport::Yes
    } else if contains(&bytes, MARKER_NO) {
        ModSupport::No
    } else {
        ModSupport::Unknown("the file carries no mod-support answer (an older build?)".into())
    }
}

/// Starts the game and returns as soon as it is running (the launcher does not wait for it, and closing
/// the launcher does not close the game).
#[cfg(windows)]
pub fn start(plan: &LaunchPlan) -> Result<(), String> {
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null_mut;

    type Handle = *mut std::ffi::c_void;

    #[repr(C)]
    struct StartupInfoW {
        cb: u32,
        lp_reserved: *mut u16,
        lp_desktop: *mut u16,
        lp_title: *mut u16,
        dw_x: u32,
        dw_y: u32,
        dw_x_size: u32,
        dw_y_size: u32,
        dw_x_count_chars: u32,
        dw_y_count_chars: u32,
        dw_fill_attribute: u32,
        dw_flags: u32,
        w_show_window: u16,
        cb_reserved2: u16,
        lp_reserved2: *mut u8,
        h_std_input: Handle,
        h_std_output: Handle,
        h_std_error: Handle,
    }

    #[repr(C)]
    struct ProcessInformation {
        h_process: Handle,
        h_thread: Handle,
        dw_process_id: u32,
        dw_thread_id: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateProcessW(
            app: *const u16,
            cmd: *mut u16,
            process_attrs: *mut std::ffi::c_void,
            thread_attrs: *mut std::ffi::c_void,
            inherit: i32,
            flags: u32,
            env: *const std::ffi::c_void,
            cwd: *const u16,
            startup: *const StartupInfoW,
            info: *mut ProcessInformation,
        ) -> i32;
        fn CloseHandle(h: Handle) -> i32;
    }

    const CREATE_UNICODE_ENVIRONMENT: u32 = 0x0000_0400;
    const CREATE_NEW_PROCESS_GROUP: u32 = 0x0000_0200;
    // Suppress a console if a user supplies an older or custom console-subsystem game build. Official
    // packages also enforce the GUI subsystem so normal starts never create a console child window.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    std::fs::create_dir_all(&plan.working_dir).map_err(|e| format!("cannot create OpenGOC data folder {}: {e}", plan.working_dir.display()))?;
    let wide = |s: &std::ffi::OsStr| -> Vec<u16> { s.encode_wide().chain(std::iter::once(0)).collect() };
    let app = wide(plan.program.as_os_str());
    let mut cmd: Vec<u16> = command_line(plan).encode_utf16().chain(std::iter::once(0)).collect();
    let cwd = wide(plan.working_dir.as_os_str());
    let env = environment_block(&plan.env);
    let si = StartupInfoW {
        cb: std::mem::size_of::<StartupInfoW>() as u32,
        lp_reserved: null_mut(),
        lp_desktop: null_mut(),
        lp_title: null_mut(),
        dw_x: 0,
        dw_y: 0,
        dw_x_size: 0,
        dw_y_size: 0,
        dw_x_count_chars: 0,
        dw_y_count_chars: 0,
        dw_fill_attribute: 0,
        dw_flags: 0,
        w_show_window: 0,
        cb_reserved2: 0,
        lp_reserved2: null_mut(),
        h_std_input: null_mut(),
        h_std_output: null_mut(),
        h_std_error: null_mut(),
    };
    let mut pi = ProcessInformation { h_process: null_mut(), h_thread: null_mut(), dw_process_id: 0, dw_thread_id: 0 };
    // SAFETY: every pointer is a NUL-terminated, live buffer; `si.cb` and the struct layouts match the
    // documented Win32 ones; the environment block ends with the extra NUL `CreateProcessW` wants.
    let ok = unsafe {
        CreateProcessW(
            app.as_ptr(),
            cmd.as_mut_ptr(),
            null_mut(),
            null_mut(),
            0,
            CREATE_UNICODE_ENVIRONMENT | CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW,
            env.as_ptr() as *const std::ffi::c_void,
            cwd.as_ptr(),
            &si,
            &mut pi,
        )
    };
    if ok == 0 {
        return Err(format!(
            "could not start {}: {}",
            plan.program.display(),
            std::io::Error::last_os_error()
        ));
    }
    // SAFETY: the two handles belong to this call and are closed once.
    unsafe {
        CloseHandle(pi.h_thread);
        CloseHandle(pi.h_process);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn command_line_quotes_paths_with_spaces_and_quotes() {
        let plan = LaunchPlan {
            program: PathBuf::from(r"C:\OpenGOC\game.exe"),
            args: vec!["--game-exe".into(), r"C:\My Games\selected.exe".into(), "--game-dir".into(), r"C:\My Games".into()],
            env: Vec::new(),
            working_dir: PathBuf::from(r"C:\OpenGOC"),
            profile: None,
        };
        assert_eq!(command_line(&plan), r#"C:\OpenGOC\game.exe --game-exe "C:\My Games\selected.exe" --game-dir "C:\My Games""#);

        let quotes = |program: &str, arg: &str| {
            let p = LaunchPlan {
                program: PathBuf::from(program),
                args: vec![arg.to_string()],
                env: Vec::new(),
                working_dir: PathBuf::new(),
                profile: None,
            };
            command_line(&p)
        };
        // A trailing backslash before the closing quote is doubled; an embedded quote is escaped.
        assert_eq!(quotes("a.exe", "C:\\dir with space\\"), r#"a.exe "C:\dir with space\\""#);
        assert_eq!(quotes("a.exe", "say \"hi\""), r#"a.exe "say \"hi\"""#);
        // A plain argument and a plain program stay unquoted.
        assert_eq!(quotes("a.exe", "--game-exe"), r#"a.exe --game-exe"#);
    }

    /// The launcher's view-size choice reaches the game as `--view-size`, and nothing is passed for native.
    #[test]
    fn the_view_size_choice_reaches_the_game() {
        let dir = Path::new("Games/selected.exe");
        let base = vec!["--game-exe".to_string(), "Games/selected.exe".to_string(), "--game-dir".to_string(), "Games".to_string()];
        assert_eq!(game_args(dir), base);
        for (choice, expected) in [
            ("", None),
            ("  ", None),
            ("1920x1080", Some("1920x1080")),
            (" 2560x1440 ", Some("2560x1440")),
            // the game's rule applies: a native size or nonsense passes nothing
            ("800x600", None),
            ("1024x768", None),
            ("nonsense", None),
        ] {
            let args = game_args_with(dir, choice);
            match expected {
                Some(size) => {
                    let mut expected = base.clone();
                    expected.extend(["--view-size".to_string(), size.to_string()]);
                    assert_eq!(args, expected, "{choice:?}");
                }
                None => assert_eq!(args, game_args(dir), "{choice:?}"),
            }
        }
    }

    /// The UI-scale choice is the hi-res view's option: `2x` passes `--ui-scale 2` with a chosen view size, and
    /// nothing at all without one (the game's own frame has no UI scale).
    #[test]
    fn the_ui_scale_choice_reaches_the_game_only_with_a_view_size() {
        let dir = Path::new("Games/selected.exe");
        let base = || vec!["--game-exe".to_string(), "Games/selected.exe".to_string(), "--game-dir".to_string(), "Games".to_string()];
        // Auto (the default) adds nothing
        assert_eq!(game_args_scaled(dir, "2560x1440", ""), {
            let mut v = base();
            v.extend(["--view-size".to_string(), "2560x1440".to_string()]);
            v
        });
        // 2x adds --ui-scale 2 after the size
        assert_eq!(game_args_scaled(dir, "2560x1440", "2"), {
            let mut v = base();
            v.extend(["--view-size".to_string(), "2560x1440".to_string(), "--ui-scale".to_string(), "2".to_string()]);
            v
        });
        // 1x is passed as such (the game's default is Auto, GU32)
        assert_eq!(game_args_scaled(dir, "2560x1440", "1"), {
            let mut v = base();
            v.extend(["--view-size".to_string(), "2560x1440".to_string(), "--ui-scale".to_string(), "1".to_string()]);
            v
        });
        // no view size: no UI scale either (the option is the hi-res view's)
        assert_eq!(game_args_scaled(dir, "", "2"), base());
        assert_eq!(game_args_scaled(dir, "800x600", "2"), base());
        // the plan carries it through
        let p = plan_scaled(Path::new(r"C:\OpenGOC\game.exe"), dir, LaunchMode::Vanilla, "vanilla", None, "1920x1080", "2");
        assert!(p.args.iter().any(|a| a == "--ui-scale"));
    }

    #[test]
    fn mods_plan_carries_the_profile_and_vanilla_plan_carries_nothing() {
        let dir = Path::new(r"C:\Profiles");
        let mods = plan(Path::new(r"C:\OpenGOC\game.exe"), Path::new("Games/selected.exe"), LaunchMode::Mods, "custom", Some(dir));
        assert_eq!(mods.profile.as_deref(), Some("custom"));
        assert_eq!(mods.args, vec!["--game-exe".to_string(), "Games/selected.exe".to_string(), "--game-dir".to_string(), "Games".to_string()]);
        assert!(mods.env.iter().any(|(k, v)| k == "OPEN_GOC_MODS_PROFILE" && v == "custom"));
        assert!(mods.env.iter().any(|(k, v)| k == "OPEN_GOC_MODS_DIR" && v == r"C:\Profiles"));
        assert_eq!(mods.working_dir, user_data_dir());
        assert_ne!(mods.working_dir, mods.program.parent().unwrap());

        let vanilla = plan(
            Path::new(r"C:\OpenGOC\game.exe"),
            Path::new("Games/selected.exe"),
            LaunchMode::Vanilla,
            "custom",
            Some(dir),
        );
        assert_eq!(vanilla.profile, None);
        assert!(vanilla.env.is_empty(), "a vanilla start passes no mod override at all");
        assert_eq!(vanilla.args, mods.args, "launcher modes must pass the same install arguments");
        assert_eq!(vanilla.working_dir, mods.working_dir, "launcher modes must share the save-game working directory");
        assert_eq!(vanilla.working_dir, user_data_dir());
    }

    #[cfg(unix)]
    #[test]
    fn vanilla_plan_keeps_the_copied_install_separate_from_user_data() {
        let plan = plan(Path::new("/Applications/OpenGOC.app/Contents/MacOS/OpenGOC"),
            Path::new("/Owned Game/selected.exe"), LaunchMode::Vanilla, "vanilla", None);
        assert_eq!(plan.args, ["--game-exe", "/Owned Game/selected.exe", "--game-dir", "/Owned Game"]);
        assert_eq!(plan.working_dir, user_data_dir());
        assert!(plan.env.is_empty() && plan.profile.is_none());
    }

    #[cfg(windows)]
    #[test]
    fn vanilla_launch_command_matches_the_legacy_launcher_contract() {
        let plan = plan_scaled(
            Path::new(r"C:\Bundle\game.exe"),
            Path::new(r"C:\Owned Game\selected.exe"),
            LaunchMode::Vanilla,
            "vanilla",
            None,
            "",
            "",
        );
        assert_eq!(
            plan.args,
            vec![
                "--game-exe",
                r"C:\Owned Game\selected.exe",
                "--game-dir",
                r"C:\Owned Game",
            ]
        );
        assert_eq!(
            command_line(&plan),
            r#"C:\Bundle\game.exe --game-exe "C:\Owned Game\selected.exe" --game-dir "C:\Owned Game""#
        );
        assert_eq!(plan.working_dir, user_data_dir());
        assert!(plan.env.is_empty());
        assert_eq!(plan.profile, None);
    }

    #[test]
    fn game_data_folder_is_per_user_and_not_next_to_the_executable() {
        assert_eq!(
            user_data_dir_from(Some(Path::new("appdata")), Some(Path::new("profile")), Path::new("temp")),
            PathBuf::from("appdata").join("OpenGOC")
        );
        assert_eq!(
            user_data_dir_from(None, Some(Path::new("profile")), Path::new("temp")),
            PathBuf::from("profile").join("Documents").join("OpenGOC")
        );
        assert_eq!(user_data_dir_from(None, None, Path::new("temp")), PathBuf::from("temp").join("OpenGOC"));
    }

    #[test]
    fn merged_environment_replaces_without_duplicates() {
        let base = vec![("Path".to_string(), "one".to_string()), ("A".to_string(), "a".to_string())];
        let extra = vec![("PATH".to_string(), "two".to_string()), ("B".to_string(), "b".to_string())];
        let merged = merge_env(&base, &extra);
        assert_eq!(merged.iter().filter(|(k, _)| k.eq_ignore_ascii_case("path")).count(), 1);
        assert!(
            merged.iter().any(|(k, v)| k.eq_ignore_ascii_case("path") && v == "two"),
            "the override wins, case-insensitively"
        );
        assert!(merged.iter().any(|(k, v)| k == "B" && v == "b"));
        assert!(merged.windows(2).all(|w| w[0].0.to_lowercase() <= w[1].0.to_lowercase()), "sorted for Windows");
    }

    #[cfg(windows)]
    #[test]
    fn environment_block_is_nul_terminated_and_holds_the_override() {
        let extra = vec![("OPEN_GOC_MODS_PROFILE".to_string(), "custom".to_string())];
        let block = environment_block(&extra);
        assert_eq!(block.last(), Some(&0), "the block's extra terminator");
        assert_eq!(block[block.len() - 2], 0, "the last entry's terminator");
        let mut hits = 0;
        for entry in block.split(|&c| c == 0) {
            if entry.is_empty() {
                continue;
            }
            let s = String::from_utf16_lossy(entry);
            if s.eq_ignore_ascii_case("OPEN_GOC_MODS_PROFILE=custom") {
                hits += 1;
            }
            assert!(s.contains('='), "a block entry is KEY=VALUE: {s}");
        }
        assert_eq!(hits, 1, "the override appears once");
    }

    #[test]
    fn plain_build_status_says_what_to_change_and_which_play_path_still_works() {
        let status = ModSupport::No.message();
        assert!(status.starts_with("No mod support"));
        assert!(status.contains("select the mods-enabled build"));
        assert!(status.contains("Vanilla Play still works"));
    }

    #[test]
    fn the_answer_line_is_read_from_the_file_without_running_it() {
        let dir = std::env::temp_dir().join(format!("opengoc-launcher-marker-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // A program with the layer's own answer line: the scan finds it wherever it sits in the file.
        let yes = dir.join("game-mods.exe");
        std::fs::write(&yes, [&b"MZ...."[..], MARKER_YES, b"...padding..."].concat()).unwrap();
        assert_eq!(detect_support(&yes), ModSupport::Yes);
        // The plain build's line: no mod layer, not an error.
        let no = dir.join("game-plain.exe");
        std::fs::write(&no, [&b"MZ...."[..], MARKER_NO, b"...padding..."].concat()).unwrap();
        assert_eq!(detect_support(&no), ModSupport::No);
        // Either line is enough; the yes line wins if a file somehow carries both.
        let both = dir.join("game-both.exe");
        std::fs::write(&both, [&MARKER_NO[..], MARKER_YES].concat()).unwrap();
        assert_eq!(detect_support(&both), ModSupport::Yes);
        // A build too old to carry a line, and a missing file: unknown, never "no".
        let old = dir.join("game-old.exe");
        std::fs::write(&old, b"MZ... a program without the answer ...").unwrap();
        assert!(matches!(detect_support(&old), ModSupport::Unknown(_)));
        assert!(matches!(detect_support(&dir.join("missing.exe")), ModSupport::Unknown(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn mods_launcher_prefers_the_bundled_mod_support_program() {
        let root = std::env::temp_dir().join(format!("opengoc-mod-default-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("mods")).unwrap();
        std::fs::write(root.join("game.exe"), b"plain").unwrap();
        std::fs::write(root.join("mods/game.exe"), b"mods").unwrap();
        assert_eq!(bundled_mod_program(&root), Some(root.join("mods/game.exe")));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn paths_are_cleaned_and_the_program_is_found_next_to_the_launcher() {
        assert_eq!(clean_path(r#" "C:\Games\selected.exe\\" "#), r"C:\Games\selected.exe");
        assert_eq!(clean_path(""), "");
        assert_eq!(initial_game_exe(""), "");
        assert_eq!(initial_game_exe(r"C:\nope-not-here"), "");
        // The last selected executable is remembered only while the file exists.
        let dir = std::env::temp_dir().join(format!("opengoc-launcher-paths-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let selected = dir.join("selected.exe");
        std::fs::write(&selected, b"test").unwrap();
        assert_eq!(initial_game_exe(&selected.to_string_lossy()), clean_path(&selected.to_string_lossy()));
        // Next to the launcher first, then the mods subfolder, then the explicit field.
        let exe_dir = dir.join("bundle");
        std::fs::create_dir_all(exe_dir.join("mods")).unwrap();
        std::fs::write(exe_dir.join("mods").join("game.exe"), b"x").unwrap();
        assert_eq!(resolve_program("", &exe_dir).unwrap(), exe_dir.join("mods").join("game.exe"));
        std::fs::write(exe_dir.join("game.exe"), b"x").unwrap();
        assert_eq!(resolve_program("", &exe_dir).unwrap(), exe_dir.join("game.exe"));
        assert!(resolve_program(&exe_dir.join("missing.exe").to_string_lossy(), &exe_dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
