extends RefCounted
## Desktop stand-in for the Android helper (the KweztNative plugin in android/).
##
## Every method the app calls on the phone's native helper exists here with the same name,
## arguments and kind of answer, filled with sample data. With it, the phone-only cards
## (Widget look, Phone calendar, reminder health, start-up and quick-capture timings, inbox) can
## be opened, styled and tested in the Godot editor or in tests, without a phone.
##
## Turn it on with the project setting kwezt/debug/native_standin (Project Settings, Advanced)
## or the environment variable KWEZT_NATIVE_STANDIN=1. The real plugin always wins on a phone.
##
## Keep this file in step with KweztNativePlugin.kt: when a method is added there, add it here.

var widget_style := ""
var calendar_enabled := true
var calendar_write := false
var hidden_calendars := {}
var inbox: Array[String] = ['{"id":"1","text":"Buy milk @today","at_ms":0}']


static func wanted() -> bool:
	return OS.get_environment("KWEZT_NATIVE_STANDIN") == "1" \
		or bool(ProjectSettings.get_setting("kwezt/debug/native_standin", false))


func markJournalReady() -> String:
	return JSON.stringify({"total_ms": 1240, "cold": true, "process_to_activity_ms": 180,
		"process_to_setup_ms": 820, "process_to_main_loop_ms": 990, "process_to_first_gl_frame_ms": 1100,
		"android_sdk": 34, "device": "Stand-in phone", "at_ms": int(Time.get_unix_time_from_system() * 1000)})


func readStartupLog() -> String:
	var lines := []
	for ms in [1310, 1240, 1180]:
		lines.append(JSON.stringify({"total_ms": ms, "cold": true}))
	return "\n".join(lines)


func readCaptureTimings() -> String:
	return JSON.stringify({"ready_ms": 190, "source": "tile", "at_ms": 0})


func readInbox() -> String:
	return "\n".join(inbox)


func clearInbox() -> void:
	inbox.clear()


func updateSchedule(_json: String) -> void:
	pass


func readWidgetStyle() -> String:
	return widget_style


func setWidgetStyle(json: String) -> void:
	widget_style = "" if json == "{}" else json


func calendarStatus() -> String:
	var cals := []
	for c in [["1", "Personal", "me@example.org", 0xFF5AA9FF], ["2", "Work", "work", 0xFFE58FD6], ["3", "Holidays", "", 0xFF7BD88F]]:
		cals.append({"id": c[0], "name": c[1], "account": c[2], "color": c[3], "shown": not hidden_calendars.has(c[0])})
	return JSON.stringify({"enabled": calendar_enabled, "permission": true, "calendars": cals,
		"write": calendar_write, "write_permission": true})


func setCalendarEnabled(on: bool) -> void:
	calendar_enabled = on


func setCalendarShown(id: String, shown: bool) -> void:
	if shown:
		hidden_calendars.erase(id)
	else:
		hidden_calendars[id] = true


func setCalendarWrite(on: bool) -> void:
	calendar_write = on


func readCalendarEvents(from_day: String, days: int) -> String:
	if not calendar_enabled:
		return "[]"
	var start := Time.get_unix_time_from_datetime_string(from_day + "T00:00:00")
	var out := []
	for i in mini(days, 14):
		var day := Time.get_date_string_from_unix_time(start + i * 86400)
		if i % 2 == 0:
			out.append({"title": "Team meeting", "begin_ms": 0, "end_ms": 0, "all_day": false,
				"color": 0xFFE58FD6, "calendar": "Work", "location": "Room 2", "days": [day],
				"time": "10:00", "end_time": "11:00"})
		if i % 5 == 1:
			out.append({"title": "Birthday", "all_day": true, "color": 0xFF7BD88F,
				"calendar": "Personal", "location": "", "days": [day], "time": ""})
	return JSON.stringify(out)


func reminderStatus() -> String:
	return JSON.stringify({"notifications": true, "exact": true,
		"next": {"title": "Dentist", "fire_ms": int(Time.get_unix_time_from_system() * 1000) + 3600000}})


func fixReminders() -> void:
	pass


func testReminder(_seconds: int) -> void:
	pass
