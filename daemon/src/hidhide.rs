//! Session-owned HidHide changes (port of app/hiding.py); private identifiers never reach messages.
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
pub use crate::process::{run_cli, Runner};
use std::path::{Path, PathBuf};
use std::time::Duration;

// What the player reads: what happened first (the tray tooltip is short), then what to do. No error codes.
pub const BLOCKED: &str = "Windows blocked part of HidHide, so the bridge can’t hide your TCA. See “Windows blocked a file” under Troubleshooting in the README.";
pub const NOT_STARTED: &str = "The bridge couldn’t start HidHide. Reinstall HidHide and restart your PC, then start emulation again.";
pub const SLOW: &str = "HidHide took too long to answer. Close the HidHide Configuration Client, then start emulation again.";
pub const FAILED: &str = "HidHide couldn’t hide your TCA. Close the HidHide Configuration Client and reconnect both controllers, then start emulation again.";
pub const NOT_RESTORED: &str = "The bridge couldn’t restore HidHide’s settings, so your TCA may still be hidden. Close the HidHide Configuration Client, then start emulation again to retry.";
pub const NOT_HIDING: &str = "Hiding is off in HidHide, so the game can still see your TCA. Close the HidHide Configuration Client, then start emulation again.";
pub const NOT_HIDDEN: &str = "HidHide didn’t hide both TCA controllers. Reconnect them, then start emulation again.";
pub const NOT_LISTED: &str = r"HidHide didn’t add the bridge to its Applications list. Move the bridge to a folder such as C:\Tools\tca-neo-bridge, then start emulation again.";
pub const INVERSE: &str = "HidHide’s inverse application cloak is on, so the bridge can’t hide your TCA. Turn it off in the HidHide Configuration Client, then start emulation again.";
pub const STEAM_LISTED: &str = "Steam is in HidHide’s Applications list, so it can still see your TCA. Remove Steam from the list, then start emulation again.";
pub const NOT_SAVED: &str = "The bridge couldn’t save its HidHide recovery file. Free some disk space, then start emulation again.";

/// A failure as the player reads it, and what the private log records about it: the HidHide command and an error or
/// exit code, never its arguments or output (they hold device paths).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub message: String,
    pub detail: String,
}

impl Failure {
    fn new(message: &str, detail: String) -> Self {
        Self { message: message.into(), detail }
    }
}

/// A failure whose message already says everything.
impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self { detail: message.clone(), message }
    }
}

impl From<&str> for Failure {
    fn from(message: &str) -> Self {
        message.to_string().into()
    }
}

/// Windows refused to run the file: ERROR_SYSTEM_INTEGRITY_POLICY_VIOLATION, or one of the _REPUTATION_ codes.
fn blocked_start(error: i32) -> bool {
    matches!(error, 4551 | 4556..=4559 | 4580..=4582)
}

/// The process started, but Windows refused a file it loads: an exit code from the STATUS_SYSTEM_INTEGRITY_ family.
fn blocked_exit(code: i32) -> bool {
    code as u32 >> 16 == 0xC0E9
}

fn unexpected(command: &str) -> Failure {
    Failure::new(FAILED, format!("{command}: unexpected output"))
}

fn file_failure(message: &str, error: std::io::Error) -> Failure {
    Failure::new(message, format!("recovery file: {}", io_cause(&error)))
}

fn io_cause(error: &std::io::Error) -> String {
    error.raw_os_error().map_or_else(|| error.kind().to_string(), |code| format!("os error {code}"))
}

pub fn installation(program_files: &Path) -> Option<PathBuf> {
    ["Nefarius Software Solutions", "Nefarius Software Solutions e.U."]
        .iter()
        .flat_map(|vendor| ["HidHideCLI.exe", "x64/HidHideCLI.exe"].map(|name| program_files.join(vendor).join("HidHide").join(name)))
        .find(|path| path.is_file())
}

pub fn real_runner() -> Runner {
    crate::process::runner(Duration::from_secs(5))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Journal {
    pub devices: Vec<String>,
    pub apps: Vec<String>,
    pub active: String,
}

pub struct Hiding {
    cli: PathBuf,
    runner: Runner,
    journal: PathBuf,
    applications: Vec<String>,
    state: Option<Journal>,
    expected: BTreeSet<String>,
}

fn steam(path: &str) -> bool {
    let name = Path::new(path).file_name().map(|n| n.to_string_lossy().to_lowercase());
    matches!(name.as_deref(), Some("steam.exe" | "steamwebhelper.exe"))
}

impl Hiding {
    /// Recovers (restores) a journal left by an interrupted session before anything else.
    pub fn new(cli: Option<PathBuf>, runner: Runner, local: &Path, applications: &[String]) -> Result<Self, Failure> {
        let cli = cli.ok_or("Install HidHide, then start emulation again.")?;
        let mut seen = BTreeSet::new();
        let applications: Vec<String> = applications.iter().filter(|a| seen.insert(a.to_string())).cloned().collect();
        let mut hiding = Self { cli, runner, journal: local.join("hidhide-session.json"), applications, state: None, expected: BTreeSet::new() };
        if let Ok(text) = std::fs::read_to_string(&hiding.journal) {
            let state: Journal = serde_json::from_str(&text)
                .ok()
                .filter(|j: &Journal| ["--cloak-on", "--cloak-off"].contains(&j.active.as_str()) && j.devices.iter().chain(&j.apps).all(|v| !v.is_empty()))
                .ok_or(r"The bridge couldn’t read its HidHide recovery file, so your TCA may still be hidden. Unhide it in the HidHide Configuration Client, then delete hidhide-session.json from %LOCALAPPDATA%\tca-neo-bridge.")?;
            hiding.state = Some(state);
            hiding.close().map_err(|failure| Failure { detail: format!("restoring the last session: {}", failure.detail), ..failure })?;
        }
        Ok(hiding)
    }

    fn call(&self, args: &[&str]) -> Result<String, Failure> {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        let (message, cause) = match (self.runner)(&self.cli, &args) {
            Ok((Some(0), stdout)) => return Ok(stdout),
            Ok((Some(code), _)) => (if blocked_exit(code) { BLOCKED } else { FAILED }, format!("exit 0x{code:x}")),
            Ok((None, _)) => (FAILED, "killed".into()),
            Err(error) if error.kind() == std::io::ErrorKind::TimedOut => (SLOW, io_cause(&error)),
            Err(error) => (if error.raw_os_error().is_some_and(blocked_start) { BLOCKED } else { NOT_STARTED }, io_cause(&error)),
        };
        Err(Failure::new(message, format!("{}: {cause}", args[0])))
    }

    fn entries(&self, kind: &str) -> Result<BTreeSet<String>, Failure> {
        let command = format!("--{kind}-list");
        let text = self.call(&[&command])?;
        let prefix = if kind == "dev" { "--dev-hide \"" } else { "--app-reg \"" };
        text.lines()
            .map(|line| {
                let value = line.strip_prefix(prefix).and_then(|rest| rest.strip_suffix('"')).filter(|v| !v.is_empty() && !v.contains('"'));
                value.map(|v| if kind == "dev" { v.to_uppercase() } else { v.to_string() }).ok_or_else(|| unexpected(&command))
            })
            .collect()
    }

    fn save(&self) -> Result<(), Failure> {
        let temporary = self.journal.with_extension("tmp");
        std::fs::write(&temporary, serde_json::to_string(&self.state).unwrap())
            .and_then(|()| std::fs::rename(&temporary, &self.journal))
            .map_err(|error| file_failure(NOT_SAVED, error))
    }

    fn devices(&self, pids: &[&str]) -> Result<BTreeSet<String>, Failure> {
        const COMMAND: &str = "--dev-gaming";
        let data: serde_json::Value = serde_json::from_str(&self.call(&[COMMAND])?).map_err(|_| unexpected(COMMAND))?;
        let groups = data.as_array().ok_or_else(|| unexpected(COMMAND))?;
        let mut found = BTreeSet::new();
        for device in groups.iter().flat_map(|g| g["devices"].as_array().into_iter().flatten()) {
            let path = device["deviceInstancePath"].as_str().ok_or_else(|| unexpected(COMMAND))?.to_uppercase();
            let matches = pids.iter().any(|pid| {
                let key = format!("VID_044F&PID_{pid}");
                path.match_indices(&key).any(|(at, _)| matches!(path.as_bytes().get(at + key.len()), None | Some(b'&' | b'\\')))
            });
            if device["present"] == true && device["gamingDevice"] == true && matches {
                found.insert(path);
            }
        }
        Ok(found)
    }

    pub fn start(&mut self) -> Result<(), Failure> {
        let hidden = self.entries("dev")?;
        let apps = self.entries("app")?;
        let active = self.call(&["--cloak-state"])?;
        if !["--cloak-on", "--cloak-off"].contains(&active.as_str()) {
            return Err(unexpected("--cloak-state"));
        }
        if self.call(&["--inv-state"])? != "--inv-off" {
            return Err(INVERSE.into());
        }
        if apps.iter().any(|p| steam(p)) {
            return Err(STEAM_LISTED.into());
        }
        let stick = self.devices(&["0405", "0406"])?;
        let quadrant = self.devices(&["0407"])?;
        if stick.is_empty() || quadrant.is_empty() {
            return Err("HidHide can’t find both TCA controllers. Reconnect them, then start emulation again.".into());
        }
        let devices: BTreeSet<String> = stick.union(&quadrant).cloned().collect();
        if active == "--cloak-off" && !hidden.is_subset(&devices) {
            return Err("Hiding is off in HidHide, but its list holds other devices. In the HidHide Configuration Client, turn hiding on or clear the entries you don’t need, then start emulation again.".into());
        }
        let registered: BTreeSet<String> = apps.iter().map(|a| a.to_lowercase()).collect();
        self.state = Some(Journal {
            devices: devices.difference(&hidden).cloned().collect(),
            apps: self.applications.iter().filter(|p| !registered.contains(&p.to_lowercase())).cloned().collect(),
            active,
        });
        if let Err(failure) = self.save() {
            self.state = None; // HidHide is untouched so far: there is nothing to restore
            return Err(failure);
        }
        let state = self.state.clone().unwrap();
        for app in &state.apps {
            self.call(&["--app-reg", app])?;
        }
        for device in &state.devices {
            self.call(&["--dev-hide", device])?;
        }
        self.call(&["--cloak-on"])?;
        self.expected = devices;
        self.verify()
    }

    pub fn verify(&self) -> Result<(), Failure> {
        let apps: BTreeSet<String> = self.entries("app")?.iter().map(|a| a.to_lowercase()).collect();
        if self.call(&["--cloak-state"])? != "--cloak-on" {
            return Err(NOT_HIDING.into());
        }
        if self.call(&["--inv-state"])? != "--inv-off" {
            return Err(INVERSE.into());
        }
        if !self.expected.is_subset(&self.entries("dev")?) {
            return Err(NOT_HIDDEN.into());
        }
        if !self.applications.iter().all(|p| apps.contains(&p.to_lowercase())) {
            // The path itself stays out of the log; whether it is plain ASCII tells an encoding problem from another.
            let ascii = self.applications.iter().all(|p| p.is_ascii());
            return Err(Failure::new(NOT_LISTED, format!("--app-list: the bridge is not listed (ASCII path: {ascii})")));
        }
        if apps.iter().any(|p| steam(p)) {
            return Err(STEAM_LISTED.into());
        }
        Ok(())
    }

    /// After a TCA reconnects, possibly on another USB port as a new device instance: journal and hide every
    /// supported device not hidden yet, so `close` unhides it too, then check the result.
    pub fn rehide(&mut self) -> Result<(), Failure> {
        let found = self.devices(&["0405", "0406", "0407"])?;
        let fresh: Vec<String> = found.difference(&self.entries("dev")?).cloned().collect();
        self.state.as_mut().ok_or(FAILED)?.devices.extend(fresh.iter().cloned());
        self.save()?;
        for device in &fresh {
            self.call(&["--dev-hide", device])?;
        }
        self.expected.extend(found);
        self.verify()
    }

    /// Undo what `start` changed, as far as possible, and report the first failure. A failure keeps the journal, so the
    /// next start tries again.
    pub fn close(&mut self) -> Result<(), Failure> {
        self.restore().map_err(|failure| Failure { message: if failure.message == BLOCKED { BLOCKED } else { NOT_RESTORED }.into(), ..failure })
    }

    fn restore(&mut self) -> Result<(), Failure> {
        let Some(state) = self.state.clone() else { return Ok(()) };
        let devices = state.devices.iter().map(|device| vec!["--dev-unhide", device.as_str()]);
        let apps = state.apps.iter().map(|app| vec!["--app-unreg", app.as_str()]);
        // Run every step before looking at the results: one failure must not leave the rest undone.
        // Repeating a step is safe, because HidHide ignores entries that are already gone.
        let results: Vec<_> = devices.chain([vec![state.active.as_str()]]).chain(apps).map(|step| self.call(&step)).collect();
        results.into_iter().collect::<Result<Vec<_>, _>>()?;
        std::fs::remove_file(&self.journal).map_err(|error| file_failure(NOT_RESTORED, error))?;
        self.state = None;
        Ok(())
    }
}
