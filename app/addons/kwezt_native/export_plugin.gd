@tool
extends EditorPlugin

# Hooks the KweztNative Android library (built from ../../../android) into Android exports.
# The AAR files are produced by `./gradlew assemble` in android/ and copied into bin/.

var export_plugin: AndroidExportPlugin


func _enter_tree() -> void:
	export_plugin = AndroidExportPlugin.new()
	add_export_plugin(export_plugin)


func _exit_tree() -> void:
	remove_export_plugin(export_plugin)
	export_plugin = null


class AndroidExportPlugin extends EditorExportPlugin:
	const PLUGIN_NAME := "KweztNative"

	func _supports_platform(platform: EditorExportPlatform) -> bool:
		return platform is EditorExportPlatformAndroid

	func _get_android_libraries(_platform: EditorExportPlatform, debug: bool) -> PackedStringArray:
		if debug:
			return PackedStringArray(["kwezt_native/bin/kwezt-native-debug.aar"])
		return PackedStringArray(["kwezt_native/bin/kwezt-native-release.aar"])

	func _get_android_dependencies(_platform: EditorExportPlatform, _debug: bool) -> PackedStringArray:
		return PackedStringArray(["org.jetbrains.kotlin:kotlin-stdlib:2.1.21"])

	# Long-press the launcher icon -> "Quick capture" (static app shortcut defined in the AAR).
	func _get_android_manifest_activity_element_contents(_platform: EditorExportPlatform, _debug: bool) -> String:
		return '<meta-data android:name="android.app.shortcuts" android:resource="@xml/kwezt_shortcuts" />\n'

	func _get_name() -> String:
		return PLUGIN_NAME
