class_name JsonStore
extends RefCounted
## One small JSON file of settings or data, with defaults, safe saves and change detection.
##
## - get/set values; unknown keys in the file are kept (newer app versions can add keys).
## - save() writes to "<file>.tmp" and renames it, so a crash never leaves half a file.
## - reload_if_changed() notices when another process (an Android widget, a sync service,
##   another device through a synced folder) changed the file, and emits `changed`.
##
##   var cfg := JsonStore.new("user://settings.json", {"volume": 0.8, "theme": "night"})
##   cfg.set_value("volume", 0.5)
##   cfg.save()

signal changed(keys: Array)

var path: String
var defaults: Dictionary
var data: Dictionary = {}
var _mtime := 0


func _init(file_path: String, default_values := {}) -> void:
	path = file_path
	defaults = default_values
	load_file()


func get_value(key: String, fallback = null):
	if data.has(key):
		return data[key]
	return defaults.get(key, fallback)


func set_value(key: String, value) -> void:
	if data.get(key) == value:
		return
	data[key] = value
	changed.emit([key])


func has_value(key: String) -> bool:
	return data.has(key)


func erase(key: String) -> void:
	if data.erase(key):
		changed.emit([key])


## Everything: defaults overlaid with saved values.
func all() -> Dictionary:
	var out := defaults.duplicate(true)
	out.merge(data, true)
	return out


## Reads the file (missing or broken file = only defaults). Returns true if it was readable.
func load_file() -> bool:
	_mtime = FileAccess.get_modified_time(path) if FileAccess.file_exists(path) else 0
	if _mtime == 0:
		data = {}
		return false
	var parsed = JSON.parse_string(FileAccess.get_file_as_string(path))
	data = parsed if parsed is Dictionary else {}
	return parsed is Dictionary


func save() -> Error:
	DirAccess.make_dir_recursive_absolute(path.get_base_dir())
	var tmp := path + ".tmp"
	var f := FileAccess.open(tmp, FileAccess.WRITE)
	if f == null:
		return FileAccess.get_open_error()
	f.store_string(JSON.stringify(data, "\t"))
	f.close()
	var err := DirAccess.rename_absolute(tmp, path)
	_mtime = FileAccess.get_modified_time(path)
	return err


## Call now and then (a Timer, or when the app comes back to the front). Cheap: only reads the
## file's modified time unless it changed. Returns the keys whose values changed.
func reload_if_changed() -> Array:
	var m := FileAccess.get_modified_time(path) if FileAccess.file_exists(path) else 0
	if m == _mtime:
		return []
	var before := data.duplicate(true)
	load_file()
	var keys := []
	for k in before.keys() + data.keys():
		if not k in keys and before.get(k) != data.get(k):
			keys.append(k)
	if not keys.is_empty():
		changed.emit(keys)
	return keys
