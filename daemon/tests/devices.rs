mod common;
use common::*;
use neo_daemon::config;
use neo_daemon::device::{self, PipeServer, SoftwareDevice};
use neo_daemon::emulation::{Controller, Deps, Emulation, Notify, Source, RECONNECT_FAILED};
use neo_daemon::ffi;
use neo_daemon::hidhide::Hiding;
use neo_daemon::neo;
use neo_daemon::protocol;
use neo_daemon::shared::{Links, Shared, Status};
use neo_daemon::tca::{self, HidApi, Reader, Role};
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

fn pair() {
    let mut s = state();
    s.interfaces = vec![Interface::new(0x0405, 64), Interface::new(0x0407, 44)];
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("neo-devices-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn real_tables_construct() {
    let _g = guard();
    let _ = (HidApi::real(), device::DeviceApi::real());
    assert_eq!(device::multi_sz(&["ab", "c"]), [97, 98, 0, 99, 0, 0]);
    let mut field = [7u16; 4];
    ffi::fill(&mut field, "abcdef");
    assert_eq!(field, [97, 98, 99, 0]);
}

#[test]
fn roles_use_generic_attributes_and_lengths_only() {
    let attributes = |vid, pid| ffi::HIDD_ATTRIBUTES { VendorID: vid, ProductID: pid, ..Default::default() };
    assert_eq!(tca::role(&attributes(0x044f, 0x0405), 64), Some(Role::Stick));
    assert_eq!(tca::role(&attributes(0x044f, 0x0406), 64), Some(Role::Stick));
    assert_eq!(tca::role(&attributes(0x044f, 0x0407), 44), Some(Role::Quadrant));
    assert_eq!(tca::role(&attributes(0x044f, 0x0407), 64), None);
    assert_eq!(tca::role(&attributes(0x1234, 0x0405), 64), None);
}

#[test]
fn find_pair_opens_exactly_one_of_each_and_closes_the_rest() {
    let _g = guard();
    assert!(tca::find_pair(&hid_api()).is_err()); // nothing present
    state().interfaces = vec![Interface::new(0x0405, 64)];
    assert!(tca::find_pair(&hid_api()).is_err()); // stick without quadrant
    state().interfaces.clear();
    state().list_invalid = true;
    assert!(tca::find_pair(&hid_api()).err().unwrap().contains("couldn’t list your controllers"));
    state().list_invalid = false;
    let mut bad_open = Interface::new(0x0405, 64);
    bad_open.open = false;
    let mut bad_attributes = Interface::new(0x0405, 64);
    bad_attributes.attributes = false;
    let mut bad_preparsed = Interface::new(0x0405, 64);
    bad_preparsed.preparsed = false;
    let mut bad_caps = Interface::new(0x0405, 64);
    bad_caps.caps = 0;
    let mut other_collection = Interface::new(0x0405, 2);
    other_collection.path.push('2');
    let mut skipped = Interface::new(0x0406, 64);
    skipped.path.push('3');
    {
        let mut s = state();
        s.interfaces = vec![bad_open, bad_attributes, bad_preparsed, bad_caps, other_collection, skipped, Interface::new(0x0407, 44)];
        s.detail_fail.insert(5);
    }
    // Paths are identical for the first four, so they resolve to the first (unopenable) entry; use distinct paths.
    for (index, interface) in state().interfaces.iter_mut().enumerate() {
        interface.path.push_str(&index.to_string());
    }
    // Only the quadrant qualifies: no stick → error, and the quadrant handle is closed.
    let error = tca::find_pair(&hid_api()).err().unwrap();
    assert!(error.contains("exactly one"));
    assert!(state().list_destroyed >= 1);
    {
        let mut s = state();
        s.detail_fail.clear();
        s.closed.clear();
    }
    let (stick, quadrant) = tca::find_pair(&hid_api()).unwrap();
    assert_eq!((stick.role, quadrant.role), (Role::Stick, Role::Quadrant));
    assert_eq!(state().closed.len(), 4); // attributes, preparsed, caps, wrong-length collections
}

#[test]
fn reader_keeps_latest_valid_report_and_flags_unexpected_failure() {
    let _g = guard();
    pair();
    let (stick, quadrant) = tca::find_pair(&hid_api()).unwrap();
    {
        let mut s = state();
        let mut wrong_id = stick_report(0, 1);
        wrong_id[0] = 3;
        s.reads.insert(0, [Read::Data(stick_report(1, 1)), Read::Data(vec![1, 2]), Read::Data(wrong_id), Read::Fail].into());
    }
    let reader = Reader::spawn(hid_api(), stick);
    wait_until(|| reader.failed.load(Ordering::SeqCst));
    assert_eq!(reader.snapshot(), Some(stick_report(1, 1)));
    drop(reader);
    let quiet = Reader::spawn(hid_api(), quadrant);
    std::thread::sleep(Duration::from_millis(5));
    assert_eq!(quiet.snapshot(), None);
    drop(quiet); // blocked read cancelled: not a failure
}

#[test]
fn reader_stops_cleanly_while_reports_keep_arriving() {
    let _g = guard();
    pair();
    let (stick, _quadrant) = tca::find_pair(&hid_api()).unwrap();
    state().reads.insert(0, [Read::Forever(stick_report(4, 1))].into());
    let reader = Reader::spawn(hid_api(), stick);
    wait_until(|| reader.snapshot().is_some());
    drop(reader); // stop is observed between successful reads, not via a failed read
}

#[test]
fn software_device_outcomes() {
    let _g = guard();
    let api = device_api();
    state().sw_result = Some(0);
    let created = SoftwareDevice::create(api, Duration::from_secs(1)).unwrap();
    assert_eq!(state().sw_hardware, device::HARDWARE_ID);
    drop(created);
    assert_eq!(state().sw_closed, 1);
    state().sw_result = Some(-1);
    assert!(SoftwareDevice::create(api, Duration::from_secs(1)).err().unwrap().contains("couldn’t start"));
    state().sw_result = None;
    assert!(SoftwareDevice::create(api, Duration::from_millis(10)).err().unwrap().contains("didn’t appear"));
    state().sw_hr = 0x8007_0005_u32 as i32;
    assert!(SoftwareDevice::create(api, Duration::from_secs(1)).err().unwrap().contains("administrator"));
    state().sw_hr = -2;
    assert!(SoftwareDevice::create(api, Duration::from_secs(1)).err().unwrap().contains("0xfffffffe"));
    assert_eq!(state().sw_closed, 3); // failed creations after a handle was returned are closed
}

#[test]
fn pipe_server_streams_frames_reconnects_and_ends_neutral() {
    let _g = guard();
    let api = device_api();
    state().sddl_fail = true;
    assert!(PipeServer::start(api, "p", Duration::from_millis(1)).err().unwrap().contains("set up its connection to the driver"));
    {
        let mut s = state();
        s.sddl_fail = false;
        s.pipe_invalid = true;
    }
    assert!(PipeServer::start(api, "p", Duration::from_millis(1)).err().unwrap().contains("already running"));
    {
        let mut s = state();
        s.pipe_invalid = false;
        // refused, then already-connected client, write failure, then a normal connection.
        s.connect = [(0, 2), (0, ffi::ERROR_PIPE_CONNECTED), (1, 0)].into();
        s.write_fail_after = Some(2);
    }
    let server = PipeServer::start(api, "p", Duration::from_millis(1)).unwrap();
    let report = neo::input_report([1; 7], 2, 3);
    server.send(report);
    wait_until(|| state().frames.len() > 6 && server.connected.load(Ordering::SeqCst));
    drop(server);
    let s = state();
    assert!(s.frames.iter().any(|f| protocol::parse(f) == Some(report)));
    assert!(s.disconnects >= 2);
    assert_eq!(s.freed, 2);
}

fn deps(runner_fail: Option<&str>, hidden_dir: PathBuf) -> (Deps, Arc<Mutex<Option<String>>>) {
    let fail = Arc::new(Mutex::new(runner_fail.map(String::from)));
    let runner_fail = fail.clone();
    let deps = Deps {
        hid: hid_api(),
        device: device_api(),
        pipe_name: "p".into(),
        hiding: Box::new(move || Hiding::new(Some("HidHideCLI.exe".into()), hidhide_runner(runner_fail.clone()), &hidden_dir, &["neo-daemon.exe".into()])),
        period: Duration::from_millis(1),
        device_timeout: Duration::from_millis(50),
        retry: Duration::from_millis(5),
        checks: Box::new(Vec::new),
    };
    (deps, fail)
}

fn counter() -> (Notify, Arc<AtomicUsize>) {
    let count = Arc::new(AtomicUsize::new(0));
    let inner = count.clone();
    (Arc::new(move || {
        inner.fetch_add(1, Ordering::SeqCst);
    }), count)
}

fn ready_device() {
    let mut s = state();
    s.sw_result = Some(0);
    s.connect = [(1, 0)].into();
}

#[test]
fn validation_session_streams_without_hidhide_or_tca() {
    let _g = guard();
    ready_device();
    let dir = temp("validation");
    let shared = Arc::new(Shared::new(dir.join("config.json"), config::defaults()));
    let (deps, _) = deps(None, dir);
    let (notify, count) = counter();
    let session = Emulation::start(&deps, shared.clone(), Source::Validation, notify).unwrap();
    assert_eq!(*shared.links.lock().unwrap(), Some(Links { source: "validation", hidden: false, tca: false, virtual_neo: true }));
    wait_until(|| state().frames.len() > 3);
    drop(session);
    assert_eq!((shared.status(), count.load(Ordering::SeqCst)), (Status::Idle, 1));
    assert_eq!(*shared.links.lock().unwrap(), None);
    assert_eq!(protocol::parse(state().frames.last().unwrap()), Some(neo::neutral()));
}

#[test]
fn tca_session_maps_hot_reloads_and_releases_on_disconnect() {
    let _g = guard();
    ready_device();
    pair();
    let dir = temp("tca");
    let log = dir.join("neo-daemon.log");
    let shared = Arc::new(Shared::new(dir.join("config.json"), config::defaults()).with_log(log.clone()));
    let (deps, fail) = deps(None, dir.clone());
    let (notify, notified) = counter();
    let session = Emulation::start(&deps, shared.clone(), Source::Tca, notify).unwrap();
    assert!(dir.join("hidhide-session.json").exists());
    assert_eq!(*shared.links.lock().unwrap(), Some(Links { source: "tca", hidden: true, tca: true, virtual_neo: true }));
    std::thread::sleep(Duration::from_millis(10)); // no reports yet: neutral, nothing pressed
    assert!(shared.pressed.lock().unwrap().is_empty());
    {
        let mut s = state();
        s.reads.insert(0, [Read::Data(stick_report(1, 0))].into());
        s.reads.insert(1, [Read::Data(quadrant_report(65535))].into());
    }
    // Left lever at idle (raw 65535): safe start holds the throttle at centre until the lever reaches it.
    let pressed_report = |button: u16| neo::input_report([0, 32768, 32768, 32768, 32768, 32768, 32768], button, 8);
    wait_until(|| state().frames.iter().any(|f| protocol::parse(f) == Some(pressed_report(1))));
    assert_eq!(*shared.pressed.lock().unwrap(), ["s1"]);
    assert_eq!(*shared.levers.lock().unwrap(), Some([0.0, 1.0 - 32768.0 / 65535.0]));
    wait_until(|| shared.monitor.lock().unwrap().is_some_and(|m| m.roll == -1.0 && !m.armed));
    let mut changed = config::defaults();
    changed.buttons.insert("s1".into(), vec![15]);
    shared.save(changed.clone()).unwrap();
    wait_until(|| state().frames.iter().any(|f| protocol::parse(f) == Some(pressed_report(1 << 14))));
    // A preview runs without being saved; its pause combo (s1 + s2) pauses input: neutral frames, a tray refresh.
    let mut preview = changed;
    preview.combos.pause = vec!["s1".into(), "s2".into()];
    shared.set_preview(Some(preview)).unwrap();
    let before = notified.load(Ordering::SeqCst);
    state().reads.insert(0, [Read::Data(stick_report(3, 0))].into());
    wait_until(|| shared.paused());
    assert!(notified.load(Ordering::SeqCst) > before);
    state().frames.clear();
    wait_until(|| state().frames.iter().any(|f| protocol::parse(f) == Some(neo::neutral())));
    assert!(state().frames.iter().all(|f| protocol::parse(f) == Some(neo::neutral())));
    state().reads.insert(0, [Read::Data(stick_report(1, 0))].into());
    // The next-profile combo (s4): without saved profiles it explains why; with one it switches to it.
    shared.set_paused(false);
    let mut cycling = config::defaults();
    cycling.combos.next_profile = vec!["s4".into()];
    shared.set_preview(Some(cycling)).unwrap();
    state().reads.insert(0, [Read::Data(stick_report(8, 0))].into());
    wait_until(|| shared.notices.lock().unwrap().len() == 1);
    assert_eq!(shared.take_notice().map(|n| (n.title, n.error)), Some(("Profile not switched", true)));
    state().reads.insert(0, [Read::Data(stick_report(0, 0))].into());
    wait_until(|| shared.pressed.lock().unwrap().is_empty());
    let mut night = config::defaults();
    night.axes.roll.curve = 0.25;
    neo_daemon::profiles::save(&shared.profiles_dir(), "Night", &night).unwrap();
    state().reads.insert(0, [Read::Data(stick_report(8, 0))].into());
    wait_until(|| shared.notices.lock().unwrap().len() == 1);
    assert_eq!(shared.take_notice().map(|n| n.text), Some("Now flying with Night.".into()));
    assert_eq!((shared.config().1, shared.previewing()), (night, false));
    let mut hat_up = stick_report(1, 0);
    hat_up[7] = 0;
    state().reads.insert(0, [Read::Data(hat_up)].into());
    wait_until(|| *shared.pressed.lock().unwrap() == ["s1", "hat-up"]);
    // The quadrant is unplugged: controls are released, the virtual NEO stays, and the bridge waits for it.
    shared.notices.lock().unwrap().clear();
    {
        let mut s = state();
        s.interfaces.clear();
        s.reads.insert(1, [Read::Fail].into());
    }
    wait_until(|| shared.notices.lock().unwrap().len() == 1);
    assert_eq!(shared.take_notice().map(|n| (n.title, n.error)), Some(("TCA disconnected", true)));
    assert_eq!(*shared.links.lock().unwrap(), Some(Links { source: "tca", hidden: true, tca: false, virtual_neo: true }));
    assert!(shared.pressed.lock().unwrap().is_empty() && shared.levers.lock().unwrap().is_none() && shared.monitor.lock().unwrap().is_none());
    std::thread::sleep(Duration::from_millis(30)); // several searches find nothing
    state().frames.clear();
    wait_until(|| state().frames.len() > 2);
    assert!(state().frames.iter().all(|f| protocol::parse(f) == Some(neo::neutral())));
    assert!(shared.links.lock().unwrap().is_some_and(|links| links.virtual_neo)); // the session is still running
    // It returns: hidden again, read again, and safe start holds the throttle until the lever reaches centre.
    pair();
    {
        let mut s = state();
        s.reads.insert(0, [Read::Data(stick_report(1, 0))].into());
        s.reads.insert(1, [Read::Data(quadrant_report(0))].into());
    }
    wait_until(|| shared.notices.lock().unwrap().len() == 1);
    assert_eq!(shared.take_notice().map(|n| (n.title, n.error)), Some(("TCA reconnected", false)));
    assert!(shared.links.lock().unwrap().is_some_and(|links| links.tca));
    wait_until(|| *shared.pressed.lock().unwrap() == ["s1"]);
    wait_until(|| shared.monitor.lock().unwrap().is_some_and(|m| !m.armed));
    // A device that comes back but cannot be hidden again stops the session.
    *fail.lock().unwrap() = Some("--dev-gaming".into());
    state().reads.insert(0, [Read::Fail].into());
    wait_until(|| shared.status() == Status::Error(RECONNECT_FAILED.into()));
    assert!(std::fs::read_to_string(&log).unwrap().contains(" rehide failed: --dev-gaming: exit 0x1\n"));
    assert!(!dir.join("hidhide-session.json").exists());
    assert!(shared.pressed.lock().unwrap().is_empty());
    assert_eq!(*shared.levers.lock().unwrap(), None);
    // The session ends unpaused, without a preview or monitor.
    assert!(!shared.paused() && !shared.previewing() && shared.monitor.lock().unwrap().is_none());
    drop(session);
}

#[test]
fn head_tracking_moves_the_camera_and_a_busy_port_is_reported() {
    let _g = guard();
    ready_device();
    pair();
    state().reads.insert(0, [Read::Forever(stick_report(0, 8192))].into());
    state().reads.insert(1, [Read::Forever(quadrant_report(32768))].into());
    let dir = temp("head");
    let mut cfg = config::defaults();
    cfg.head_tracking.enabled = true;
    cfg.head_tracking.port = 47_000 + (std::process::id() % 2000) as u16;
    let shared = Arc::new(Shared::new(dir.join("config.json"), cfg.clone()));
    let (first, _) = deps(None, dir.clone());
    let (notify, _) = counter();
    let session = Emulation::start(&first, shared.clone(), Source::Tca, notify.clone()).unwrap();
    let sender = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let mut datagram = [0u8; 48];
    datagram[24..32].copy_from_slice(&22.5f64.to_le_bytes()); // half of the 45° yaw range
    wait_until(|| {
        sender.send_to(&datagram, ("127.0.0.1", cfg.head_tracking.port)).unwrap();
        shared.monitor.lock().unwrap().is_some_and(|m| m.head == Some([22.5, 0.0]))
    });
    let rx = shared.monitor.lock().unwrap().unwrap().axes[3];
    assert_eq!(rx, neo::unit16(neo::shape(0.5, &cfg.head_tracking.tuning)));
    // A second session on the same port cannot listen: it says so and still emulates.
    let blocked = Arc::new(Shared::new(temp("head2").join("config.json"), cfg.clone()));
    let (other, _) = deps(None, temp("head2"));
    drop(session);
    let holder = std::net::UdpSocket::bind(("127.0.0.1", cfg.head_tracking.port)).unwrap();
    let second = Emulation::start(&other, blocked.clone(), Source::Tca, notify).unwrap();
    assert_eq!(blocked.take_notice().map(|n| n.title), Some("Head tracking off"));
    drop(second);
    drop(holder);
}

#[test]
fn sidestick_disconnect_reconnects_too() {
    let _g = guard();
    ready_device();
    pair();
    let dir = temp("stickfail");
    let shared = Arc::new(Shared::new(dir.join("config.json"), config::defaults()));
    let (deps, _) = deps(None, dir);
    let (notify, _) = counter();
    let session = Emulation::start(&deps, shared.clone(), Source::Tca, notify).unwrap();
    state().reads.insert(0, [Read::Fail].into());
    wait_until(|| shared.notices.lock().unwrap().len() == 2);
    assert_eq!(shared.notices.lock().unwrap().iter().map(|n| n.title).collect::<Vec<_>>(), ["TCA disconnected", "TCA reconnected"]);
    assert!(shared.links.lock().unwrap().is_some_and(|links| links.virtual_neo)); // the session is still running
    drop(session);
}

#[test]
fn startup_failures_release_everything_and_report_the_first_cause() {
    let _g = guard();
    let dir = temp("failures");
    let log = dir.join("neo-daemon.log");
    let shared = Arc::new(Shared::new(dir.join("config.json"), config::defaults()).with_log(log.clone()));
    let (notify, _) = counter();
    // Hiding factory error.
    let mut broken = deps(None, dir.clone()).0;
    broken.hiding = Box::new(|| Err("no hidhide".into()));
    assert_eq!(Emulation::start(&broken, shared.clone(), Source::Tca, notify.clone()).err().unwrap(), "no hidhide");
    // HidHide refuses to start.
    let (failing, _) = deps(Some("--cloak-state"), dir.clone());
    assert!(Emulation::start(&failing, shared.clone(), Source::Tca, notify.clone()).err().unwrap().contains("HidHide"));
    assert!(std::fs::read_to_string(&log).unwrap().ends_with(" start failed: --cloak-state: exit 0x1\n"));
    // No TCA present: HidHide restored.
    let (no_tca, _) = deps(None, dir.clone());
    assert!(Emulation::start(&no_tca, shared.clone(), Source::Tca, notify.clone()).err().unwrap().contains("exactly one"));
    assert!(!dir.join("hidhide-session.json").exists());
    // Pipe unavailable.
    pair();
    state().pipe_invalid = true;
    assert!(Emulation::start(&no_tca, shared.clone(), Source::Tca, notify.clone()).err().unwrap().contains("already running"));
    state().pipe_invalid = false;
    // Device missing, and restoring HidHide then fails: the cleanup failure wins, and the log has both.
    let (restore_fails, fail) = deps(None, dir.clone());
    state().sw_result = Some(-1);
    *fail.lock().unwrap() = None;
    let fail_later = fail.clone();
    let mut wrapped = restore_fails;
    let original = std::mem::replace(&mut wrapped.hiding, Box::new(|| Err("".into())));
    wrapped.hiding = Box::new(move || {
        let hiding = original();
        *fail_later.lock().unwrap() = Some("--dev-unhide".into());
        hiding
    });
    assert_eq!(Emulation::start(&wrapped, shared.clone(), Source::Tca, notify.clone()).err().unwrap(), neo_daemon::hidhide::NOT_RESTORED);
    let text = std::fs::read_to_string(&log).unwrap();
    let lines: Vec<&str> = text.lines().rev().take(2).collect();
    assert!(lines[1].contains(" start failed: The virtual NEO couldn’t start.") && lines[0].ends_with(" restore failed: --dev-unhide: exit 0x1"), "{lines:?}");
    // Device failure with clean restore reports the device error.
    let (device_fails, _) = deps(None, temp("failures2"));
    assert!(Emulation::start(&device_fails, shared, Source::Tca, notify).err().unwrap().contains("couldn’t start"));
}

#[test]
fn restore_failure_after_a_clean_stop_is_reported() {
    let _g = guard();
    ready_device();
    pair();
    let dir = temp("stopfail");
    let shared = Arc::new(Shared::new(dir.join("config.json"), config::defaults()));
    let (deps, fail) = deps(None, dir);
    let (notify, _) = counter();
    let session = Emulation::start(&deps, shared.clone(), Source::Tca, notify).unwrap();
    *fail.lock().unwrap() = Some("--dev-unhide".into());
    drop(session);
    assert_eq!(shared.status(), Status::Error(neo_daemon::hidhide::NOT_RESTORED.into()));
}

#[test]
fn controller_start_stop_errors_and_shutdown() {
    let _g = guard();
    let dir = temp("controller");
    let shared = Arc::new(Shared::new(dir.join("config.json"), config::defaults()));
    let (deps, _) = deps(None, dir);
    let (notify, count) = counter();
    let controller = Controller::new(shared.clone(), deps, Source::Validation, notify);
    controller.stop(); // not emulating: ignored
    assert_eq!(count.load(Ordering::SeqCst), 0);
    state().sw_result = Some(-1);
    controller.start();
    controller.wait();
    assert!(matches!(shared.status(), Status::Error(_)));
    ready_device();
    controller.start();
    controller.start(); // ignored while starting/emulating
    controller.wait();
    assert_eq!(shared.status(), Status::Emulating);
    assert!(shared.warnings.lock().unwrap().is_empty() && shared.notices.lock().unwrap().is_empty());
    controller.stop();
    controller.wait();
    assert_eq!(shared.status(), Status::Idle);
    state().connect = [(1, 0)].into();
    controller.start();
    controller.wait();
    controller.shutdown();
    assert_eq!(shared.status(), Status::Idle);
    assert!(count.load(Ordering::SeqCst) >= 8);
}
