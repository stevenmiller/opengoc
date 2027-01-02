// SPDX-License-Identifier: GPL-3.0-or-later
//! Two independent profiles, no display, public network or install required. The players connect over the
//! encrypted channel with the host's invitation; some groups run through a test proxy that delays every piece of
//! data by 150 ms plus or minus 50 ms each way, as a slow internet path would.
#![cfg(not(feature = "mods"))]
#[path = "../src/multiplayer/netem.rs"]
mod netem;
use std::{
    io::{BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
    time::Duration,
};

const BIN: &str = env!("CARGO_BIN_EXE_game");
struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
/// The resumed game runs in the first stage's profiles: the host's checkpoint and the client's seat ticket.
fn profile(case: &str) -> &str {
    if case == "resume2" {
        "resume1"
    } else {
        case
    }
}
fn spawn(root: &Path, case: &str, role: &str, address: &str, fixture: &str, public: Option<String>) -> Process {
    let work = root.join(profile(case)).join(role);
    std::fs::create_dir_all(&work).unwrap();
    if case == "incident-book" && role == "client" {
        // Only the joining player selected the single-player journal, private view, shop hints and diplomacy extras.
        std::fs::write(work.join("opengoc.toml"), "fix_bugs = \"GU50,GU51,GU55,GU56,GU57\"\n").unwrap();
    }
    let mut cmd = Command::new(BIN);
    cmd.current_dir(&work)
        .args(["--lan-check", case, role, address, fixture])
        .env("HOME", &work)
        .env("USERPROFILE", &work)
        .env("XDG_DATA_HOME", &work)
        .env_remove("OPENGOC_ASSET_PACK")
        .env_remove("OPENGOC_LAN_CHECK_PUBLIC")
        .env("OPENGOC_LAN_CHECK_BARRIER", root)
        .env_remove("OPENGOC_ASSET_MODE")
        .stdout(Stdio::piped())
        .stderr(Stdio::from(
            std::fs::File::create(work.join(format!("errors-{case}.log"))).unwrap(),
        ));
    if fixture != "install" {
        for key in ["OPENGOC_GAME_EXE", "GANGSTERS_DIR", "OPENGOC_GAME_DIR"] {
            cmd.env_remove(key);
        }
    }
    if let Some(p) = public {
        cmd.env("OPENGOC_LAN_CHECK_PUBLIC", p);
    }
    Process(cmd.spawn().unwrap())
}

/// Plays one case; a finished game returns the refused organiser edits of both seats together. With `shape`, the
/// two connect through a delaying proxy (the invitation gives out the proxy's address).
fn play(root: &Path, case: &str, fixture: &str) -> Option<u64> {
    play_via(root, case, fixture, None)
}
fn play_via(root: &Path, case: &str, fixture: &str, shape: Option<netem::Shape>) -> Option<u64> {
    let proxy = shape.map(|s| netem::Proxy::start(s).unwrap());
    let mut host = spawn(root, case, "host", "127.0.0.1:0", fixture, proxy.as_ref().map(|p| p.addr.to_string()));
    let mut output = BufReader::new(host.0.stdout.take().unwrap());
    let (listen, addr) = mpsc::channel();
    let (finished, results) = mpsc::channel();
    let both = finished.clone();
    thread::spawn(move || {
        let mut first = String::new();
        output.read_line(&mut first).unwrap();
        let _ = listen.send(first);
        let mut rest = String::new();
        output.read_to_string(&mut rest).unwrap();
        let _ = both.send((0, rest));
    });
    let first = addr
        .recv_timeout(Duration::from_secs(60))
        .expect("host deadline");
    let Some((listen, invitation)) = first.trim().strip_prefix("LISTEN ").and_then(|r| r.split_once(' ')) else {
        panic!("Host did not start: {first} {}", errors(root, case, "host"));
    };
    assert!(invitation.starts_with("ogoc1:127.0.0.1:"), "{invitation}");
    if let Some(p) = &proxy {
        p.target(listen.parse().unwrap());
    }
    let mut join = spawn(root, case, "client", invitation, fixture, None);
    let mut output = join.0.stdout.take().unwrap();
    thread::spawn(move || {
        let mut rest = String::new();
        output.read_to_string(&mut rest).unwrap();
        let _ = finished.send((1, rest));
    });
    let mut out = [String::new(), String::new()];
    for _ in 0..2 {
        let (i, s) = results
            .recv_timeout(Duration::from_secs(if cfg!(debug_assertions) {
                1800
            } else {
                600
            }))
            .expect("LAN pair deadline");
        out[i] = s;
    }
    let errors = format!(
        "{} {}",
        errors(root, case, "host"),
        errors(root, case, "client")
    );
    let ok = [
        host.0.wait().unwrap().success(),
        join.0.wait().unwrap().success(),
    ];
    let expect = match case {
        "rules" => "Incompatible rules",
        "data" => "Incompatible scenario",
        "duplicate" => "Invalid seat, sequence",
        "oversize" => "Invalid frame length",
        "damaged" => "Damaged checkpoint transfer",
        "resume1" => {
            assert_eq!(ok, [true, true], "{case}: {errors}");
            assert!(out.iter().all(|s| s.trim() == "SAVED"), "{case}: {out:?} {errors}");
            let saved = root.join(case).join("host").join("Multiplayer Checkpoints");
            assert!(std::fs::read_dir(&saved).unwrap().count() >= 2, "{case}: a checkpoint for each week started");
            return None;
        }
        "exit" => {
            // The client left in week 1; the host gave its gang to the computer and finished alone.
            assert!(ok[0], "{case}: {errors}");
            let result: serde_json::Value =
                serde_json::from_str(out[0].trim().strip_prefix("RESULT ").expect("test result")).unwrap();
            assert_eq!(result["seats"], "[Playing, Away]", "{case}");
            assert_eq!(result["ai"], 3, "{case}: the computer's turn for the handed-over gang");
            assert_eq!(result["weeks"], 3, "{case}");
            return None;
        }
        _ => {
            assert_eq!(ok, [true, true], "{case}: {errors}");
            assert_eq!(out[0], out[1], "{case}");
            let result: serde_json::Value =
                serde_json::from_str(out[0].trim().strip_prefix("RESULT ").expect("test result"))
                    .unwrap();
            assert_eq!(result["ai"], 2, "{case}");
            assert_eq!(result["weeks"], 3, "{case}: three weeks in a row");
            assert_eq!(result["recoveries"], u64::from(case == "drift"), "{case}: recoveries");
            assert_eq!(result["seats"], "[Playing, Playing]", "{case}");
            assert!(result["prefix"].as_u64().unwrap() >= 10, "{case}: organiser commands from both seats");
            assert!(result["windows"].as_u64().unwrap() > 3 * 2400 / 20, "{case}: tick windows each week");
            assert_eq!(result["speed"], 10, "{case}: the last speed order");
            assert_eq!(result["rule"], if case == "hostspeed" { "Host" } else { "Anyone" });
            assert_eq!(
                result["gangs"],
                if case == "reverse" {
                    serde_json::json!([1, 0])
                } else {
                    serde_json::json!([0, 1])
                }
            );
            let seat = |role: &str| -> serde_json::Value {
                let log = self::errors(root, case, role);
                let line = log.lines().find_map(|l| l.strip_prefix("SEAT ")).expect("seat report");
                serde_json::from_str(line).unwrap()
            };
            let (host, client) = (seat("host"), seat("client"));
            if case == "reconnect" {
                assert_eq!(client["rebuilt"], 5, "all five interruptions must reconnect");
            }
            if matches!(case, "reconnect" | "resume2") {
                // Orders and checks from before a reconnect or a resume are counted on one side only.
                return None;
            }
            assert!(client["checks"].as_u64().unwrap() > 0, "{case}: the client compared host checks");
            assert!(client["pauses"].as_u64().unwrap() > 0, "{case}: a pause from the client held both games");
            // Both seats ask the same informer each week: the later request is refused on every machine.
            assert!(host["refused"].as_u64().unwrap() + client["refused"].as_u64().unwrap() >= 3, "{case}: {host} {client}");
            if case == "hostspeed" {
                assert!(client["notices"].to_string().contains("Only the host sets the speed"), "{case}: {client}");
            }
            return Some(host["refused"].as_u64().unwrap() + client["refused"].as_u64().unwrap());
        }
    };
    assert!(
        !ok[0] && errors.contains(expect) && out.iter().all(|s| !s.contains("RESULT")),
        "{case}: {ok:?}: {errors}"
    );
    None
}
fn errors(root: &Path, case: &str, role: &str) -> String {
    std::fs::read_to_string(root.join(profile(case)).join(role).join(format!("errors-{case}.log"))).unwrap()
}

/// A fresh root and generated fixture for one group of cases. The groups run as separate tests, in parallel.
fn fresh_root(label: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "lan-{label}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}
fn make_pack(root: &Path) -> PathBuf {
    let pack = root.join("pack");
    let tool = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../tools/make_data_pack.py");
    assert!(
        ["python", "python3", "py"].iter().any(|py| Command::new(py)
            .arg(&tool)
            .arg(&pack)
            .status()
            .is_ok_and(|s| s.success())),
        "Python required to generate the test fixture"
    );
    std::fs::write(pack.join("actors.json"), r#"{"generated":"procedural-v2"}"#).unwrap();
    pack
}
fn suite(label: &str, cases: &[&str]) -> Vec<(String, Option<u64>)> {
    let root = fresh_root(label);
    let pack = make_pack(&root);
    let mut refused = Vec::new();
    for case in cases {
        eprintln!("LAN: {case}");
        refused.push((case.to_string(), play(&root, case, pack.to_str().unwrap())));
    }
    if label == "basic" {
        if formats::GameDir::locate(&[]).is_ok() {
            play(&root, "installed", "install");
        } else {
            eprintln!("skip: no local scenario install");
        }
    }
    std::fs::remove_dir_all(root).unwrap();
    refused
}

#[test]
fn two_game_processes() {
    let refused = suite(
        "basic",
        &["normal", "incident-book", "reverse", "delayed", "fragment", "rules", "data", "unauthorised", "duplicate", "oversize", "hostspeed"],
    );
    // The other gang's lieutenant, once a week: refused on top of the normal game's refusals.
    let of = |c: &str| refused.iter().find(|r| r.0 == c).and_then(|r| r.1).unwrap();
    assert_eq!(of("unauthorised"), of("normal") + 3);
}

/// Injected drift recovers to the host's game; a damaged recovery transfer ends play.
#[test]
fn game_processes_recover_from_a_difference() {
    suite("recover", &["drift", "damaged"]);
}

/// Reconnects at five points, save and resume in new processes, and the computer taking over a seat.
#[test]
fn game_processes_survive_interruptions() {
    suite("interrupt", &["reconnect", "resume1", "resume2", "exit"]);
}

/// The ordinary game, a recovery and the reconnects again, each way through a proxy that holds every piece of data
/// for 150 ms plus or minus 50 ms (a round trip of 200 to 400 ms). A fourth run limits the link to 256 KB a second
/// each way (a slow reader: the reconnect's checkpoint transfer takes many seconds).
#[test]
fn game_processes_over_a_slow_jittery_link() {
    let shape = netem::Shape::parse("150,50").unwrap();
    let slow = netem::Shape::parse("150,50,262144").unwrap();
    let root = fresh_root("slow");
    let pack = make_pack(&root);
    let started = std::time::Instant::now();
    for (case, shape) in [("normal", shape), ("drift", shape), ("reconnect", shape), ("reconnect", slow)] {
        eprintln!("LAN over {shape:?}: {case}");
        let t = std::time::Instant::now();
        play_via(&root, case, pack.to_str().unwrap(), Some(shape));
        eprintln!("LAN over {shape:?}: {case} took {:.1} s", t.elapsed().as_secs_f64());
    }
    eprintln!("slow link total {:.1} s", started.elapsed().as_secs_f64());
    std::fs::remove_dir_all(root).unwrap();
}
