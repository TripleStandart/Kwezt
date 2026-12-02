//! `kwezt` commands for built-in tasks, calendar views, reminders, timers and pomodoro.
//! Included by `src/bin/kwezt.rs` (it is not part of the library).

use chrono::{Datelike, Duration, Local, NaiveDate, NaiveDateTime, TimeZone};
use kwezt_core::capture;
use kwezt_core::grading::Tables;
use kwezt_core::items::{self, Task};
use kwezt_core::ledger::{now_ms, Event, EventKind, Ledger};
use std::collections::HashSet;
use std::io::Write;
use std::path::Path;

pub const HELP: &str = "\
Your own tasks (fully editable; syntax as above, plus):
  @fri @18:30   due day and time (today, tomorrow, mon..sun, 12-24, 2026-12-24, +3d, +2w)
  *weekly       repeat: daily, weekly, monthly, yearly, weekdays, 2d, 3w, mon,thu, after-1w
  ^30m ^1d      reminders before the due time (^0 = at the time; no time = 9:00)

  add \"<task>\"             Add a task, e.g. kwezt add \"Dentist @fri @14:00 ^1h #medium\"
  list                     Open tasks: overdue, today, upcoming, no date
  today | week | month     Calendar views (week +1 = next week, month 2027-01)
  done \"<task>\"            Finish one of your tasks (or log an ad-hoc one)
  edit \"<task>\" \"<changes>\" Change a task, e.g. kwezt edit dentist \"@mon ^2h\"
  delete \"<task>\"          Remove a task
  remind                   Show reminders that are due now
  remind install           Desktop notifications for reminders, from now on and after each login
  remind uninstall         Stop desktop reminder notifications
  timer start [\"<task>\"]   Start a timer;  timer stop;  timer status
  pomodoro [\"<task>\"] [focus break rounds]  Focus timer, default 25 5 4 (Ctrl+C stops)
";

/// Local wall-clock now.
pub fn now_local() -> NaiveDateTime {
    Local::now().naive_local()
}

/// Today's Kwezt day (days start at 04:00).
pub fn kwezt_today() -> NaiveDate {
    (now_local() - Duration::hours(4)).date()
}

fn local_day_of(ms: i64) -> NaiveDate {
    Local.timestamp_millis_opt(ms).single().map(|t| (t.naive_local() - Duration::hours(4)).date()).unwrap_or_else(kwezt_today)
}

fn io(e: std::io::Error) -> String {
    e.to_string()
}

fn joined(args: &[String]) -> Result<String, String> {
    let line = args.join(" ");
    if line.trim().is_empty() {
        Err("type the task after the command, e.g. kwezt add \"Dentist @fri @14:00 ^1h\"".into())
    } else {
        Ok(line)
    }
}

/// Records misses for built-in tasks whose day has passed, and returns the task list.
pub fn load(ledger: &Ledger, device: &str, tables: &Tables, report: bool) -> Result<Vec<Task>, String> {
    let events = ledger.events().map_err(io)?;
    let list = items::tasks(&events);
    let misses = items::settle(&list, &events, device, kwezt_today(), now_ms(), local_day_of, tables);
    if misses.is_empty() {
        return Ok(list);
    }
    for e in &misses {
        ledger.append(e).map_err(io)?;
        if report {
            if let EventKind::TaskMissed { title, debt, .. } = &e.kind {
                let day = e.id.rsplit(':').next().unwrap_or("");
                let day = if day == "once" { String::new() } else { format!(" ({day})") };
                if *debt > 0 {
                    println!("Missed: {title}{day}  +{debt} Debt");
                } else {
                    println!("Missed: {title}{day}  no Debt (untagged)");
                }
            }
        }
    }
    Ok(items::tasks(&ledger.events().map_err(io)?))
}

fn fmt_day(d: NaiveDate) -> String {
    d.format("%a %d %b").to_string()
}

fn describe_when(t: &Task) -> String {
    let mut parts = Vec::new();
    if let Some(d) = t.due_day {
        let time = t.due_time.map(|x| format!(" {}", x.format("%H:%M"))).unwrap_or_default();
        parts.push(format!("{}{time}", fmt_day(d)));
    }
    if let Some(r) = &t.repeat {
        let unit = format!("{:?}", r.unit).to_lowercase();
        let every = if r.n == 1 { format!("every {unit}") } else { format!("every {} {unit}s", r.n) };
        let on = if r.on.is_empty() { String::new() } else { format!(" on {}", r.on.join(",")) };
        let after = if r.after_done { " after done" } else { "" };
        parts.push(format!("{every}{on}{after}"));
    }
    if !t.reminders.is_empty() {
        let r: Vec<String> = t
            .reminders
            .iter()
            .map(|m| match m {
                0 => "at the time".into(),
                m if m % 1440 == 0 => format!("{}d before", m / 1440),
                m if m % 60 == 0 => format!("{}h before", m / 60),
                m => format!("{m}m before"),
            })
            .collect();
        parts.push(format!("reminder {}", r.join(", ")));
    }
    if parts.is_empty() {
        "no date".into()
    } else {
        parts.join(", ")
    }
}

fn worth(t: &Task, tables: &Tables) -> String {
    use kwezt_core::grading::{grade, Outcome};
    match (grade(&t.to_item(), Outcome::Done, tables), grade(&t.to_item(), Outcome::Missed, tables)) {
        (Ok(d), Ok(m)) if m.punishable => format!("[{}] +{} / -{}", d.grade, d.favor, m.debt),
        (Ok(d), _) => format!("[{}] +{}", d.grade, d.favor),
        _ => String::new(),
    }
}

pub fn add(rest: &[String], ledger: &Ledger, device: &str, tables: &Tables) -> Result<(), String> {
    let line = joined(rest)?;
    let c = capture::parse(&line);
    if c.title.is_empty() {
        return Err("the task needs a name, e.g. kwezt add \"Water plants @tomorrow\"".into());
    }
    let (fields, unclear) = items::fields_from(&c, kwezt_today());
    let e = items::new_task_event(device, fields);
    ledger.append(&e).map_err(io)?;
    let list = items::tasks(&ledger.events().map_err(io)?);
    let EventKind::ItemSet { item, .. } = &e.kind else { unreachable!() };
    let t = list.iter().find(|t| &t.id == item).ok_or("task not saved")?;
    println!("Added: {}  ({})  {}  id {}", t.title, describe_when(t), worth(t, tables), t.short_id());
    if !unclear.is_empty() {
        println!("Not understood, left out: {}", unclear.join(" "));
    }
    Ok(())
}

pub fn edit(rest: &[String], ledger: &Ledger, device: &str, tables: &Tables) -> Result<(), String> {
    let (needle, changes) = match rest {
        [n, c @ ..] if !c.is_empty() => (n.clone(), c.join(" ")),
        _ => return Err("use kwezt edit \"<task>\" \"<changes>\", e.g. kwezt edit dentist \"@mon @15:00\"".into()),
    };
    let list = load(ledger, device, tables, false)?;
    let t = items::find(&list, &needle)?;
    let c = capture::parse(&changes);
    let (mut fields, unclear) = items::fields_from(&c, kwezt_today());
    // Words like "nodate", "norepeat" and "noremind" clear a field.
    for word in changes.split_whitespace() {
        match word {
            "nodate" => {
                fields.insert("due_day".into(), serde_json::Value::Null);
                fields.insert("due_time".into(), serde_json::Value::Null);
                fields.insert("repeat".into(), serde_json::Value::Null);
            }
            "notime" => {
                fields.insert("due_time".into(), serde_json::Value::Null);
            }
            "norepeat" => {
                fields.insert("repeat".into(), serde_json::Value::Null);
            }
            "noremind" => {
                fields.insert("reminders".into(), serde_json::json!([]));
            }
            _ => {}
        }
    }
    // Clearing words are not part of a new title.
    if let Some(serde_json::Value::String(title)) = fields.get("title") {
        let kept: Vec<&str> = title.split_whitespace().filter(|w| !matches!(*w, "nodate" | "notime" | "norepeat" | "noremind")).collect();
        if kept.is_empty() {
            fields.remove("title");
        } else {
            fields.insert("title".into(), kept.join(" ").into());
        }
    }
    if fields.is_empty() {
        return Err("nothing to change. Type a new name or markers like @mon @15:00 ^1h #hard".into());
    }
    ledger.append(&items::edit_event(device, &t.id, fields)).map_err(io)?;
    let list = items::tasks(&ledger.events().map_err(io)?);
    let t = list.iter().find(|x| x.id == t.id).ok_or("task vanished")?;
    println!("Changed: {}  ({})  {}", t.title, describe_when(t), worth(t, tables));
    if !unclear.is_empty() {
        println!("Not understood, left out: {}", unclear.join(" "));
    }
    Ok(())
}

pub fn delete(rest: &[String], ledger: &Ledger, device: &str, tables: &Tables) -> Result<(), String> {
    let list = load(ledger, device, tables, false)?;
    let t = items::find(&list, &joined(rest)?)?;
    let mut f = serde_json::Map::new();
    f.insert("deleted".into(), true.into());
    ledger.append(&items::edit_event(device, &t.id, f)).map_err(io)?;
    println!("Deleted: {}. Favor and Debt it already earned stay.", t.title);
    Ok(())
}

/// `kwezt done "<x>"` for a stored task. Returns Ok(false) when nothing matches, so the caller
/// can fall back to an ad-hoc task.
pub fn done(line: &str, ledger: &Ledger, device: &str, tables: &Tables) -> Result<bool, String> {
    let list = load(ledger, device, tables, true)?;
    let Ok(t) = items::find(&list, line) else { return Ok(false) };
    let events = items::finish(t, device, now_ms(), kwezt_today(), tables)?;
    for e in &events {
        ledger.append(e).map_err(io)?;
        match &e.kind {
            EventKind::TaskDone { title, favor, .. } => println!("Quest complete: {title}  +{favor} Favor"),
            EventKind::DebtCleared { amount, .. } => println!("  finished late: half Favor, {amount} Debt cleared"),
            _ => {}
        }
    }
    if let Some((_, next)) = items::tasks(&ledger.events().map_err(io)?).iter().find(|x| x.id == t.id).and_then(|x| x.current(kwezt_today())) {
        if t.repeat.is_some() {
            println!("  next: {}", fmt_day(next));
        }
    }
    Ok(true)
}

pub fn list(ledger: &Ledger, device: &str, tables: &Tables) -> Result<(), String> {
    let list = load(ledger, device, tables, true)?;
    let today = kwezt_today();
    let mut overdue = Vec::new();
    let mut due_today = Vec::new();
    let mut upcoming = Vec::new();
    let mut undated = Vec::new();
    for t in list.iter().filter(|t| !t.deleted) {
        let late: Vec<&String> = t.missed.keys().filter(|k| !t.done.contains_key(*k)).collect();
        if !late.is_empty() {
            overdue.push((t, late.len()));
            continue;
        }
        match (t.due_day, t.current(today)) {
            (_, None) => {}
            (None, Some(_)) => undated.push(t),
            (Some(_), Some((_, d))) if d <= today => due_today.push(t),
            (Some(_), Some((_, d))) => upcoming.push((d, t)),
        }
    }
    upcoming.sort_by_key(|(d, t)| (*d, t.due_time));
    let line = |t: &Task| format!("  {}  {}  ({})  {}", t.short_id(), t.title, describe_when(t), worth(t, tables));
    let mut any = false;
    if !overdue.is_empty() {
        println!("Overdue (finish for half Favor and the Debt back):");
        for (t, n) in &overdue {
            println!("{}{}", line(t), if *n > 1 { format!("  x{n}") } else { String::new() });
        }
        any = true;
    }
    if !due_today.is_empty() {
        println!("Today:");
        due_today.iter().for_each(|t| println!("{}", line(t)));
        any = true;
    }
    if !upcoming.is_empty() {
        println!("Upcoming:");
        for (d, t) in upcoming.iter().take(20) {
            println!("  {}  {}  {}", fmt_day(*d), t.title, worth(t, tables));
        }
        any = true;
    }
    if !undated.is_empty() {
        println!("No date:");
        undated.iter().for_each(|t| println!("{}", line(t)));
        any = true;
    }
    if !any {
        println!("No open tasks. Add one: kwezt add \"Water plants @tomorrow #easy\"");
    }
    Ok(())
}

fn print_days(list: &[Task], from: NaiveDate, to: NaiveDate) {
    let entries = items::agenda(list, from, to);
    let today = kwezt_today();
    let mut d = from;
    while d <= to {
        let mark = if d == today { "  <- today" } else { "" };
        println!("{}{mark}", d.format("%a %d %b"));
        let mut empty = true;
        for e in entries.iter().filter(|e| e.day == d) {
            let time = e.time.map(|t| t.format("%H:%M").to_string()).unwrap_or_else(|| "     ".into());
            let state = if e.done {
                "[x]"
            } else if e.missed {
                "[!]"
            } else {
                "[ ]"
            };
            println!("  {time}  {state} {}{}", e.title, if e.repeating { "  (repeats)" } else { "" });
            empty = false;
        }
        if empty {
            println!("  -");
        }
        d += Duration::days(1);
    }
}

pub fn today(ledger: &Ledger, device: &str, tables: &Tables) -> Result<(), String> {
    let list = load(ledger, device, tables, true)?;
    let t = kwezt_today();
    print_days(&list, t, t);
    let undated = list.iter().filter(|x| !x.deleted && x.due_day.is_none() && !x.is_finished()).count();
    if undated > 0 {
        println!("(+{undated} task(s) with no date: kwezt list)");
    }
    Ok(())
}

pub fn week(rest: &[String], ledger: &Ledger, device: &str, tables: &Tables) -> Result<(), String> {
    let list = load(ledger, device, tables, true)?;
    let shift: i64 = rest.first().and_then(|s| s.trim_start_matches('+').parse().ok()).unwrap_or(0);
    let t = kwezt_today();
    let monday = t - Duration::days(t.weekday().num_days_from_monday() as i64) + Duration::weeks(shift);
    println!("Week {} ({} to {})\n", monday.iso_week().week(), monday.format("%d %b"), (monday + Duration::days(6)).format("%d %b %Y"));
    print_days(&list, monday, monday + Duration::days(6));
    Ok(())
}

pub fn month(rest: &[String], ledger: &Ledger, device: &str, tables: &Tables) -> Result<(), String> {
    let list = load(ledger, device, tables, true)?;
    let today = kwezt_today();
    let first = match rest.first() {
        Some(s) => NaiveDate::parse_from_str(&format!("{s}-01"), "%Y-%m-%d").map_err(|_| "give the month as YYYY-MM, e.g. kwezt month 2027-01")?,
        None => today.with_day(1).unwrap(),
    };
    let next = kwezt_core::habits::add_months(first, 1);
    let last = next - Duration::days(1);
    let entries = items::agenda(&list, first, last);
    println!("{}\n", first.format("%B %Y"));
    println!(" Mon  Tue  Wed  Thu  Fri  Sat  Sun");
    let mut line = "     ".repeat(first.weekday().num_days_from_monday() as usize);
    let mut d = first;
    while d <= last {
        let n = entries.iter().filter(|e| e.day == d && !e.done).count();
        let cell = match (d == today, n) {
            (true, _) => format!("[{:>2}]", d.day()),
            (false, 0) => format!(" {:>2} ", d.day()),
            (false, _) => format!(" {:>2}*", d.day()),
        };
        line.push_str(&cell);
        line.push(' ');
        if d.weekday().num_days_from_monday() == 6 {
            println!("{}", line.trim_end());
            line.clear();
        }
        d += Duration::days(1);
    }
    if !line.is_empty() {
        println!("{}", line.trim_end());
    }
    println!("\n[ ] = today, * = open tasks that day");
    let open: Vec<_> = entries.iter().filter(|e| !e.done && e.day >= today.min(last)).take(15).collect();
    if !open.is_empty() {
        println!();
        for e in open {
            let time = e.time.map(|t| format!(" {}", t.format("%H:%M"))).unwrap_or_default();
            println!("  {}{time}  {}", fmt_day(e.day), e.title);
        }
    }
    Ok(())
}

// ------------------------------------------------------------------ reminders

fn sent_path(dir: &Path) -> std::path::PathBuf {
    dir.join("reminders_sent.json")
}

fn load_sent(dir: &Path) -> HashSet<String> {
    std::fs::read_to_string(sent_path(dir)).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

fn save_sent(dir: &Path, sent: &HashSet<String>) {
    // Keep the file small: reminders older than the look-back can never fire again anyway,
    // but their keys carry no date, so cap the count instead.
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
        let esc = |s: &str| s.replace('\'', "''");
        let script = format!(
            "[Windows.UI.Notifications.ToastNotificationManager, Windows.UI.Notifications, ContentType = WindowsRuntime] > $null;\
             $x = [Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent([Windows.UI.Notifications.ToastTemplateType]::ToastText02);\
             $t = $x.GetElementsByTagName('text'); $t.Item(0).InnerText = '{}'; $t.Item(1).InnerText = '{}';\
             [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('Kwezt').Show([Windows.UI.Notifications.ToastNotification]::new($x))",
            esc(title),
            esc(body)
        );
        return std::process::Command::new("powershell").args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script]).status().is_ok_and(|s| s.success());
    }
    #[cfg(not(target_os = "windows"))]
    {
        std::process::Command::new("notify-send").args(["--app-name=Kwezt", "--icon=appointment-soon", title, body]).status().is_ok_and(|s| s.success())
    }
}

fn reminder_text(r: &items::Reminder) -> String {
    let when = if r.minutes_before == 0 { "now".to_string() } else { format!("at {}", r.due.format("%H:%M")) };
    if r.due.date() != now_local().date() {
        format!("Due {} {}", fmt_day(r.due.date()), r.due.format("%H:%M"))
    } else {
        format!("Due {when}")
    }
}

/// Fires due reminders once. Returns how many fired.
fn fire_due(ledger: &Ledger, dir: &Path, device: &str, tables: &Tables, print: bool) -> Result<usize, String> {
    let list = load(ledger, device, tables, false)?;
    let mut sent = load_sent(dir);
    let due = items::due_reminders(&list, now_local(), Duration::hours(12), &sent);
    for r in &due {
        let body = reminder_text(r);
        let shown = notify(&r.title, &body);
        if print {
            println!("Reminder: {}  ({body}){}", r.title, if shown { "" } else { "  [no desktop notification]" });
        }
        sent.insert(r.key.clone());
    }
    if !due.is_empty() {
        save_sent(dir, &sent);
    }
    Ok(due.len())
}

fn pid_alive(pid: u32) -> bool {
    #[cfg(target_os = "linux")]
    {
        Path::new(&format!("/proc/{pid}")).exists()
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = pid;
        false
    }
}

const AUTOSTART: &str = "kwezt-reminders.desktop";

pub fn remind(rest: &[String], ledger: &Ledger, dir: &Path, device: &str, tables: &Tables) -> Result<(), String> {
    match rest.first().map(String::as_str).unwrap_or("") {
        "" => {
            let n = fire_due(ledger, dir, device, tables, true)?;
            if n == 0 {
                println!("No reminders due right now.");
            }
            let list = items::tasks(&ledger.events().map_err(io)?);
            if let Some(r) = items::next_reminder(&list, now_local()) {
                println!("Next reminder: {} {}  {}", fmt_day(r.fire_at.date()), r.fire_at.format("%H:%M"), r.title);
            }
        }
        "--watch" => {
            // One watcher per data folder.
            let pidfile = dir.join("reminders.pid");
            if let Some(pid) = std::fs::read_to_string(&pidfile).ok().and_then(|p| p.trim().parse::<u32>().ok()) {
                if pid != std::process::id() && pid_alive(pid) {
                    println!("Reminders are already running (process {pid}).");
                    return Ok(());
                }
            }
            std::fs::write(&pidfile, std::process::id().to_string()).map_err(io)?;
            loop {
                if let Err(e) = fire_due(ledger, dir, device, tables, false) {
                    eprintln!("kwezt reminders: {e}");
                }
                // 20 s keeps reminders on time while using almost no CPU.
                std::thread::sleep(std::time::Duration::from_secs(20));
            }
        }
        "install" => {
            let exe = std::env::current_exe().map_err(io)?;
            #[cfg(target_os = "windows")]
            {
                let startup = dirs::config_dir().ok_or("no AppData folder")?.join("Microsoft\\Windows\\Start Menu\\Programs\\Startup");
                std::fs::create_dir_all(&startup).map_err(io)?;
                let vbs = startup.join("kwezt-reminders.vbs");
                std::fs::write(&vbs, format!("CreateObject(\"WScript.Shell\").Run \"\"\"{}\"\" remind --watch\", 0, False\r\n", exe.display())).map_err(io)?;
                std::process::Command::new("wscript").arg(&vbs).spawn().map_err(io)?;
                println!("Reminders are on. They start with Windows and run hidden. Turn off: kwezt remind uninstall");
            }
            #[cfg(not(target_os = "windows"))]
            {
                let autostart = dirs::config_dir().ok_or("no config folder")?.join("autostart");
                std::fs::create_dir_all(&autostart).map_err(io)?;
                let entry = format!(
                    "[Desktop Entry]\nType=Application\nName=Kwezt reminders\nComment=Shows Kwezt task reminders as notifications\nExec=\"{}\" remind --watch\nNoDisplay=true\nTerminal=false\nX-GNOME-Autostart-enabled=true\n",
                    exe.display()
                );
                std::fs::write(autostart.join(AUTOSTART), entry).map_err(io)?;
                std::process::Command::new(&exe)
                    .args(["remind", "--watch"])
                    .stdin(std::process::Stdio::null())
                    .stdout(std::process::Stdio::null())
                    .stderr(std::process::Stdio::null())
                    .spawn()
                    .map_err(io)?;
                let shown = notify("Kwezt reminders are on", "You will see task reminders here.");
                println!("Reminders are on: they run in the background now and after every login.");
                if !shown {
                    println!("Could not show a test notification. On Linux Mint, notify-send comes with the desktop; on other systems install libnotify-bin.");
                }
                println!("Turn off: kwezt remind uninstall");
            }
        }
        "uninstall" => {
            #[cfg(target_os = "windows")]
            {
                if let Some(c) = dirs::config_dir() {
                    let _ = std::fs::remove_file(c.join("Microsoft\\Windows\\Start Menu\\Programs\\Startup\\kwezt-reminders.vbs"));
                }
            }
            #[cfg(not(target_os = "windows"))]
            {
                if let Some(c) = dirs::config_dir() {
                    let _ = std::fs::remove_file(c.join("autostart").join(AUTOSTART));
                }
            }
            let pidfile = dir.join("reminders.pid");
            if let Some(pid) = std::fs::read_to_string(&pidfile).ok().and_then(|p| p.trim().parse::<u32>().ok()) {
                #[cfg(unix)]
                let _ = std::process::Command::new("kill").arg(pid.to_string()).status();
                #[cfg(windows)]
                let _ = std::process::Command::new("taskkill").args(["/PID", &pid.to_string(), "/F"]).status();
            }
            let _ = std::fs::remove_file(pidfile);
            println!("Reminder notifications are off.");
        }
        _ => return Err("use kwezt remind, kwezt remind install or kwezt remind uninstall".into()),
    }
    Ok(())
}

// ------------------------------------------------------------------ timers and pomodoro

#[derive(serde::Serialize, serde::Deserialize)]
struct RunningTimer {
    item: Option<String>,
    title: String,
    start_ms: i64,
}

fn timer_path(dir: &Path) -> std::path::PathBuf {
    dir.join("timer.json")
}

fn pick_task(rest: &[String], ledger: &Ledger, device: &str, tables: &Tables) -> Result<(Option<String>, String), String> {
    let words: Vec<&String> = rest.iter().filter(|w| w.parse::<u32>().is_err()).collect();
    if words.is_empty() {
        return Ok((None, String::new()));
    }
    let needle = words.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(" ");
    let list = load(ledger, device, tables, false)?;
    Ok(match items::find(&list, &needle) {
        Ok(t) => (Some(t.id.clone()), t.title.clone()),
        Err(_) => (None, needle), // a free label is fine for a timer
    })
}

fn log_time(ledger: &Ledger, device: &str, item: Option<String>, start_ms: i64, minutes: i64, kind: &str) -> Result<(), String> {
    if minutes <= 0 {
        return Ok(());
    }
    ledger.append(&Event::new(device, EventKind::TimeLogged { item, start_ms, minutes, kind: kind.into() })).map_err(io)
}

fn minutes_today(ledger: &Ledger) -> Result<i64, String> {
    let today = kwezt_today();
    Ok(ledger
        .events()
        .map_err(io)?
        .iter()
        .filter_map(|e| match &e.kind {
            EventKind::TimeLogged { start_ms, minutes, kind, .. } if kind != "break" && local_day_of(*start_ms) == today => Some(*minutes),
            _ => None,
        })
        .sum())
}

pub fn timer(rest: &[String], ledger: &Ledger, dir: &Path, device: &str, tables: &Tables) -> Result<(), String> {
    let path = timer_path(dir);
    let running: Option<RunningTimer> = std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok());
    let sub = rest.first().map(String::as_str).unwrap_or("status");
    match sub {
        "start" => {
            if let Some(r) = &running {
                return Err(format!("a timer is already running for {} (since {}). Stop it first: kwezt timer stop", label(&r.title), clock(r.start_ms)));
            }
            let (item, title) = pick_task(&rest[1..], ledger, device, tables)?;
            let r = RunningTimer { item, title, start_ms: now_ms() };
            std::fs::write(&path, serde_json::to_string(&r).map_err(|e| e.to_string())?).map_err(io)?;
            println!("Timer started for {} at {}.", label(&r.title), clock(r.start_ms));
        }
        "stop" => {
            let r = running.ok_or("no timer is running. Start one: kwezt timer start \"<task>\"")?;
            let minutes = (now_ms() - r.start_ms + 30_000) / 60_000;
            log_time(ledger, device, r.item.clone(), r.start_ms, minutes, "timer")?;
            let _ = std::fs::remove_file(&path);
            println!("Timer stopped: {} min on {}. Today in total: {} min.", minutes, label(&r.title), minutes_today(ledger)?);
        }
        "status" => match running {
            Some(r) => println!("Running for {}: {} min (since {}).", label(&r.title), (now_ms() - r.start_ms) / 60_000, clock(r.start_ms)),
            None => println!("No timer running. Tracked today: {} min.", minutes_today(ledger)?),
        },
        _ => return Err("use kwezt timer start [\"<task>\"], kwezt timer stop or kwezt timer status".into()),
    }
    Ok(())
}

fn label(title: &str) -> String {
    if title.is_empty() {
        "no task".into()
    } else {
        format!("\"{title}\"")
    }
}

fn clock(ms: i64) -> String {
    Local.timestamp_millis_opt(ms).single().map(|t| t.format("%H:%M").to_string()).unwrap_or_default()
}

pub fn pomodoro(rest: &[String], ledger: &Ledger, device: &str, tables: &Tables) -> Result<(), String> {
    let nums: Vec<i64> = rest.iter().filter_map(|w| w.parse().ok()).collect();
    let focus = *nums.first().unwrap_or(&25);
    let pause = *nums.get(1).unwrap_or(&5);
    let rounds = *nums.get(2).unwrap_or(&4);
    if !(1..=180).contains(&focus) || !(1..=60).contains(&pause) || !(1..=12).contains(&rounds) {
        return Err("focus 1-180 min, break 1-60 min, rounds 1-12, e.g. kwezt pomodoro \"Write report\" 25 5 4".into());
    }
    let (item, title) = pick_task(rest, ledger, device, tables)?;
    // Tests and scripts can shrink a "minute" (KWEZT_POMODORO_SECONDS_PER_MIN).
    let secs_per_min: u64 = std::env::var("KWEZT_POMODORO_SECONDS_PER_MIN").ok().and_then(|s| s.parse().ok()).unwrap_or(60);
    let long = if rounds > 4 { format!(", {} min long break after round 4", pause * 3) } else { String::new() };
    println!("Pomodoro for {}: {rounds} x {focus} min focus, {pause} min breaks{long}. Ctrl+C stops.", label(&title));
    for round in 1..=rounds {
        let start = now_ms();
        countdown(&format!("Round {round}/{rounds} focus"), focus, secs_per_min);
        log_time(ledger, device, item.clone(), start, focus, "focus")?;
        notify("Focus round done", &format!("Round {round} of {rounds} finished. Take a break."));
        println!("Round {round} done. Focus today: {} min.", minutes_today(ledger)?);
        if round == rounds {
            break;
        }
        let b = if round % 4 == 0 { pause * 3 } else { pause };
        let bstart = now_ms();
        countdown(&format!("Break ({b} min)"), b, secs_per_min);
        log_time(ledger, device, item.clone(), bstart, b, "break")?;
        notify("Break over", &format!("Round {} of {rounds} starts now.", round + 1));
    }
    println!("Pomodoro finished. Mark the task done if it is: kwezt done \"{}\"", if title.is_empty() { "<task>" } else { &title });
    Ok(())
}

fn countdown(what: &str, minutes: i64, secs_per_min: u64) {
    let total = minutes as u64 * secs_per_min;
    let mut out = std::io::stdout();
    for left in (1..=total).rev() {
        let shown = if secs_per_min == 60 { format!("{:02}:{:02}", left / 60, left % 60) } else { format!("{left}") };
        let _ = write!(out, "\r{what}: {shown} left   ");
        let _ = out.flush();
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
    let _ = writeln!(out, "\r{what}: done          ");
}
