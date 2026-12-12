use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;

use super::error::StudioError;
use super::window_control::{NativeObsWindowControl, ObsWindowControl, WindowAttentionState};

#[cfg(target_os = "windows")]
use windows::Win32::Foundation::CloseHandle;
#[cfg(target_os = "windows")]
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};

struct OwnedObsProcess {
    pid: u32,
    child: Option<Child>,
}

pub struct ObsProcessManager {
    owned: Mutex<Option<OwnedObsProcess>>,
    window: Arc<dyn ObsWindowControl>,
    hide_generation: Arc<AtomicU64>,
}

impl Default for ObsProcessManager {
    fn default() -> Self {
        Self::new(Arc::new(NativeObsWindowControl))
    }
}

impl ObsProcessManager {
    pub fn new(window: Arc<dyn ObsWindowControl>) -> Self {
        Self {
            owned: Mutex::new(None),
            window,
            hide_generation: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn installations(&self) -> Vec<PathBuf> {
        installation_candidates()
            .into_iter()
            .filter(|path| path.is_file())
            .collect()
    }

    pub fn running_pid(&self) -> Option<u32> {
        running_obs_processes().into_iter().next()
    }

    pub fn owned_pid(&self) -> Option<u32> {
        let mut owned = self.owned.lock();
        if let Some(process) = owned.as_mut() {
            if owned_process_is_running(process) {
                return Some(process.pid);
            }
            *owned = None;
        }
        None
    }

    pub fn attention_state(&self) -> WindowAttentionState {
        #[cfg(test)]
        {
            self.window.attention_state(1)
        }
        #[cfg(not(test))]
        {
            let Some(pid) = self.running_pid() else {
                return WindowAttentionState::Unknown;
            };
            self.window.attention_state(pid)
        }
    }

    #[cfg(all(test, unix))]
    pub(crate) fn adopt_child_for_test(&self, child: Child) -> u32 {
        let pid = child.id();
        *self.owned.lock() = Some(OwnedObsProcess {
            pid,
            child: Some(child),
        });
        pid
    }

    pub fn ensure_running(
        &self,
        collection: Option<&str>,
        scene: Option<&str>,
        background: bool,
    ) -> Result<u32, StudioError> {
        if let Some(pid) = self.running_pid() {
            return Ok(pid);
        }
        let Some(executable) = self.installations().into_iter().next() else {
            return Err(StudioError::ObsNotFound);
        };
        let arguments = launch_arguments(collection, scene, background);

        #[cfg(target_os = "macos")]
        {
            let existing = running_obs_processes();
            let application = macos_application_bundle(&executable)
                .ok_or_else(|| StudioError::InvalidInput("invalid OBS application".into()))?;
            let status = Command::new("/usr/bin/open")
                .arg("-n")
                .arg(application)
                .arg("--args")
                .args(arguments)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map_err(|_| StudioError::ObsNotRunning)?;
            if !status.success() {
                return Err(StudioError::ObsNotRunning);
            }

            let deadline = Instant::now() + Duration::from_secs(10);
            while Instant::now() < deadline {
                if let Some(pid) = running_obs_processes()
                    .into_iter()
                    .find(|pid| !existing.contains(pid))
                {
                    *self.owned.lock() = Some(OwnedObsProcess { pid, child: None });
                    return Ok(pid);
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(StudioError::ObsNotRunning)
        }

        #[cfg(not(target_os = "macos"))]
        {
            let working_directory = executable
                .parent()
                .ok_or_else(|| StudioError::InvalidInput("invalid OBS executable".into()))?;
            let mut command = Command::new(&executable);
            command
                .current_dir(working_directory)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .args(arguments);
            let child = command.spawn().map_err(|_| StudioError::ObsNotRunning)?;
            let pid = child.id();
            *self.owned.lock() = Some(OwnedObsProcess {
                pid,
                child: Some(child),
            });
            Ok(pid)
        }
    }

    pub fn wait_until_running(&self, pid: u32, timeout: Duration) -> bool {
        let deadline = std::time::Instant::now() + timeout;
        while std::time::Instant::now() < deadline {
            if process_is_running(pid) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        false
    }

    pub fn minimize_owned(&self) -> Result<(), StudioError> {
        let pid = self.owned_pid().ok_or(StudioError::ObsNotRunning)?;
        self.start_hide_maintenance(pid);
        self.window.minimize(pid)
    }

    pub fn shutdown_owned(&self) -> Result<(), StudioError> {
        self.cancel_hide_maintenance();
        let Some(mut process) = self.owned.lock().take() else {
            return Ok(());
        };

        if !owned_process_is_running(&mut process) {
            return Ok(());
        }

        let graceful_timeout = if cfg!(test) {
            Duration::from_millis(100)
        } else {
            Duration::from_secs(10)
        };
        if request_graceful_exit(process.pid)
            && wait_for_owned_exit(&mut process, Instant::now() + graceful_timeout)?
        {
            return Ok(());
        }

        tracing::info!("owned OBS did not exit after a graceful request");
        if let Some(child) = process.child.as_mut() {
            if let Err(error) = child.kill() {
                if owned_process_is_running(&mut process) {
                    return Err(error.into());
                }
                return Ok(());
            }
        } else if !force_kill_process(process.pid) && process_is_running(process.pid) {
            return Err(StudioError::ObsNotRunning);
        }

        let force_timeout = if cfg!(test) {
            Duration::from_secs(1)
        } else {
            Duration::from_secs(3)
        };
        if wait_for_owned_exit(&mut process, Instant::now() + force_timeout)? {
            return Ok(());
        }

        Err(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            "timed out waiting for owned OBS to exit",
        )
        .into())
    }

    pub fn show(&self, collection: Option<&str>, scene: Option<&str>) -> Result<u32, StudioError> {
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(pid) = self.running_pid() {
                match self.activate(pid) {
                    Ok(()) => {
                        std::thread::sleep(Duration::from_millis(250));
                        if process_is_running(pid) {
                            return Ok(pid);
                        }
                    }
                    Err(StudioError::ObsNotRunning) => {}
                    Err(error) => return Err(error),
                }
            } else {
                let pid = self.ensure_running(collection, scene, false)?;
                if !self.wait_until_running(pid, Duration::from_secs(10)) {
                    return Err(StudioError::ObsNotRunning);
                }
                match self.activate(pid) {
                    Ok(()) if process_is_running(pid) => return Ok(pid),
                    Ok(()) | Err(StudioError::ObsNotRunning) => {}
                    Err(error) => return Err(error),
                }
            }
            if Instant::now() >= deadline {
                return Err(StudioError::WindowUnsupported);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    pub fn activate(&self, pid: u32) -> Result<(), StudioError> {
        self.cancel_hide_maintenance();
        if !process_is_running(pid) {
            return Err(StudioError::ObsNotRunning);
        }
        #[cfg(target_os = "macos")]
        std::thread::sleep(Duration::from_millis(120));
        retry_until_window_ready(Instant::now() + Duration::from_secs(10), || {
            if !process_is_running(pid) {
                return Err(StudioError::ObsNotRunning);
            }
            self.window.activate(pid)
        })
    }

    #[cfg(target_os = "macos")]
    fn start_hide_maintenance(&self, pid: u32) {
        let generation = self.hide_generation.fetch_add(1, Ordering::AcqRel) + 1;
        let current_generation = self.hide_generation.clone();
        let window = self.window.clone();
        std::thread::spawn(move || {
            let deadline = Instant::now() + HIDE_MAINTENANCE_DURATION;
            while Instant::now() < deadline {
                std::thread::sleep(HIDE_MAINTENANCE_INTERVAL);
                if current_generation.load(Ordering::Acquire) != generation
                    || !process_is_running(pid)
                {
                    break;
                }
                let _ = window.minimize(pid);
            }
        });
    }

    #[cfg(not(target_os = "macos"))]
    fn start_hide_maintenance(&self, _pid: u32) {}

    fn cancel_hide_maintenance(&self) {
        self.hide_generation.fetch_add(1, Ordering::AcqRel);
    }
}

fn retry_until_window_ready<T>(
    deadline: Instant,
    mut operation: impl FnMut() -> Result<T, StudioError>,
) -> Result<T, StudioError> {
    loop {
        match operation() {
            Ok(value) => return Ok(value),
            Err(StudioError::WindowUnsupported) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(100));
            }
            Err(error) => return Err(error),
        }
    }
}

#[cfg(target_os = "macos")]
#[cfg(not(test))]
const HIDE_MAINTENANCE_DURATION: Duration = Duration::from_secs(12);
#[cfg(target_os = "macos")]
#[cfg(not(test))]
const HIDE_MAINTENANCE_INTERVAL: Duration = Duration::from_millis(500);
#[cfg(target_os = "macos")]
#[cfg(test)]
const HIDE_MAINTENANCE_DURATION: Duration = Duration::from_millis(400);
#[cfg(target_os = "macos")]
#[cfg(test)]
const HIDE_MAINTENANCE_INTERVAL: Duration = Duration::from_millis(30);

fn owned_process_is_running(process: &mut OwnedObsProcess) -> bool {
    match process.child.as_mut() {
        Some(child) => matches!(child.try_wait(), Ok(None)),
        None => process_is_running(process.pid),
    }
}

fn wait_for_owned_exit(
    process: &mut OwnedObsProcess,
    deadline: Instant,
) -> Result<bool, StudioError> {
    loop {
        match process.child.as_mut() {
            Some(child) => match child.try_wait() {
                Ok(Some(_)) => return Ok(true),
                Ok(None) if Instant::now() < deadline => {
                    std::thread::sleep(Duration::from_millis(20));
                }
                Ok(None) => return Ok(false),
                Err(error) => return Err(error.into()),
            },
            None if process_is_running(process.pid) && Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            None => return Ok(!process_is_running(process.pid)),
        }
    }
}

#[cfg(target_os = "macos")]
fn force_kill_process(pid: u32) -> bool {
    Command::new("/bin/kill")
        .args(["-KILL", &pid.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(not(target_os = "macos"))]
fn force_kill_process(_pid: u32) -> bool {
    false
}

#[cfg(target_os = "macos")]
fn request_graceful_exit(pid: u32) -> bool {
    let script = macos_terminate_script(pid);
    Command::new("/usr/bin/osascript")
        .args(["-l", "JavaScript", "-e", &script])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(target_os = "macos")]
fn macos_terminate_script(pid: u32) -> String {
    format!(
        "ObjC.import('AppKit'); var app = $.NSRunningApplication.runningApplicationWithProcessIdentifier({pid}); if (!app || app.isNil()) throw new Error('OBS process is not running'); app.terminate;"
    )
}

#[cfg(target_os = "windows")]
fn request_graceful_exit(pid: u32) -> bool {
    let pid = pid.to_string();
    Command::new("taskkill.exe")
        .args(["/PID", &pid])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn request_graceful_exit(pid: u32) -> bool {
    Command::new("/bin/kill")
        .args(["-TERM", &pid.to_string()])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

fn launch_arguments(
    collection: Option<&str>,
    scene: Option<&str>,
    _background: bool,
) -> Vec<String> {
    let mut arguments = Vec::new();
    #[cfg(not(target_os = "macos"))]
    if _background {
        arguments.push("--minimize-to-tray".into());
    }
    if let Some(collection) = collection.filter(|value| !value.trim().is_empty()) {
        arguments.extend(["--collection".into(), collection.into()]);
    }
    if let Some(scene) = scene.filter(|value| !value.trim().is_empty()) {
        arguments.extend(["--scene".into(), scene.into()]);
    }
    arguments
}

#[cfg(target_os = "macos")]
pub fn installation_candidates() -> Vec<PathBuf> {
    vec![
        PathBuf::from("/Applications/OBS.app/Contents/MacOS/OBS"),
        PathBuf::from("OBS.app/Contents/MacOS/OBS"),
    ]
}

#[cfg(target_os = "macos")]
fn macos_application_bundle(executable: &Path) -> Option<&Path> {
    executable.ancestors().find(|path| {
        path.extension()
            .is_some_and(|extension| extension == std::ffi::OsStr::new("app"))
    })
}

#[cfg(target_os = "windows")]
pub fn installation_candidates() -> Vec<PathBuf> {
    let mut candidates = Vec::new();
    for root in ["ProgramFiles", "ProgramFiles(x86)", "ProgramW6432"] {
        if let Some(directory) = std::env::var_os(root) {
            candidates.push(
                PathBuf::from(directory)
                    .join("obs-studio")
                    .join("bin")
                    .join("64bit")
                    .join("obs64.exe"),
            );
        }
    }
    candidates
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
pub fn installation_candidates() -> Vec<PathBuf> {
    vec![PathBuf::from("/usr/bin/obs")]
}

#[cfg(target_os = "macos")]
fn running_obs_processes() -> Vec<u32> {
    parse_unix_process_list(&run_output("/bin/ps", &["-axo", "pid=,command="]))
}

#[cfg(target_os = "windows")]
fn running_obs_processes() -> Vec<u32> {
    let Ok(snapshot) = (unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) }) else {
        return Vec::new();
    };
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut processes = Vec::new();
    if unsafe { Process32FirstW(snapshot, &mut entry) }.is_ok() {
        loop {
            if process_entry_name(&entry).eq_ignore_ascii_case("obs64.exe") {
                processes.push(entry.th32ProcessID);
            }
            if unsafe { Process32NextW(snapshot, &mut entry) }.is_err() {
                break;
            }
        }
    }
    let _ = unsafe { CloseHandle(snapshot) };
    processes
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn running_obs_processes() -> Vec<u32> {
    parse_unix_process_list(run_output("/bin/ps", &["-axo", "pid=,command="]))
}

#[cfg(any(
    target_os = "macos",
    not(any(target_os = "macos", target_os = "windows"))
))]
fn run_output(program: &str, arguments: &[&str]) -> String {
    Command::new(program)
        .args(arguments)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).into_owned())
        .unwrap_or_default()
}

#[cfg(any(
    target_os = "macos",
    not(any(target_os = "macos", target_os = "windows"))
))]
fn parse_unix_process_list(output: &str) -> Vec<u32> {
    output
        .lines()
        .filter_map(|line| {
            let line = line.trim_start();
            let (pid, command) = line.split_once(char::is_whitespace)?;
            let command_lower = command.to_ascii_lowercase();
            #[cfg(target_os = "macos")]
            let is_obs = command_lower.contains("obs.app/contents/macos/obs");
            #[cfg(not(target_os = "macos"))]
            let is_obs = command_lower == "/usr/bin/obs"
                || command_lower.starts_with("/opt/obs-studio/bin/64bit/obs");
            if is_obs {
                pid.parse().ok()
            } else {
                None
            }
        })
        .collect()
}

#[cfg(target_os = "windows")]
fn process_entry_name(entry: &PROCESSENTRY32W) -> String {
    let length = entry
        .szExeFile
        .iter()
        .position(|character| *character == 0)
        .unwrap_or(entry.szExeFile.len());
    String::from_utf16_lossy(&entry.szExeFile[..length])
}

#[cfg(target_os = "macos")]
fn process_is_running(pid: u32) -> bool {
    let output = Command::new("/bin/ps")
        .args(["-p", &pid.to_string(), "-o", "stat="])
        .output()
        .ok();
    output.is_some_and(|output| {
        output.status.success()
            && String::from_utf8_lossy(&output.stdout)
                .trim()
                .bytes()
                .next()
                .is_some_and(|state| state != b'Z')
    })
}

#[cfg(target_os = "windows")]
fn process_is_running(pid: u32) -> bool {
    running_obs_processes().contains(&pid)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn process_is_running(_pid: u32) -> bool {
    false
}

pub fn executable_is_obs(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name.eq_ignore_ascii_case("OBS") || name.eq_ignore_ascii_case("obs64.exe")
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::studio::window_control::fake::FakeWindowControl;

    #[cfg(unix)]
    #[test]
    fn unix_process_parser_only_accepts_obs() {
        let output =
            "123 /Applications/OBS.app/Contents/MacOS/OBS\n124 /usr/bin/browser\n125 /tmp/obs\n";
        assert_eq!(parse_unix_process_list(output), vec![123]);
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_process_entry_name_reads_null_terminated_utf16() {
        let mut entry = PROCESSENTRY32W::default();
        let name = "OBS64.EXE";
        for (destination, source) in entry.szExeFile.iter_mut().zip(name.encode_utf16()) {
            *destination = source;
        }
        assert_eq!(process_entry_name(&entry), name);
    }

    #[cfg(target_os = "windows")]
    #[test]
    #[ignore = "requires installed OBS and no other OBS process"]
    fn windows_real_owned_obs_exits_after_graceful_shutdown() {
        let fake = Arc::new(FakeWindowControl::default());
        let manager = ObsProcessManager::new(fake);
        assert_eq!(manager.running_pid(), None);

        let pid = manager
            .ensure_running(None, None, false)
            .expect("launch installed OBS");
        assert_eq!(manager.owned_pid(), Some(pid));
        manager.shutdown_owned().expect("shut down owned OBS");
        assert!(!process_is_running(pid));
        manager
            .shutdown_owned()
            .expect("second shutdown is idempotent");
    }

    #[test]
    fn non_owned_process_is_not_minimized() {
        let fake = Arc::new(FakeWindowControl::default());
        let manager = ObsProcessManager::new(fake.clone());
        assert!(matches!(
            manager.minimize_owned(),
            Err(StudioError::ObsNotRunning)
        ));
        assert!(fake.minimized.lock().expect("minimized").is_empty());
    }

    #[test]
    fn window_activation_retries_until_the_main_window_exists() {
        let mut attempts = 0;
        let result = retry_until_window_ready(Instant::now() + Duration::from_millis(500), || {
            attempts += 1;
            if attempts < 3 {
                Err(StudioError::WindowUnsupported)
            } else {
                Ok(attempts)
            }
        });

        assert_eq!(result.expect("activation eventually succeeds"), 3);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_hide_maintenance_stops_before_explicit_activation() {
        let fake = Arc::new(FakeWindowControl::default());
        let manager = ObsProcessManager::new(fake.clone());
        let mut child = Command::new("/bin/sh")
            .args(["-c", "read value"])
            .stdin(Stdio::piped())
            .spawn()
            .expect("spawn owned test child");
        let stdin = child.stdin.take().expect("test child stdin");
        let pid = manager.adopt_child_for_test(child);

        manager.minimize_owned().expect("initial owned hide");
        std::thread::sleep(Duration::from_millis(120));
        assert!(fake.minimized.lock().expect("minimized").len() >= 2);

        manager.activate(pid).expect("explicit activation");
        let hidden_before = fake.minimized.lock().expect("minimized").len();
        std::thread::sleep(Duration::from_millis(120));
        assert_eq!(
            fake.minimized.lock().expect("minimized").len(),
            hidden_before
        );
        assert_eq!(*fake.activated.lock().expect("activated"), vec![pid]);

        drop(stdin);
        let mut owned = manager.owned.lock();
        if let Some(process) = owned.as_mut() {
            if let Some(child) = process.child.as_mut() {
                let _ = child.kill();
                let _ = child.wait();
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn owned_child_is_cleared_after_process_exit() {
        let fake = Arc::new(FakeWindowControl::default());
        let manager = ObsProcessManager::new(fake);
        let mut child = Command::new("/bin/sh")
            .args(["-c", "read value"])
            .stdin(Stdio::piped())
            .spawn()
            .expect("spawn test child");
        let stdin = child.stdin.take().expect("test child stdin");
        let pid = child.id();
        *manager.owned.lock() = Some(OwnedObsProcess {
            pid,
            child: Some(child),
        });

        assert_eq!(manager.owned_pid(), Some(pid));
        drop(stdin);
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while manager.owned_pid().is_some() && std::time::Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        assert_eq!(manager.owned_pid(), None);
    }

    #[cfg(unix)]
    #[test]
    fn dropping_process_manager_does_not_terminate_owned_process() {
        let fake = Arc::new(FakeWindowControl::default());
        let manager = ObsProcessManager::new(fake);
        let mut child = Command::new("/bin/sh")
            .args(["-c", "read value"])
            .stdin(Stdio::piped())
            .spawn()
            .expect("spawn test child");
        let stdin = child.stdin.take().expect("test child stdin");
        let pid = child.id();
        *manager.owned.lock() = Some(OwnedObsProcess {
            pid,
            child: Some(child),
        });

        drop(manager);
        assert!(process_is_running(pid));
        drop(stdin);
    }

    #[cfg(unix)]
    #[test]
    fn shutdown_owned_terminates_only_the_owned_child_once() {
        let fake = Arc::new(FakeWindowControl::default());
        let manager = ObsProcessManager::new(fake);
        let child = Command::new("/bin/sh")
            .args(["-c", "read value"])
            .stdin(Stdio::piped())
            .spawn()
            .expect("spawn owned test child");
        let pid = manager.adopt_child_for_test(child);

        manager.shutdown_owned().expect("shutdown owned child");
        assert!(!process_is_running(pid));
        assert_eq!(manager.owned_pid(), None);

        manager
            .shutdown_owned()
            .expect("second shutdown is idempotent");
    }

    #[cfg(unix)]
    #[test]
    fn shutdown_owned_does_not_terminate_an_unowned_process() {
        let fake = Arc::new(FakeWindowControl::default());
        let manager = ObsProcessManager::new(fake);
        let mut child = Command::new("/bin/sh")
            .args(["-c", "read value"])
            .stdin(Stdio::piped())
            .spawn()
            .expect("spawn unowned test child");
        let pid = child.id();

        manager.shutdown_owned().expect("nothing to shut down");
        assert!(process_is_running(pid));

        child.kill().expect("cleanup unowned test child");
        let _ = child.wait();
    }

    #[test]
    fn executable_detection_does_not_accept_similar_names() {
        assert!(executable_is_obs(Path::new(
            "/Applications/OBS.app/Contents/MacOS/OBS"
        )));
        assert!(executable_is_obs(Path::new("C:/OBS/obs64.exe")));
        assert!(!executable_is_obs(Path::new("/tmp/obs-helper")));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_application_bundle_is_derived_from_the_executable() {
        assert_eq!(
            macos_application_bundle(Path::new("/Applications/OBS.app/Contents/MacOS/OBS")),
            Some(Path::new("/Applications/OBS.app"))
        );
    }

    #[test]
    fn background_launch_uses_the_platform_window_policy() {
        #[cfg(target_os = "macos")]
        assert_eq!(
            launch_arguments(Some("配信"), Some("待機"), true),
            ["--collection", "配信", "--scene", "待機"]
        );

        #[cfg(not(target_os = "macos"))]
        assert_eq!(
            launch_arguments(Some("配信"), Some("待機"), true),
            [
                "--minimize-to-tray",
                "--collection",
                "配信",
                "--scene",
                "待機"
            ]
        );
    }

    #[test]
    fn explicit_show_launch_does_not_start_minimized() {
        assert_eq!(launch_arguments(None, None, false), Vec::<String>::new());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn graceful_shutdown_targets_only_the_owned_obs_pid() {
        let script = macos_terminate_script(4242);
        assert!(script.contains("runningApplicationWithProcessIdentifier(4242)"));
        assert!(script.contains("app.terminate;"));
    }

    #[cfg(unix)]
    #[test]
    fn owned_pid_tracks_a_launch_services_process_without_a_child_handle() {
        let fake = Arc::new(FakeWindowControl::default());
        let manager = ObsProcessManager::new(fake);
        let mut child = Command::new("/bin/sh")
            .args(["-c", "read value"])
            .stdin(Stdio::piped())
            .spawn()
            .expect("spawn test child");
        let pid = child.id();
        *manager.owned.lock() = Some(OwnedObsProcess { pid, child: None });

        assert_eq!(manager.owned_pid(), Some(pid));
        let stdin = child.stdin.take().expect("test child stdin");
        drop(stdin);
        child.wait().expect("reap test child");
        assert_eq!(manager.owned_pid(), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn shutdown_owned_handles_a_launch_services_process_without_a_child_handle() {
        let fake = Arc::new(FakeWindowControl::default());
        let manager = ObsProcessManager::new(fake);
        let mut child = Command::new("/bin/sleep")
            .arg("30")
            .spawn()
            .expect("spawn test child");
        let pid = child.id();
        *manager.owned.lock() = Some(OwnedObsProcess { pid, child: None });

        manager.shutdown_owned().expect("shutdown owned process");
        child.wait().expect("reap test child");
        assert!(!process_is_running(pid));
        assert_eq!(manager.owned_pid(), None);
    }
}
