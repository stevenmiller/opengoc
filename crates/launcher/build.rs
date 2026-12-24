// SPDX-License-Identifier: GPL-3.0-or-later
#[path = "../../tools/windows_icon.rs"]
mod windows_icon;

use std::{env, fs, path::PathBuf};

/// The current common controls: they let the launcher paint its own buttons and lists while keeping their keyboard
/// and screen reader behaviour.
const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <dependency><dependentAssembly><assemblyIdentity type="win32" name="Microsoft.Windows.Common-Controls" version="6.0.0.0"
    processorArchitecture="*" publicKeyToken="6595b64144ccf1df" language="*"/></dependentAssembly></dependency>
</assembly>
"#;

/// The rendered desk (tools/make_launcher_art.py) goes into the program when it has been made. A build without it
/// draws a plain desk instead.
fn pictures() {
    let folder = env::var_os("OPENGOC_LAUNCHER_ART").map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap()).join("../../target/launcher-art")
    });
    println!("cargo:rerun-if-env-changed=OPENGOC_LAUNCHER_ART");
    // Watch the folder itself, so pictures made later are picked up without rebuilding on every run.
    if fs::create_dir_all(&folder).is_ok() {
        println!("cargo:rerun-if-changed={}", folder.display());
    }
    let mut code = String::new();
    for (name, file) in [("DESK", "desk.jpg"), ("DESK_MODS", "desk-mods.jpg")] {
        let value = match folder.join(file).canonicalize() {
            Ok(path) => format!("Some(include_bytes!({path:?}))"),
            Err(_) => "None".into(),
        };
        code += &format!("pub const {name}: Option<&[u8]> = {value};\n");
    }
    fs::write(PathBuf::from(env::var("OUT_DIR").unwrap()).join("pictures.rs"), code).unwrap();
}

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../tools/windows_icon.rs");
    pictures();
    windows_icon::embed_with_manifest("opengoc.ico", Some(MANIFEST));
}
