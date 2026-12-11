#[cfg(target_os = "macos")]
use std::process::{Command, Stdio};
#[cfg(target_os = "macos")]
use std::time::{Duration, Instant};

use super::error::StudioError;

#[cfg(target_os = "windows")]
use windows::core::BOOL;
#[cfg(target_os = "windows")]
use windows::Win32::Foundation::{HWND, LPARAM};
#[cfg(target_os = "windows")]
use windows::Win32::System::Threading::AttachThreadInput;
#[cfg(target_os = "windows")]
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, BringWindowToTop, EnumWindows, GetClassNameW, GetForegroundWindow,
    GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible, SetForegroundWindow, SetWindowPos,
    ShowWindowAsync, SwitchToThisWindow, ASFW_ANY, HWND_NOTOPMOST, HWND_TOPMOST, SHOW_WINDOW_CMD,
    SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_MINIMIZE, SW_RESTORE,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum WindowAttentionState {
    #[default]
    Unknown,
    Clear,
    SuspectedModal,
}

pub trait ObsWindowControl: Send + Sync {
    fn attention_state(&self, pid: u32) -> WindowAttentionState;
    fn minimize(&self, pid: u32) -> Result<(), StudioError>;
    fn activate(&self, pid: u32) -> Result<(), StudioError>;
}

#[derive(Debug, Default)]
pub struct NativeObsWindowControl;

impl ObsWindowControl for NativeObsWindowControl {
    fn attention_state(&self, pid: u32) -> WindowAttentionState {
        attention_state_impl(pid)
    }

    fn minimize(&self, pid: u32) -> Result<(), StudioError> {
        minimize_impl(pid)
    }

    fn activate(&self, pid: u32) -> Result<(), StudioError> {
        activate_impl(pid)
    }
}

#[cfg(target_os = "macos")]
fn attention_state_impl(pid: u32) -> WindowAttentionState {
    let script = format!(
        r#"ObjC.import('CoreGraphics');
var options = $.kCGWindowListOptionOnScreenOnly | $.kCGWindowListExcludeDesktopElements;
var windows = ObjC.unwrap($.CGWindowListCopyWindowInfo(options, $.kCGNullWindowID)) || [];
var visible = 0;
var unnamed = 0;
var suspected = false;
for (var i = 0; i < windows.length; i++) {{
  var window = windows[i];
  if (Number(ObjC.unwrap(window.kCGWindowOwnerPID)) !== {pid}) continue;
  if (Number(ObjC.unwrap(window.kCGWindowLayer)) !== 0) continue;
  visible += 1;
  var name = String(ObjC.unwrap(window.kCGWindowName) || '');
  if (!name) unnamed += 1;
  if (name && !/obs/i.test(name)) suspected = true;
}}
var result = 'clear';
if (visible > 1 || suspected) result = 'attention';
else if (visible > 0 && unnamed > 0) result = 'unknown';
result;
"#
    );
    let Some(output) = run_probe(
        Command::new("/usr/bin/osascript").args(["-l", "JavaScript", "-e", &script]),
        Duration::from_millis(1200),
    ) else {
        return WindowAttentionState::Unknown;
    };
    if !output.status.success() {
        return WindowAttentionState::Unknown;
    }
    parse_attention_output(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(target_os = "windows")]
fn attention_state_impl(pid: u32) -> WindowAttentionState {
    let mut scan = WindowsAttentionScan {
        pid,
        visible_windows: 0,
        suspected_modal: false,
    };
    let result = unsafe {
        EnumWindows(
            Some(scan_windows_attention),
            LPARAM((&mut scan as *mut WindowsAttentionScan) as isize),
        )
    };
    if result.is_err() {
        return WindowAttentionState::Unknown;
    }
    if scan.visible_windows == 0 {
        WindowAttentionState::Unknown
    } else if scan.suspected_modal {
        WindowAttentionState::SuspectedModal
    } else {
        WindowAttentionState::Clear
    }
}

#[cfg(target_os = "windows")]
struct WindowsAttentionScan {
    pid: u32,
    visible_windows: u32,
    suspected_modal: bool,
}

#[cfg(target_os = "windows")]
unsafe extern "system" fn scan_windows_attention(window: HWND, lparam: LPARAM) -> BOOL {
    let scan = unsafe { &mut *(lparam.0 as *mut WindowsAttentionScan) };
    let mut window_pid = 0;
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut window_pid));
    }
    if window_pid != scan.pid || !unsafe { IsWindowVisible(window) }.as_bool() {
        return BOOL(1);
    }

    let class_name = windows_text(window, GetClassNameW);
    let title = windows_text(window, GetWindowTextW);
    if is_obs_helper_window(&class_name, &title) {
        return BOOL(1);
    }
    let titled_qt_window = class_name.starts_with("Qt") && !title.is_empty();
    let normalized_title = title.to_ascii_lowercase();
    if titled_qt_window && normalized_title.starts_with("obs ") {
        scan.visible_windows += 1;
    } else if class_name == "#32770"
        || (titled_qt_window
            && [
                "error",
                "update",
                "permission",
                "warning",
                "wizard",
                "エラー",
                "更新",
                "権限",
                "警告",
                "自動構成",
                "設定",
            ]
            .iter()
            .any(|keyword| normalized_title.contains(keyword)))
    {
        scan.suspected_modal = true;
    }
    BOOL(1)
}

#[cfg(target_os = "macos")]
fn run_probe(command: &mut Command, timeout: Duration) -> Option<std::process::Output> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = command.spawn().ok()?;
    let deadline = Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return child.wait_with_output().ok(),
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(20));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

#[cfg(any(target_os = "macos", test))]
fn parse_attention_output(output: &str) -> WindowAttentionState {
    match output.trim().to_ascii_lowercase().as_str() {
        "attention" => WindowAttentionState::SuspectedModal,
        "clear" => WindowAttentionState::Clear,
        _ => WindowAttentionState::Unknown,
    }
}

#[cfg(target_os = "macos")]
fn activate_impl(pid: u32) -> Result<(), StudioError> {
    let activate_script = macos_activate_script(pid);
    run_osascript(&["-l", "JavaScript", "-e", &activate_script])
}

#[cfg(target_os = "macos")]
fn macos_activate_script(pid: u32) -> String {
    format!(
        "ObjC.import('AppKit'); var app = $.NSRunningApplication.runningApplicationWithProcessIdentifier({pid}); if (!app || app.isNil()) throw new Error('OBS process is not running'); app.unhide; app.activateWithOptions(3);"
    )
}

#[cfg(target_os = "macos")]
fn minimize_impl(pid: u32) -> Result<(), StudioError> {
    let script = macos_hide_script(pid);
    run_osascript(&["-l", "JavaScript", "-e", &script])
}

#[cfg(target_os = "macos")]
fn macos_hide_script(pid: u32) -> String {
    format!(
        "ObjC.import('AppKit'); var app = $.NSRunningApplication.runningApplicationWithProcessIdentifier({pid}); if (!app || app.isNil()) throw new Error('OBS process is not running'); app.hide;"
    )
}

#[cfg(target_os = "macos")]
fn run_osascript(arguments: &[&str]) -> Result<(), StudioError> {
    let output = Command::new("/usr/bin/osascript")
        .args(arguments)
        .output()
        .map_err(|_| StudioError::WindowUnsupported)?;
    if output.status.success() {
        Ok(())
    } else {
        tracing::info!("OBS window operation was unavailable");
        Err(StudioError::WindowUnsupported)
    }
}

#[cfg(target_os = "windows")]
fn activate_impl(pid: u32) -> Result<(), StudioError> {
    run_windows_window_script(pid, false)
}

#[cfg(target_os = "windows")]
fn minimize_impl(pid: u32) -> Result<(), StudioError> {
    run_windows_window_script(pid, true)
}

#[cfg(target_os = "windows")]
fn run_windows_window_script(pid: u32, minimize: bool) -> Result<(), StudioError> {
    let mut action = WindowsWindowAction {
        pid,
        command: if minimize { SW_MINIMIZE } else { SW_RESTORE },
        apply_foreground: !minimize,
        affected_windows: 0,
    };
    let result = unsafe {
        EnumWindows(
            Some(apply_window_action),
            LPARAM((&mut action as *mut WindowsWindowAction) as isize),
        )
    };
    if result.is_ok() && action.affected_windows > 0 {
        Ok(())
    } else {
        Err(StudioError::WindowUnsupported)
    }
}

#[cfg(target_os = "windows")]
struct WindowsWindowAction {
    pid: u32,
    command: SHOW_WINDOW_CMD,
    apply_foreground: bool,
    affected_windows: u32,
}

#[cfg(target_os = "windows")]
unsafe extern "system" fn apply_window_action(window: HWND, lparam: LPARAM) -> BOOL {
    let action = unsafe { &mut *(lparam.0 as *mut WindowsWindowAction) };
    let mut window_pid = 0;
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut window_pid));
    }
    let class_name = windows_text(window, GetClassNameW);
    let title = windows_text(window, GetWindowTextW);
    if window_pid != action.pid
        || is_obs_helper_window(&class_name, &title)
        || !title.to_ascii_lowercase().starts_with("obs ")
    {
        return BOOL(1);
    }
    unsafe {
        let _ = ShowWindowAsync(window, action.command);
        if action.apply_foreground {
            let _ = AllowSetForegroundWindow(ASFW_ANY);
            let mut target_pid = 0;
            let target_thread = GetWindowThreadProcessId(window, Some(&mut target_pid));
            let foreground = GetForegroundWindow();
            let mut foreground_pid = 0;
            let foreground_thread = GetWindowThreadProcessId(foreground, Some(&mut foreground_pid));
            let attached = target_thread != 0
                && foreground_thread != 0
                && target_thread != foreground_thread
                && AttachThreadInput(foreground_thread, target_thread, true).as_bool();
            let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW;
            let _ = SetWindowPos(window, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
            let _ = SetWindowPos(window, Some(HWND_NOTOPMOST), 0, 0, 0, 0, flags);
            let _ = BringWindowToTop(window);
            let _ = SetForegroundWindow(window);
            SwitchToThisWindow(window, true);
            if attached {
                let _ = AttachThreadInput(foreground_thread, target_thread, false);
            }
        }
    }
    action.affected_windows += 1;
    BOOL(1)
}

#[cfg(target_os = "windows")]
fn windows_text(window: HWND, read: unsafe fn(HWND, &mut [u16]) -> i32) -> String {
    let mut buffer = [0u16; 512];
    let length = unsafe { read(window, &mut buffer) };
    if length <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buffer[..length as usize])
}

#[cfg(any(target_os = "windows", test))]
fn is_obs_helper_window(class_name: &str, title: &str) -> bool {
    title.is_empty()
        || title == "NicoFlow"
        || (class_name.starts_with("Qt") && title.starts_with("_q_titlebar"))
        || title.starts_with("GDI+ Window")
        || title.starts_with("QTrayIconMessageWindow")
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn attention_state_impl(_pid: u32) -> WindowAttentionState {
    WindowAttentionState::Unknown
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn activate_impl(_pid: u32) -> Result<(), StudioError> {
    Err(StudioError::WindowUnsupported)
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
fn minimize_impl(_pid: u32) -> Result<(), StudioError> {
    Err(StudioError::WindowUnsupported)
}

#[cfg(test)]
pub mod fake {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Mutex;
    use std::time::Duration;

    use super::*;

    #[derive(Default)]
    pub struct FakeWindowControl {
        pub minimized: Mutex<Vec<u32>>,
        pub activated: Mutex<Vec<u32>>,
        pub attention: Mutex<WindowAttentionState>,
        pub attention_probes: AtomicUsize,
        pub attention_delay: Mutex<Duration>,
        pub fail_minimize: bool,
    }

    impl FakeWindowControl {
        pub fn set_attention(&self, attention: WindowAttentionState) {
            *self.attention.lock().expect("attention") = attention;
        }

        pub fn set_attention_delay(&self, delay: Duration) {
            *self.attention_delay.lock().expect("attention delay") = delay;
        }

        pub fn attention_probe_count(&self) -> usize {
            self.attention_probes.load(Ordering::Acquire)
        }
    }

    impl ObsWindowControl for FakeWindowControl {
        fn attention_state(&self, _pid: u32) -> WindowAttentionState {
            self.attention_probes.fetch_add(1, Ordering::AcqRel);
            std::thread::sleep(*self.attention_delay.lock().expect("attention delay"));
            *self.attention.lock().expect("attention")
        }

        fn minimize(&self, pid: u32) -> Result<(), StudioError> {
            if self.fail_minimize {
                return Err(StudioError::WindowUnsupported);
            }
            self.minimized.lock().expect("minimized").push(pid);
            Ok(())
        }

        fn activate(&self, pid: u32) -> Result<(), StudioError> {
            self.activated.lock().expect("activated").push(pid);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn obs_qt_helper_titlebars_are_not_treated_as_modals() {
        assert!(is_obs_helper_window("Qt652_QWindow", "_q_titlebar"));
        assert!(is_obs_helper_window(
            "Qt652_QWindow",
            "GDI+ Window (obs64.exe)"
        ));
        assert!(is_obs_helper_window(
            "Qt652_QWindow",
            "QTrayIconMessageWindow"
        ));
        assert!(is_obs_helper_window("Qt652_QWindow", "NicoFlow"));
        assert!(!is_obs_helper_window(
            "Qt652_QWindow",
            "OBS 30.2.3 - ポータブルモード"
        ));
    }

    #[test]
    fn attention_probe_output_is_strict() {
        assert_eq!(
            parse_attention_output("attention\n"),
            WindowAttentionState::SuspectedModal
        );
        assert_eq!(
            parse_attention_output("CLEAR\n"),
            WindowAttentionState::Clear
        );
        assert_eq!(
            parse_attention_output("unknown\n"),
            WindowAttentionState::Unknown
        );
        assert_eq!(
            parse_attention_output("unexpected"),
            WindowAttentionState::Unknown
        );
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_hide_and_activation_target_the_owned_process() {
        let pid = 4242;
        let activate_script = macos_activate_script(pid);
        let hide_script = macos_hide_script(pid);

        assert!(activate_script.contains("app.unhide;"));
        assert!(activate_script.contains("activateWithOptions(3)"));
        assert!(hide_script.contains("runningApplicationWithProcessIdentifier(4242)"));
        assert!(hide_script.contains("app.hide;"));
    }
}
