extends RefCounted
## Desktop stand-in for the Android plugin's sync commands: the same core / coreAsync /
## coreResult calls, answered by the Rust core inside the app (KweztCore.api*). So the
## "Your devices" card works the same on a computer and on the phone.

var kc: Object = null


func _init(kwezt_core: Object) -> void:
	kc = kwezt_core


func core(cmd: String, arg: String) -> String:
	return kc.api(cmd, arg)


func coreAsync(cmd: String, arg: String) -> void:
	kc.api_async(cmd, arg)


func coreResult(cmd: String) -> String:
	return kc.api_result(cmd)
