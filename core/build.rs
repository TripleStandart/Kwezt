//! Makes the app version (config/version in app/project.godot) available as KWEZT_APP_VERSION,
//! so devices can tell each other which Kwezt they run.
fn main() {
    let path = "../app/project.godot";
    println!("cargo:rerun-if-changed={path}");
    let version = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| t.lines().find_map(|l| l.strip_prefix("config/version=\"").map(|v| v.trim_end_matches('"').to_string())))
        .unwrap_or_else(|| std::env::var("CARGO_PKG_VERSION").unwrap_or_default());
    println!("cargo:rustc-env=KWEZT_APP_VERSION={version}");
}
