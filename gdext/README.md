# kwezt-gdext

The Kwezt core inside Godot (GDExtension, [godot-rust](https://godot-rust.github.io) 0.5). It exposes one
class, `KweztCore`, whose methods take and return strings (JSON for structured data): `open`, `today`,
`add`, `edit`, `clear_schedule`, `delete`, `finish`, `tasks`, `agenda`, `balance`, `log_time`,
`focus_minutes_today`, `now_ms`. The app (`app/main.gd`) only draws; every rule runs in `kwezt-core`.

## Build for the editor (Linux Mint)

1. `cd kwezt/gdext && cargo build`
2. `mkdir -p ../app/bin/linux && cp target/debug/libkwezt_gdext.so ../app/bin/linux/`
3. Open `app/` in Godot 4.7. *You see:* the Today screen; the Stats tab still works without the library.

CI builds the release libraries for Linux, Windows (`x86_64-pc-windows-gnu`) and Android
(`aarch64-linux-android`, NDK clang) and puts them into the exports.
