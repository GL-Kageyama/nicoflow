use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use super::error::StudioError;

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
    let script = format!(
        r##"$code=@'
using System;
using System.Text;
using System.Runtime.InteropServices;
public class ObsWindowAttention {{
  public delegate bool EnumProc(IntPtr hWnd, IntPtr lParam);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr extra);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hWnd);
  [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr hWnd, uint command);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr hWnd, StringBuilder text, int count);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr hWnd, StringBuilder text, int count);
  public static string Inspect(uint target) {{
    int visible = 0;
    bool suspected = false;
    EnumWindows((h, l) => {{
      uint pid; GetWindowThreadProcessId(h, out pid);
      if (pid != target || !IsWindowVisible(h)) return true;
      visible += 1;
      if (GetWindow(h, 4) != IntPtr.Zero) suspected = true;
      var title = new StringBuilder(512); GetWindowText(h, title, title.Capacity);
      var windowClass = new StringBuilder(256); GetClassName(h, windowClass, windowClass.Capacity);
      if (windowClass.ToString() == "#32770") suspected = true;
      if (title.Length > 0 && title.ToString().IndexOf("OBS", StringComparison.OrdinalIgnoreCase) < 0) suspected = true;
      return true;
    }}, IntPtr.Zero);
    return (visible > 1 || suspected) ? "attention" : "clear";
  }}
}}
'@; Add-Type $code; [ObsWindowAttention]::Inspect({pid})"##
    );
    let Some(output) = run_probe(
        Command::new("powershell.exe").args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ]),
        Duration::from_millis(1800),
    ) else {
        return WindowAttentionState::Unknown;
    };
    if !output.status.success() {
        return WindowAttentionState::Unknown;
    }
    parse_attention_output(&String::from_utf8_lossy(&output.stdout))
}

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
    let show_window = if minimize { "6" } else { "9" };
    let script = format!(
        r#"$code=@'
using System;
using System.Runtime.InteropServices;
public class ObsWindow {{
  public delegate bool EnumProc(IntPtr hWnd, IntPtr lParam);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr extra);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint pid);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr hWnd, int command);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr hWnd);
  public static void Apply(uint target, int command) {{
    EnumWindows((h, l) => {{ uint pid; GetWindowThreadProcessId(h, out pid); if (pid == target) {{ ShowWindow(h, command); SetForegroundWindow(h); }} return true; }}, IntPtr.Zero);
  }}
}}
'@; Add-Type $code; [ObsWindow]::Apply({pid}, {show_window})"#
    );
    let output = Command::new("powershell.exe")
        .args([
            "-NoProfile",
            "-NonInteractive",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            &script,
        ])
        .output()
        .map_err(|_| StudioError::WindowUnsupported)?;
    if output.status.success() {
        Ok(())
    } else {
        Err(StudioError::WindowUnsupported)
    }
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
