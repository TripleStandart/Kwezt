//! Reminders on a computer: shows due reminders as desktop notifications, once per device, and
//! turns the small background watcher (`kwezt remind --watch`) on or off at login.
//!
//! The app and the `kwezt` command both use this, and both record what they showed in
//! `reminders_sent.json` (this device only), so a reminder never pops up twice.

use crate::items::{self, Reminder, Task};
use chrono::{Duration, Local, NaiveDateTime};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

fn sent_path(dir: &Path) -> PathBuf {
    dir.join("reminders_sent.json")
}

pub fn load_sent(dir: &Path) -> HashSet<String> {
    std::fs::read_to_string(sent_path(dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

pub fn save_sent(dir: &Path, sent: &HashSet<String>) {
    // Keep the file small: keys carry no date, so cap the count.
    let mut v: Vec<&String> = sent.iter().collect();
    v.sort();
    if v.len() > 2000 {
        v.drain(..v.len() - 2000);
    }
    if let Ok(text) = serde_json::to_string(&v) {
        let _ = std::fs::write(sent_path(dir), text);
    }
}

/// Shows a desktop notification. Linux: notify-send. Windows: a PowerShell toast.
pub fn notify(title: &str, body: &str) -> bool {
    if std::env::var_os("KWEZT_NO_NOTIFY").is_some() {
        return false;
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        let esc = |s: &str| s.replace('\'', "''");
        let script = format!(
            "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null;\
             $x = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02);\
             $t = $x.GetElementsByTagName('text'); $t.Item(0).InnerText = '{}'; $t.Item(1).InnerText = '{}';\
             [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Kwezt').Show([Windows.UI.Notifications.ToastNotification]::new($x))",
            esc(title),
            esc(body)
        );
        // CREATE_NO_WINDOW: no console window flashes up.
        return std::process::Command::new("powershell")
            .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
            .creation_flags(0x0800_0000)
            .status()
            .is_ok_and(|s| s.success());
    }
    #[cfg(target_os = "android")]
    {
        let _ = (title, body);
        return false;
    }
    #[cfg(not(any(target_os = "windows", target_os = "android")))]
    {
        std::process::Command::new("notify-send")
            .args(["--app-name=Kwezt", "--icon=appointment-soon", title, body])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }
}

pub fn now_local() -> NaiveDateTime {
    Local::now().naive_local()
}

/// The text under a reminder's title, e.g. "Due now" or "Due at 14:00".
pub fn body(r: &Reminder, now: NaiveDateTime) -> String {
    if r.due.date() != now.date() {
        format!("Due {}", r.due.format("%a %d %b %H:%M"))
    } else if r.minutes_before == 0 {
        "Due now".into()
    } else {
        format!("Due at {}", r.due.format("%H:%M"))
    }
}

/// Reminders due now that this device has not shown yet. Marks them as shown. `notify_os`
/// also shows each as a desktop notification.
pub fn fire_due(list: &[Task], dir: &Path, notify_os: bool) -> Vec<(Reminder, String)> {
    let now = now_local();
    let mut sent = load_sent(dir);
    let due = items::due_reminders(list, now, Duration::hours(12), &sent);
    let mut out = Vec::new();
    for r in due {
        let b = body(&r, now);
        if notify_os {
            notify(&r.title, &b);
        }
        sent.insert(r.key.clone());
        out.push((r, b));
    }
    if !out.is_empty() {
        save_sent(dir, &sent);
    }
    out
}

/// The process id of a running background watcher for this data folder, if any.
pub fn watcher_pid(dir: &Path) -> Option<u32> {
    let pid = std::fs::read_to_string(dir.join("reminders.pid")).ok()?.trim().parse::<u32>().ok()?;
    if pid_alive(pid) {
        Some(pid)
    } else {
        None
    }
}

pub fn pid_alive(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .creation_flags(0x0800_0000)
            .output()
            .map(|o| String::from_utf8_lossy(&o.stdout).contains(&pid.to_string()))
            .unwrap_or(false)
    }
    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = pid;
        false
    }
}

const AUTOSTART: &str = "kwezt-reminders.desktop";

fn autostart_file() -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        dirs::config_dir().map(|c| c.join("Microsoft\\Windows\\Start Menu\\Programs\\Startup\\kwezt-reminders.vbs"))
    }
    #[cfg(not(target_os = "windows"))]
    {
        dirs::config_dir().map(|c| c.join("autostart").join(AUTOSTART))
    }
}

/// True when the watcher starts at login.
pub fn installed() -> bool {
    autostart_file().is_some_and(|f| f.exists())
}

/// Starts `exe remind --watch` now and at every login. `exe` is the `kwezt` command.
pub fn install(exe: &Path, data_dir: Option<&Path>) -> Result<(), String> {
    let io = |e: std::io::Error| e.to_string();
    let file = autostart_file().ok_or("no folder for programs that start at login")?;
    std::fs::create_dir_all(file.parent().unwrap()).map_err(io)?;
    #[cfg(target_os = "windows")]
    {
        let env = data_dir.map(|d| format!("CreateObject(\"WScript.Shell\").Environment(\"PROCESS\")(\"KWEZT_DATA_DIR\") = \"{}\"\r\n", d.display())).unwrap_or_default();
        std::fs::write(&file, format!("{env}CreateObject(\"WScript.Shell\").Run \"\"\"{}\"\" remind --watch\", 0, False\r\n", exe.display())).map_err(io)?;
        std::process::Command::new("wscript").arg(&file).spawn().map_err(io)?;
    }
    #[cfg(not(target_os = "windows"))]
    {
        let env = data_dir.map(|d| format!("env KWEZT_DATA_DIR=\"{}\" ", d.display())).unwrap_or_default();
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=Kwezt reminders\nComment=Shows Kwezt task reminders as notifications\nExec={env}\"{}\" remind --watch\nNoDisplay=true\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
            exe.display()
        );
        std::fs::write(&file, entry).map_err(io)?;
        let mut cmd = std::process::Command::new(exe);
        if let Some(d) = data_dir {
            cmd.env("KWEZT_DATA_DIR", d);
        }
        cmd.args(["remind", "--watch"])
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map_err(io)?;
    }
    Ok(())
}

/// Stops the watcher and removes it from login.
pub fn uninstall(dir: &Path) {
    if let Some(f) = autostart_file() {
        let _ = std::fs::remove_file(f);
    }
    let pidfile = dir.join("reminders.pid");
    if let Some(pid) = std::fs::read_to_string(&pidfile).ok().and_then(|p| p.trim().parse::<u32>().ok()) {
        #[cfg(unix)]
        let _ = std::process::Command::new("kill").arg(pid.to_string()).status();
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new("taskkill").args(["/PID", &pid.to_string(), "/F"]).creation_flags(0x0800_0000).status();
        }
    }
    let _ = std::fs::remove_file(pidfile);
}
