class_name WidgetBridge
extends RefCounted
## Hands data to Android home-screen widgets (or any other process) without them ever starting
## Godot: the game/app writes a JSON "snapshot" file into its data folder, then asks the
## native side to redraw. The widget code (Kotlin, see WidgetSnapshot.kt.txt in this folder)
## only reads the file, so widgets stay instant and use no memory while the app is closed.
##
##   var bridge := WidgetBridge.new("MyAndroidPlugin")   # Engine singleton name, or ""
##   bridge.publish("schedule", {"items": [...]})        # writes user://widgets/schedule.json
##                                                       # and calls plugin.refreshWidgets()
##
## On desktop there is no plugin: the files are still written, so a tray app, an overlay or a
## shell script can read them the same way.

const DIR := "user://widgets"

var plugin: Object = null
## Native method called after every publish (with the snapshot name).
var refresh_method := "refreshWidgets"


func _init(singleton_name := "", refresh := "refreshWidgets") -> void:
	refresh_method = refresh
	if not singleton_name.is_empty() and Engine.has_singleton(singleton_name):
		plugin = Engine.get_singleton(singleton_name)


## Absolute file path of a snapshot (what the native side should read).
static func snapshot_path(name: String) -> String:
	return ProjectSettings.globalize_path(DIR.path_join(name + ".json"))


## Writes `data` (plus a "written_at" Unix time) atomically and asks the native side to redraw.
## Unchanged data is not written again, so calling this often is cheap.
func publish(name: String, data: Dictionary) -> bool:
	DirAccess.make_dir_recursive_absolute(DIR)
	var body := JSON.stringify(data)
	var file := DIR.path_join(name + ".json")
	var hash_file := DIR.path_join("." + name + ".sha")
	var digest := body.sha256_text()
	if FileAccess.file_exists(hash_file) and FileAccess.get_file_as_string(hash_file) == digest:
		return false
	var out := data.duplicate()
	out["written_at"] = int(Time.get_unix_time_from_system())
	var tmp := file + ".tmp"
	var f := FileAccess.open(tmp, FileAccess.WRITE)
	if f == null:
		return false
	f.store_string(JSON.stringify(out))
	f.close()
	DirAccess.rename_absolute(tmp, file)
	var h := FileAccess.open(hash_file, FileAccess.WRITE)
	if h:
		h.store_string(digest)
	refresh(name)
	return true


## Reads a snapshot back (empty when missing).
static func read(name: String) -> Dictionary:
	var file := DIR.path_join(name + ".json")
	if not FileAccess.file_exists(file):
		return {}
	var d = JSON.parse_string(FileAccess.get_file_as_string(file))
	return d if d is Dictionary else {}


func refresh(name := "") -> void:
	if has_native(refresh_method):
		plugin.call(refresh_method, name)


## True when the native plugin has `method`. On Android, methods of a Java/Kotlin plugin are
## not seen by has_method(); has_java_method() is needed (bug found in Kwezt 0.9.2).
func has_native(method: String) -> bool:
	if plugin == null:
		return false
	if plugin.has_method(method):
		return true
	return plugin.has_method("has_java_method") and plugin.call("has_java_method", method)
