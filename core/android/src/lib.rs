//! The Kwezt core inside the Android app. One JNI function,
//! `io.github.triplestandart.kwezt.android.KweztCore.call(cmd, argJson): String`, forwards to
//! [`kwezt_core::app_api::call`]; see there for the commands. Blocking commands (`sync_once`,
//! `join`) must be called from a background thread on the Kotlin side.

use jni::objects::{JClass, JString};
use jni::sys::jstring;
use jni::JNIEnv;

#[no_mangle]
pub extern "system" fn Java_io_github_triplestandart_kwezt_android_KweztCore_call<'l>(
    mut env: JNIEnv<'l>,
    _class: JClass<'l>,
    cmd: JString<'l>,
    arg: JString<'l>,
) -> jstring {
    let cmd: String = env.get_string(&cmd).map(Into::into).unwrap_or_default();
    let arg: String = env.get_string(&arg).map(Into::into).unwrap_or_default();
    let out = kwezt_core::app_api::call(&cmd, &arg);
    env.new_string(out).map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut())
}
