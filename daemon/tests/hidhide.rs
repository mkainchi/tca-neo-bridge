use neo_daemon::hidhide::{self, Failure, Hiding, Journal, Runner};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

const STICK: &str = r"HID\VID_044F&PID_0405&MI_00\7&ABC";
const QUADRANT: &str = r"HID\VID_044F&PID_0407\7&DEF";
/// The bridge's own virtual NEO: never hidden.
const NEO: &str = r"HID\VID_044F&PID_2800\1&NEO";
const OTHER_VENDOR: &str = r"HID\VID_1234&PID_0001\1&X";

/// Default selection: every Thrustmaster joystick except the virtual NEO.
fn thrustmaster(vid: u16, pid: u16) -> bool {
    neo_daemon::models::wanted(&[], vid, pid)
}

/// How the CLI double fails the command named in `Cli::fail`, with or without its argument.
#[derive(Clone, Copy)]
enum How {
    Exit(i32),
    Killed,
    Os(i32),
    Slow,
}

#[derive(Clone)]
struct Cli {
    hidden: BTreeSet<String>,
    apps: Vec<String>,
    cloak: String,
    inverse: String,
    gaming: String,
    fail: Option<String>,
    how: How,
    garbage: Option<String>,
    log: Vec<String>,
}

impl Default for Cli {
    fn default() -> Self {
        Self {
            hidden: BTreeSet::new(),
            apps: Vec::new(),
            cloak: "--cloak-off".into(),
            inverse: "--inv-off".into(),
            gaming: gaming(&[(STICK, true, true), (QUADRANT, true, true)]),
            fail: None,
            how: How::Exit(1),
            garbage: None,
            log: Vec::new(),
        }
    }
}

fn gaming(devices: &[(&str, bool, bool)]) -> String {
    let items: Vec<serde_json::Value> = devices.iter().map(|(p, present, gaming)| serde_json::json!({"deviceInstancePath": p, "present": present, "gamingDevice": gaming})).collect();
    serde_json::json!([{"devices": items}]).to_string()
}

fn runner(cli: &Arc<Mutex<Cli>>) -> Runner {
    let cli = cli.clone();
    Box::new(move |_path: &Path, args: &[String]| {
        let mut c = cli.lock().unwrap();
        let command = args.join(" ");
        c.log.push(command.clone());
        if c.fail.as_ref().is_some_and(|fail| *fail == args[0] || *fail == command) {
            return match c.how {
                How::Exit(code) => Ok((Some(code), String::new())),
                How::Killed => Ok((None, String::new())),
                How::Os(code) => Err(std::io::Error::from_raw_os_error(code)),
                How::Slow => Err(std::io::ErrorKind::TimedOut.into()),
            };
        }
        if c.garbage.as_deref() == Some(args[0].as_str()) {
            return Ok((Some(0), "garbage".into()));
        }
        let out = match args[0].as_str() {
            "--dev-list" => c.hidden.iter().map(|d| format!("--dev-hide \"{d}\"")).collect::<Vec<_>>().join("\n"),
            "--app-list" => c.apps.iter().map(|a| format!("--app-reg \"{a}\"")).collect::<Vec<_>>().join("\n"),
            "--cloak-state" => c.cloak.clone(),
            "--inv-state" => c.inverse.clone(),
            "--dev-gaming" => c.gaming.clone(),
            "--app-reg" => {
                c.apps.push(args[1].clone());
                String::new()
            }
            "--app-unreg" => {
                c.apps.retain(|a| a != &args[1]);
                String::new()
            }
            "--dev-hide" => {
                c.hidden.insert(args[1].clone());
                String::new()
            }
            "--dev-unhide" => {
                c.hidden.remove(&args[1]);
                String::new()
            }
            "--cloak-on" | "--cloak-off" => {
                c.cloak = args[0].clone();
                String::new()
            }
            "--io-error" => return Err(std::io::ErrorKind::Other.into()),
            _ => return Ok((None, String::new())),
        };
        Ok((Some(0), out))
    })
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("neo-hidhide-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn apps() -> Vec<String> {
    vec![r"C:\neo\neo-daemon.exe".into(), r"C:\neo\neo-daemon.exe".into()]
}

fn hiding(cli: &Arc<Mutex<Cli>>, dir: &Path) -> Result<Hiding, Failure> {
    Hiding::new(Some(PathBuf::from("HidHideCLI.exe")), runner(cli), dir, &apps())
}

/// The message and log detail of a failure; the detail must stay free of device and program paths.
fn told(failure: Failure) -> (String, String) {
    for private in ["VID_", "neo-daemon", "neo-hidhide", ":\\"] {
        assert!(!failure.detail.contains(private), "{}", failure.detail);
    }
    (failure.message, failure.detail)
}

fn expect(message: &str, detail: &str) -> (String, String) {
    (message.into(), detail.into())
}

#[test]
fn installation_finds_either_vendor_folder() {
    let dir = temp("install");
    assert_eq!(hidhide::installation(&dir), None);
    let path = dir.join("Nefarius Software Solutions e.U.").join("HidHide").join("x64");
    std::fs::create_dir_all(&path).unwrap();
    std::fs::write(path.join("HidHideCLI.exe"), b"").unwrap();
    assert_eq!(hidhide::installation(&dir), Some(path.join("HidHideCLI.exe")));
}

#[test]
fn real_cli_runner_reports_output_exit_and_timeout() {
    let cmd = PathBuf::from(std::env::var("ComSpec").unwrap());
    let args = |s: &str| s.split(' ').map(String::from).collect::<Vec<_>>();
    assert_eq!(hidhide::run_cli(&cmd, &args("/c echo --inv-off"), Duration::from_secs(10)).unwrap(), (Some(0), "--inv-off".into()));
    assert_eq!(hidhide::run_cli(&cmd, &args("/c exit 3"), Duration::from_secs(10)).unwrap().0, Some(3));
    let slow = hidhide::run_cli(&cmd, &args("/c ping -n 5 127.0.0.1"), Duration::from_millis(50)).unwrap_err();
    assert_eq!(slow.kind(), std::io::ErrorKind::TimedOut);
    assert!(hidhide::run_cli(Path::new("missing-hidhide-cli.exe"), &[], Duration::from_secs(1)).is_err());
    let real = hidhide::real_runner();
    assert_eq!(real(&cmd, &args("/c echo ok")).unwrap().1, "ok");
}

#[test]
fn missing_cli_is_reported() {
    let error = Hiding::new(None, runner(&Arc::new(Mutex::new(Cli::default()))), &temp("missing"), &[]).err().unwrap();
    assert!(error.message.contains("Install HidHide"));
    assert_eq!(error.message, error.detail); // the message says it all
}

#[test]
fn session_hides_registers_verifies_and_restores_exactly() {
    let dir = temp("session");
    let cli = Arc::new(Mutex::new(Cli { apps: vec![r"C:\other.exe".into()], ..Default::default() }));
    let mut hiding = hiding(&cli, &dir).unwrap();
    hiding.start(&thrustmaster).unwrap();
    {
        let c = cli.lock().unwrap();
        assert_eq!(c.cloak, "--cloak-on");
        assert!(c.hidden.contains(STICK) && c.hidden.contains(QUADRANT));
        assert_eq!(c.apps.iter().filter(|a| a.ends_with("neo-daemon.exe")).count(), 1);
    }
    let journal: Journal = serde_json::from_str(&std::fs::read_to_string(dir.join("hidhide-session.json")).unwrap()).unwrap();
    assert_eq!(journal.active, "--cloak-off");
    hiding.verify().unwrap();
    hiding.close().unwrap();
    hiding.close().unwrap(); // idempotent
    let c = cli.lock().unwrap();
    assert_eq!((c.cloak.as_str(), c.hidden.len(), c.apps.clone()), ("--cloak-off", 0, vec![r"C:\other.exe".to_string()]));
    assert!(!dir.join("hidhide-session.json").exists());
}

#[test]
fn already_hidden_devices_and_registered_apps_are_left_alone() {
    let dir = temp("existing");
    let cli = Arc::new(Mutex::new(Cli { hidden: [STICK.to_string()].into(), apps: vec![r"c:\NEO\neo-daemon.exe".into()], cloak: "--cloak-on".into(), ..Default::default() }));
    let mut hiding = hiding(&cli, &dir).unwrap();
    hiding.start(&thrustmaster).unwrap();
    hiding.close().unwrap();
    let c = cli.lock().unwrap();
    assert_eq!((c.cloak.as_str(), c.hidden.len(), c.apps.len()), ("--cloak-on", 1, 1));
}

#[test]
fn start_refusals() {
    let cases: Vec<(Cli, &str)> = vec![
        (Cli { inverse: "--inv-on".into(), ..Default::default() }, "inverse"),
        (Cli { cloak: "weird".into(), ..Default::default() }, hidhide::FAILED),
        (Cli { apps: vec![r"C:\Steam\steam.exe".into()], ..Default::default() }, "Remove Steam"),
        (Cli { gaming: gaming(&[]), ..Default::default() }, "selected controllers"),
        (Cli { gaming: gaming(&[(r"HID\VID_044F&PID_04060", true, true), (NEO, true, true), (OTHER_VENDOR, true, true)]), ..Default::default() }, "selected controllers"),
        (Cli { gaming: gaming(&[(STICK, false, true)]), ..Default::default() }, "selected controllers"),
        (Cli { gaming: gaming(&[(STICK, true, false)]), ..Default::default() }, "selected controllers"),
        (Cli { hidden: ["OTHER".to_string()].into(), ..Default::default() }, "other hidden devices"),
        (Cli { gaming: "{}".into(), ..Default::default() }, hidhide::FAILED),
        (Cli { gaming: "[".into(), ..Default::default() }, hidhide::FAILED),
        (Cli { gaming: r#"[{"devices":[{"present":true}]}]"#.into(), ..Default::default() }, hidhide::FAILED),
        (Cli { garbage: Some("--dev-list".into()), ..Default::default() }, hidhide::FAILED),
        (Cli { hidden: [String::new()].into(), ..Default::default() }, hidhide::FAILED),
        (Cli { hidden: ["a\"b".to_string()].into(), ..Default::default() }, hidhide::FAILED),
        (Cli { garbage: Some("--app-list".into()), ..Default::default() }, hidhide::FAILED),
    ];
    for (state, message) in cases {
        let dir = temp("refusal");
        let mut hiding = hiding(&Arc::new(Mutex::new(state)), &dir).unwrap();
        let (told, detail) = told(hiding.start(&thrustmaster).unwrap_err());
        assert!(told.contains(message), "{message}");
        assert!(told != hidhide::FAILED || detail.ends_with(": unexpected output"), "{detail}");
    }
}

#[test]
fn instance_paths_yield_complete_ids_only() {
    assert_eq!(hidhide::ids(STICK), Some((0x044f, 0x0405)));
    assert_eq!(hidhide::ids(r"USB\VID_044F&PID_B10A"), Some((0x044f, 0xb10a)));
    for bad in [r"HID\NOTHING", "VID_04", "VID_044F", "VID_044F&PXD_0405", "VID_044F&PID_04", "VID_044F&PID_04050", "VID_+44F&PID_0405", "VID_044F&PID_+405", "VID_04\u{e9}F&PID_0405", "VID_044F&PID_04\u{e9}"] {
        assert_eq!(hidhide::ids(bad), None, "{bad}");
    }
}

#[test]
fn only_wanted_controllers_are_hidden() {
    let dir = temp("wanted");
    let cli = Arc::new(Mutex::new(Cli { gaming: gaming(&[(STICK, true, true), (NEO, true, true), (OTHER_VENDOR, true, true)]), ..Default::default() }));
    let mut hiding = hiding(&cli, &dir).unwrap();
    hiding.start(&thrustmaster).unwrap();
    assert_eq!(cli.lock().unwrap().hidden, [STICK.to_string()].into());
    hiding.close().unwrap();
    // An explicit selection can take another vendor's device.
    let mut hiding = Hiding::new(Some(PathBuf::from("HidHideCLI.exe")), runner(&cli), &dir, &apps()).unwrap();
    hiding.start(&|vid, pid| neo_daemon::models::wanted(&["1234-0001".into()], vid, pid)).unwrap();
    assert_eq!(cli.lock().unwrap().hidden, [OTHER_VENDOR.to_string()].into());
    hiding.close().unwrap();
}

#[test]
fn group_without_device_list_is_ignored() {
    let dir = temp("nogroup");
    let mut state = Cli::default();
    let mut groups: Vec<serde_json::Value> = serde_json::from_str(&state.gaming).unwrap();
    groups.push(serde_json::json!({"name": "empty"}));
    state.gaming = serde_json::to_string(&groups).unwrap();
    hiding(&Arc::new(Mutex::new(state)), &dir).unwrap().start(&thrustmaster).unwrap();
}

#[test]
fn every_cli_failure_names_its_command_and_every_check_its_cause() {
    for failing in ["--dev-list", "--app-list", "--cloak-state", "--inv-state", "--dev-gaming", "--app-reg", "--dev-hide", "--cloak-on"] {
        let dir = temp("fail");
        let cli = Arc::new(Mutex::new(Cli { fail: Some(failing.into()), ..Default::default() }));
        assert_eq!(told(hiding(&cli, &dir).unwrap().start(&thrustmaster).unwrap_err()), expect(hidhide::FAILED, &format!("{failing}: exit 0x1")));
    }
    for failing in ["--app-list", "--cloak-state", "--inv-state"] {
        let dir = temp("verifycall");
        let cli = Arc::new(Mutex::new(Cli::default()));
        let mut h = hiding(&cli, &dir).unwrap();
        h.start(&thrustmaster).unwrap();
        cli.lock().unwrap().fail = Some(failing.into());
        assert_eq!(told(h.verify().unwrap_err()), expect(hidhide::FAILED, &format!("{failing}: exit 0x1")));
    }
    // Second-call failures inside verify (the state flips after start).
    for (field, value, message) in [("cloak", "--cloak-off", hidhide::NOT_HIDING), ("inverse", "--inv-on", hidhide::INVERSE)] {
        let dir = temp("verify");
        let cli = Arc::new(Mutex::new(Cli::default()));
        let mut h = hiding(&cli, &dir).unwrap();
        h.start(&thrustmaster).unwrap();
        let mut c = cli.lock().unwrap();
        if field == "cloak" { c.cloak = value.into() } else { c.inverse = value.into() }
        drop(c);
        assert_eq!(h.verify().unwrap_err(), message.into());
    }
    for change in 0..4 {
        let dir = temp("verify2");
        let cli = Arc::new(Mutex::new(Cli::default()));
        let mut h = hiding(&cli, &dir).unwrap();
        h.start(&thrustmaster).unwrap();
        let mut c = cli.lock().unwrap();
        let expected = match change {
            0 => { c.hidden.clear(); expect(hidhide::NOT_HIDDEN, hidhide::NOT_HIDDEN) }
            1 => { c.apps.clear(); expect(hidhide::NOT_LISTED, "--app-list: the bridge is not listed (ASCII path: true)") }
            2 => { c.apps.push(r"D:\steamwebhelper.exe".into()); expect(hidhide::STEAM_LISTED, hidhide::STEAM_LISTED) }
            _ => { c.fail = Some("--dev-list".into()); expect(hidhide::FAILED, "--dev-list: exit 0x1") }
        };
        drop(c);
        assert_eq!(told(h.verify().unwrap_err()), expected);
    }
}

#[test]
fn a_blocked_slow_or_broken_cli_is_told_apart() {
    let blocked_starts = [4551, 4556, 4557, 4558, 4559, 4580, 4581, 4582].map(|code| (How::Os(code), hidhide::BLOCKED, format!("os error {code}")));
    let others = [
        (How::Exit(0xC0E9_0002_u32 as i32), hidhide::BLOCKED, "exit 0xc0e90002".to_string()), // a file it loads was refused
        (How::Exit(0xC000_0135_u32 as i32), hidhide::FAILED, "exit 0xc0000135".to_string()),
        (How::Killed, hidhide::FAILED, "killed".to_string()),
        (How::Slow, hidhide::SLOW, "timed out".to_string()),
        (How::Os(2), hidhide::NOT_STARTED, "os error 2".to_string()),
        (How::Os(4555), hidhide::NOT_STARTED, "os error 4555".to_string()),
    ];
    for (how, message, cause) in blocked_starts.into_iter().chain(others) {
        let dir = temp("told-apart");
        let cli = Arc::new(Mutex::new(Cli { fail: Some("--dev-list".into()), how, ..Default::default() }));
        assert_eq!(told(hiding(&cli, &dir).unwrap().start(&thrustmaster).unwrap_err()), expect(message, &format!("--dev-list: {cause}")));
    }
}

#[test]
fn a_bridge_missing_from_the_applications_list_says_whether_its_path_is_ascii() {
    // HidHide accepts the path but lists it differently.
    let dir = temp("unlisted");
    let mut cli = runner(&Arc::new(Mutex::new(Cli::default())));
    let inner = std::mem::replace(&mut cli, Box::new(|_, _| Ok((Some(0), String::new()))));
    let garbled: Runner = Box::new(move |path, args| inner(path, args).map(|(code, out)| (code, out.replace('é', "\u{fffd}"))));
    let mut h = Hiding::new(Some("x".into()), garbled, &dir, &[r"C:\Téa\neo-daemon.exe".to_string()]).unwrap();
    assert_eq!(told(h.start(&thrustmaster).unwrap_err()), expect(hidhide::NOT_LISTED, "--app-list: the bridge is not listed (ASCII path: false)"));
}

#[test]
fn messages_fit_the_tray_and_say_what_happened_first() {
    use hidhide::*;
    for message in [BLOCKED, NOT_STARTED, SLOW, FAILED, NOT_RESTORED, NOT_HIDING, NOT_HIDDEN, NOT_LISTED, INVERSE, STEAM_LISTED, NOT_SAVED] {
        let units = |text: &str| text.encode_utf16().count();
        assert!(units(message) <= 255, "balloon: {message}");
        let (first, _) = message.split_once(". ").unwrap();
        assert!(units(first) < 98, "tooltip: {message}");
        assert!(!message.contains("error") && !message.contains("0x") && !message.contains("--"), "{message}");
    }
}

#[test]
fn close_failures_and_unwritable_journal() {
    for failing in ["--dev-unhide", "--cloak-off", "--app-unreg"] {
        let dir = temp("closefail");
        let cli = Arc::new(Mutex::new(Cli::default()));
        let mut h = hiding(&cli, &dir).unwrap();
        h.start(&thrustmaster).unwrap();
        cli.lock().unwrap().fail = Some(failing.into());
        assert_eq!(told(h.close().unwrap_err()), expect(hidhide::NOT_RESTORED, &format!("{failing}: exit 0x1")));
        // Closing HidHide's window would not help when Windows blocks it.
        cli.lock().unwrap().how = How::Os(4551);
        assert_eq!(told(h.close().unwrap_err()), expect(hidhide::BLOCKED, &format!("{failing}: os error 4551")));
    }
    let dir = temp("journalgone");
    let cli = Arc::new(Mutex::new(Cli::default()));
    let mut h = hiding(&cli, &dir).unwrap();
    h.start(&thrustmaster).unwrap();
    std::fs::remove_file(dir.join("hidhide-session.json")).unwrap();
    assert_eq!(told(h.close().unwrap_err()), expect(hidhide::NOT_RESTORED, "recovery file: os error 2"));
    let dir = temp("nodir").join("absent");
    let mut h = Hiding::new(Some("x".into()), runner(&cli), &dir, &[]).unwrap();
    cli.lock().unwrap().hidden.clear();
    cli.lock().unwrap().cloak = "--cloak-off".into();
    assert_eq!(told(h.start(&thrustmaster).unwrap_err()), expect(hidhide::NOT_SAVED, "recovery file: os error 3"));
    cli.lock().unwrap().log.clear();
    h.close().unwrap(); // nothing was changed, so nothing is restored
    assert!(cli.lock().unwrap().log.is_empty());
}

#[test]
fn a_failed_cleanup_step_does_not_stop_the_others() {
    let left = |cli: &Arc<Mutex<Cli>>| {
        let c = cli.lock().unwrap();
        (c.hidden.iter().cloned().collect::<Vec<_>>(), c.cloak.clone(), c.apps.len())
    };
    let journal = |dir: &Path| dir.join("hidhide-session.json").exists();
    let steps = [
        (format!("--dev-unhide {STICK}"), (vec![STICK.to_string()], "--cloak-off".to_string(), 0)),
        ("--cloak-off".into(), (vec![], "--cloak-on".into(), 0)),
        ("--app-unreg".into(), (vec![], "--cloak-off".into(), 1)),
    ];
    for (failing, expected) in steps {
        let dir = temp("cleanup");
        let cli = Arc::new(Mutex::new(Cli::default()));
        let mut h = hiding(&cli, &dir).unwrap();
        h.start(&thrustmaster).unwrap();
        cli.lock().unwrap().fail = Some(failing.clone());
        assert_eq!(told(h.close().unwrap_err()).0, hidhide::NOT_RESTORED);
        assert_eq!((left(&cli), journal(&dir)), (expected, true), "{failing}");
        // The next start finishes the job.
        cli.lock().unwrap().fail = None;
        hiding(&cli, &dir).unwrap();
        assert_eq!((left(&cli), journal(&dir)), ((vec![], "--cloak-off".into(), 0), false), "{failing}");
    }
}

#[test]
fn the_first_failed_cleanup_step_is_the_one_reported() {
    let cli = Arc::new(Mutex::new(Cli::default()));
    let inner = runner(&cli);
    let failing: Runner = Box::new(move |path, args| match args[0].as_str() {
        "--cloak-off" => Ok((Some(2), String::new())),
        "--app-unreg" => Ok((Some(3), String::new())),
        _ => inner(path, args),
    });
    let mut h = Hiding::new(Some("x".into()), failing, &temp("firstfailure"), &apps()).unwrap();
    h.start(&thrustmaster).unwrap();
    assert_eq!(told(h.close().unwrap_err()), expect(hidhide::NOT_RESTORED, "--cloak-off: exit 0x2"));
}

#[test]
fn unexpected_exit_and_io_errors_are_failures() {
    let cli = Arc::new(Mutex::new(Cli::default()));
    let run = runner(&cli);
    assert_eq!(run(Path::new("x"), &["--unknown".into()]).unwrap(), (None, String::new()));
    assert!(run(Path::new("x"), &["--io-error".into()]).is_err());
}

#[test]
fn interrupted_session_journal_is_recovered_or_rejected() {
    let dir = temp("recover");
    let cli = Arc::new(Mutex::new(Cli { hidden: [STICK.to_string()].into(), cloak: "--cloak-on".into(), apps: vec!["A".into()], ..Default::default() }));
    let journal = Journal { devices: vec![STICK.into()], apps: vec!["A".into()], active: "--cloak-off".into() };
    std::fs::write(dir.join("hidhide-session.json"), serde_json::to_string(&journal).unwrap()).unwrap();
    hiding(&cli, &dir).unwrap();
    let c = cli.lock().unwrap().clone();
    assert_eq!((c.hidden.len(), c.cloak.as_str(), c.apps.len()), (0, "--cloak-off", 0));
    for bad in [r#"{"devices":[],"apps":[],"active":"--other"}"#, r#"{"devices":[""],"apps":[],"active":"--cloak-on"}"#, "nope"] {
        std::fs::write(dir.join("hidhide-session.json"), bad).unwrap();
        assert!(hiding(&cli, &dir).err().unwrap().message.contains("recovery data is invalid"));
    }
    std::fs::write(dir.join("hidhide-session.json"), serde_json::to_string(&journal).unwrap()).unwrap();
    cli.lock().unwrap().fail = Some("--dev-unhide".into());
    assert_eq!(told(hiding(&cli, &dir).err().unwrap()), expect(hidhide::NOT_RESTORED, "restoring the last session: --dev-unhide: exit 0x1"));
}

#[test]
fn a_reconnected_controller_on_a_new_port_is_hidden_and_journaled() {
    let dir = temp("rehide");
    let cli = Arc::new(Mutex::new(Cli::default()));
    let mut h = hiding(&cli, &dir).unwrap();
    assert_eq!(h.rehide(&thrustmaster).unwrap_err(), hidhide::FAILED.into()); // not started: nothing to add to
    h.start(&thrustmaster).unwrap();
    // The quadrant comes back as a new device instance (another USB port).
    const MOVED: &str = r"HID\VID_044F&PID_0407\8&NEW";
    cli.lock().unwrap().gaming = gaming(&[(STICK, true, true), (MOVED, true, true)]);
    h.rehide(&thrustmaster).unwrap();
    assert!(cli.lock().unwrap().hidden.contains(MOVED));
    let journal: Journal = serde_json::from_str(&std::fs::read_to_string(dir.join("hidhide-session.json")).unwrap()).unwrap();
    assert!(journal.devices.contains(&MOVED.to_string()));
    h.rehide(&thrustmaster).unwrap(); // nothing new the second time
    h.close().unwrap();
    assert!(cli.lock().unwrap().hidden.is_empty());
    // Failures name the command.
    for failing in ["--dev-gaming", "--dev-list", "--dev-hide"] {
        let dir = temp("rehide-fail");
        let cli = Arc::new(Mutex::new(Cli::default()));
        let mut h = hiding(&cli, &dir).unwrap();
        h.start(&thrustmaster).unwrap();
        cli.lock().unwrap().gaming = gaming(&[(STICK, true, true), (MOVED, true, true)]);
        cli.lock().unwrap().fail = Some(failing.into());
        assert_eq!(told(h.rehide(&thrustmaster).unwrap_err()), expect(hidhide::FAILED, &format!("{failing}: exit 0x1")));
        cli.lock().unwrap().fail = None;
        h.close().unwrap();
    }
    let dir = temp("rehide-journal");
    let cli = Arc::new(Mutex::new(Cli::default()));
    let mut h = hiding(&cli, &dir).unwrap();
    h.start(&thrustmaster).unwrap();
    std::fs::create_dir_all(dir.join("hidhide-session.tmp")).unwrap(); // the journal cannot be written
    assert_eq!(h.rehide(&thrustmaster).unwrap_err().message, hidhide::NOT_SAVED);
}
