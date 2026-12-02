//! JNI entry for the Android app outside Godot (the background sync job and the journal's
//! sync card): `io.github.triplestandart.kwezt.android.KweztCore.call(cmd, argJson): String`.
//! Forwards to `kwezt_core::app_api::call`, plus `schedule` (the widgets' schedule.json, which
//! needs this crate's `schedule_value`).

use jni::objects::{JClass, JString};
use jni::sys::jstring;
use jni::JNIEnv;
use kwezt_core::items;
use kwezt_core::ledger::Ledger;
use serde_json::{json, Value};

fn schedule(arg: &str) -> String {
    let days = serde_json::from_str::<Value>(arg).ok().and_then(|v| v.get("days").and_then(Value::as_i64)).unwrap_or(7);
    let Some(dir) = kwezt_core::app_api::data_dir() else {
        return json!({"ok": false, "error": "call init first"}).to_string();
    };
    match Ledger::new(dir.join("events.jsonl")).events() {
        Ok(events) => {
            let mut v = crate::schedule_value(&items::tasks(&events), days);
            v["ok"] = json!(true);
            v.to_string()
        }
        Err(e) => json!({"ok": false, "error": e.to_string()}).to_string(),
    }
}

#[no_mangle]
pub extern "system" fn Java_io_github_triplestandart_kwezt_android_KweztCore_call<'l>(
    mut env: JNIEnv<'l>,
    _class: JClass<'l>,
    cmd: JString<'l>,
    arg: JString<'l>,
) -> jstring {
    let cmd: String = env.get_string(&cmd).map(Into::into).unwrap_or_default();
    let arg: String = env.get_string(&arg).map(Into::into).unwrap_or_default();
    let out = if cmd == "schedule" {
        std::panic::catch_unwind(|| schedule(&arg)).unwrap_or_else(|_| json!({"ok": false, "error": "internal error"}).to_string())
    } else {
        kwezt_core::app_api::call(&cmd, &arg)
    };
    env.new_string(out).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}
