extends Control
## Kwezt journal: today, week and month views, all tasks, a focus timer, and the spike
## measurements. Built in code so the scene stays tiny (fast to load) and easy to read.
## The rules live in the Rust core (KweztCore, a GDExtension); this file only draws.

const JOURNAL_BUDGET_MS := 1500
const CAPTURE_BUDGET_MS := 300
const STARTUP_LOG := "user://startup_log.jsonl"   # used on desktop only

# Colours come from the palette (res://ui/kwezt_palette.tres, editable in the Inspector).
var BG: Color = KTheme.BG
var CARD: Color = KTheme.CARD
var GOLD: Color = KTheme.GOLD
var TEXT: Color = KTheme.TEXT
var MUTED: Color = KTheme.MUTED
var GOOD: Color = KTheme.GOOD
var BAD: Color = KTheme.BAD

const TABS := ["Today", "Calendar", "Tasks", "Habits", "Focus", "Shop", "Progress", "More"]
const SHOP_TAB := 5
const MORE_TAB := 7
const KTheme := preload("res://ui/kwezt_theme.gd")
const Icons := preload("res://ui/icons.gd")
const TaskEditor := preload("res://ui/task_editor.gd")
const Guide := preload("res://ui/guide.gd")
const ViewEditor := preload("res://ui/view_editor.gd")
const ADD_HINT := "Add a task: Dentist @fri @14:00 ^1h #medium"
const WEEKDAY_NAMES := ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"]
const MONTH_NAMES := ["January", "February", "March", "April", "May", "June", "July",
	"August", "September", "October", "November", "December"]

var native: Object = null      # Android helper (quick capture, start-up timing)
var core: Object = null        # Rust core (tasks, calendar, economy)
var core_error := ""
var sync_api: Object = null    # desktop: device sync through the core (core_bridge.gd)
var last_change_ms := -1.0     # when events last arrived from another device

var tab := 0
var week_shift := 0
var month_shift := 0
var month_selected := ""
var cal_mode := "week"           # Calendar tab: "week" or "month"
var chips_flow: HFlowContainer   # what the quick-add line means, word by word (coloured)
var suggest_flow: HFlowContainer # tap-to-complete suggestions for the word being typed
var add_hint: Label              # shown while the box is empty (a full-width label, never in a flow)

var balance_label: Label
var add_field: LineEdit
var tab_bar: GridContainer
var scroll: ScrollContainer
var content: VBoxContainer
var banner: Toast
var celebration: Celebration   # the reward moment (res://ui/celebration.gd)
var shop_editing := {}
var bad_editing := {}          # bad habit open in the Habits tab's editor         # shop item open in the Shop tab's editor
var buff_map := {}             # task id -> buffs a finish would get now (chips on task rows)
var seen_badges := {}          # badge id -> tier already celebrated (user://seen_badges.json)
var banner_label: Label

# Stats tab
var startup_text := ""
var history_text := ""
var startup_label: RichTextLabel
var history_label: RichTextLabel
var capture_label: RichTextLabel
var inbox_box: VBoxContainer

# Focus timer (pomodoro): reusable addon res://addons/pomodoro, screen res://screens/focus_screen.tscn
var pomodoro: Pomodoro
var focus_task_id := ""
var flow_done_task := ""   # the task a flow was just finished on (Focus tab offers to tick it off)

# Phone calendar (Android, read-only, opt-in). Read once per screen refresh.
var cal_status := {}
var governor: IdleGovernor        # keeps CPU use near zero while nobody touches the app

# Tasks tab: which saved view is open (-1 = all tasks) and a quick tag filter.
var view_sel := -1
var tag_filter := ""
# Tabs the person switched off under More > Screens (names from TABS; More always stays).
var hidden_tabs: Array = []
var remind_timer: Timer
var first_frame_done := false   # the start screen is drawn; slower background work may run


func _ready() -> void:
	get_tree().quit_on_go_back = false
	governor = IdleGovernor.new()
	add_child(governor)
	pomodoro = Pomodoro.new()
	pomodoro.clock = func() -> int:
		return int(core.now_ms()) if core else int(Time.get_unix_time_from_system() * 1000.0)
	pomodoro.started.connect(func(_kind): _refresh())
	pomodoro.round_ended.connect(_on_focus_round_ended)
	pomodoro.flow_finished.connect(_on_flow_finished)
	add_child(pomodoro)
	if Engine.has_singleton("KweztNative"):
		native = Engine.get_singleton("KweztNative")
	_open_core()
	_load_pomodoro_settings()
	_build_ui()
	_load_hidden_tabs()
	_show_tab(_first_visible_tab())
	_start_desktop_reminders()
	# Events from another device: refresh what is on screen (cheap check every 3 s).
	var t := Timer.new()
	t.wait_time = 3.0
	t.timeout.connect(_check_sync_changes)
	add_child(t)
	t.start()
	# Wait until the first frame of this screen has really been drawn, then stop the clock.
	await RenderingServer.frame_post_draw
	_record_startup()
	# Only now hand the week and reminders to the phone (alarms, widgets, phone calendar):
	# it is not needed for the first screen, so it no longer delays it.
	first_frame_done = true
	_push_schedule()
	_rewards_catch_up()
	_add_tab_icons()


func _notification(what: int) -> void:
	# Android back button: close the editor or guide first; only quit from the main screen.
	if what == NOTIFICATION_WM_GO_BACK_REQUEST:
		var overlays := get_tree().get_nodes_in_group("kwezt_overlay")
		if overlays.is_empty():
			get_tree().quit()
		else:
			(overlays[-1] as Node).queue_free()
		return
	if what == NOTIFICATION_APPLICATION_FOCUS_IN or what == NOTIFICATION_APPLICATION_RESUMED:
		if content:
			_import_inbox()
			_refresh()


func _exit_tree() -> void:
	# Stop the sync threads before Godot unloads the core library underneath them.
	if sync_api != null:
		sync_api.core("service_stop", "{}")


func _open_core() -> void:
	if not ClassDB.class_exists("KweztCore"):
		core_error = "The Kwezt core library is missing from this build."
		return
	core = ClassDB.instantiate("KweztCore")
	# Desktop: share the kwezt command's data folder. Android: the app's own folder.
	var dir := OS.get_user_data_dir() if OS.get_name() == "Android" else ""
	var r := _call(core.open(dir))
	if not r.get("ok", false):
		core_error = str(r.get("error", "could not open the data folder"))
		core = null
		return
	# Desktop: sync with your other devices from inside the app (same profile and pairing as
	# the kwezt command, since both use this data folder). Android does this in its plugin.
	if OS.get_name() != "Android" and core.has_method("api"):
		var b: RefCounted = load("res://core_bridge.gd").new(core)
		var ri := _call(b.core("init", JSON.stringify({"data_dir": str(r.get("dir", ""))})))
		if ri.get("ok", false):
			sync_api = b
			b.core("service_start", "{}")


func _call(json_text: String) -> Dictionary:
	var v = JSON.parse_string(json_text)
	return v if v is Dictionary else {"ok": false, "error": "bad answer from core"}


# ------------------------------------------------------------------ layout

func _build_ui() -> void:
	theme = KTheme.build()

	var bg := ColorRect.new()
	bg.color = BG
	bg.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	add_child(bg)

	var outer := VBoxContainer.new()
	outer.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	outer.add_theme_constant_override("separation", 8)
	add_child(outer)

	var top := MarginContainer.new()
	for side in ["left", "right", "top"]:
		top.add_theme_constant_override("margin_" + side, 16)
	outer.add_child(top)
	var top_col := VBoxContainer.new()
	top_col.add_theme_constant_override("separation", 8)
	top.add_child(top_col)

	var head := HBoxContainer.new()
	top_col.add_child(head)
	var title := _label("Kwezt", GOLD, 34)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(title)
	balance_label = _label("", TEXT, 18)
	balance_label.autowrap_mode = TextServer.AUTOWRAP_OFF
	balance_label.tooltip_text = "Favor you can spend, Debt you owe. Finish tasks to earn Favor."
	balance_label.mouse_filter = Control.MOUSE_FILTER_PASS
	balance_label.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	head.add_child(balance_label)
	var help := _button("?", "Guide: how dates, times, repeats, reminders, habits and Favor work.", _open_guide)
	help.custom_minimum_size = Vector2(48, 48)
	head.add_child(help)

	var add_row := HBoxContainer.new()
	add_row.add_theme_constant_override("separation", 8)
	top_col.add_child(add_row)
	add_field = LineEdit.new()
	add_field.placeholder_text = ADD_HINT
	add_field.tooltip_text = "@fri or @24.12 day · @14:00 time · *weekly repeat · ^1h reminder · #hard difficulty · !1 urgent · ~30m length. Tap ? for the guide."
	add_field.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	add_field.custom_minimum_size = Vector2(0, 48)
	add_field.text_submitted.connect(func(_t): _on_add())
	add_field.text_changed.connect(_on_add_text)
	add_row.add_child(add_field)
	add_row.add_child(_button("Add", "Add the task (or press Enter).", _on_add))
	var more := _button("⋯", "More options: pick day, time, repeat, reminder, difficulty and importance with buttons.", func(): _open_editor({}, _preset_from_line()))
	more.custom_minimum_size = Vector2(52, 48)
	add_row.add_child(more)

	# The hint must be a full-width child of the column: a wrapping label inside a flow
	# container gets no width and wraps one letter per line (the 0.9.0 bug).
	add_hint = _label("Markers: @ day or time · * repeat · ^ reminder · # difficulty · ! importance. Tap ⋯ for buttons, ? for help.", MUTED, 14)
	add_hint.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	top_col.add_child(add_hint)
	chips_flow = HFlowContainer.new()
	chips_flow.add_theme_constant_override("h_separation", 6)
	chips_flow.add_theme_constant_override("v_separation", 6)
	top_col.add_child(chips_flow)
	suggest_flow = HFlowContainer.new()
	suggest_flow.add_theme_constant_override("h_separation", 6)
	suggest_flow.add_theme_constant_override("v_separation", 6)
	top_col.add_child(suggest_flow)
	_on_add_text("")

	# Two rows of four: big enough to tap on a phone, all eight tabs visible.
	tab_bar = GridContainer.new()
	tab_bar.columns = 4
	tab_bar.add_theme_constant_override("h_separation", 4)
	tab_bar.add_theme_constant_override("v_separation", 4)
	top_col.add_child(tab_bar)
	for i in TABS.size():
		var b := _button(TABS[i], _tab_tip(i), _show_tab.bind(i))
		b.toggle_mode = true
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		b.custom_minimum_size = Vector2(0, 44)
		b.add_theme_font_size_override("font_size", 16)
		tab_bar.add_child(b)

	scroll = ScrollContainer.new()
	scroll.name = "Scroll"
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	scroll.scroll_deadzone = 8
	outer.add_child(scroll)
	var margin := MarginContainer.new()
	margin.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for side in ["left", "right", "bottom"]:
		margin.add_theme_constant_override("margin_" + side, 16)
	margin.mouse_filter = Control.MOUSE_FILTER_PASS
	scroll.add_child(margin)
	content = VBoxContainer.new()
	content.add_theme_constant_override("separation", 12)
	content.mouse_filter = Control.MOUSE_FILTER_PASS
	margin.add_child(content)


	# The celebration banner: reusable addon res://addons/toast (queue, fade, tap to dismiss).
	var toast := Toast.new()
	toast.background = GOLD
	toast.text_color = BG
	toast.label.text = "Quest complete!  +20 Favor"
	banner = toast
	banner_label = toast.label
	add_child(toast)
	celebration = Celebration.new()
	add_child(celebration)
	apply_equipped()


func _tab_tip(i: int) -> String:
	return ["Overdue tasks and today's tasks. Tap the circle to finish one.",
		"Your week day by day, or the month at a glance.",
		"Every open task, with or without a date.",
		"Habits: things you repeat, with streaks and reminders.",
		"A focus (pomodoro) timer: rounds of focus with short breaks, then a long break. Set the lengths under Timer settings.",
		"Spend Favor: open chests, play Boon cards, buy your own rewards, game time and cosmetics.",
		"Your level, this week's grade, streaks, heatmaps, weekly charts and badges.",
		"Phone calendar, widget look, start-up time, quick-capture time and the quick-capture inbox."][i]


func _show_tab(i: int) -> void:
	tab = i
	for j in tab_bar.get_child_count():
		(tab_bar.get_child(j) as Button).button_pressed = (j == i)
	_refresh()


## Tabs the person switched off (synced setting "tabs": {"hidden": ["Focus", ...]}).
func _load_hidden_tabs() -> void:
	hidden_tabs = []
	if core != null and core.has_method("setting"):
		var text := str(core.setting("tabs"))
		var v = JSON.parse_string(text) if not text.is_empty() else null
		if v is Dictionary:
			hidden_tabs = v.get("hidden", []).filter(func(n): return n != "More")
	for i in tab_bar.get_child_count():
		(tab_bar.get_child(i) as Control).visible = not TABS[i] in hidden_tabs


func _first_visible_tab() -> int:
	for i in TABS.size():
		if not TABS[i] in hidden_tabs:
			return i
	return TABS.size() - 1


func _set_tab_shown(name: String, shown: bool) -> void:
	if shown:
		hidden_tabs.erase(name)
	elif not name in hidden_tabs:
		hidden_tabs.append(name)
	core.set_setting("tabs", JSON.stringify({"hidden": hidden_tabs}))
	_load_hidden_tabs()


## Desktop: show reminders while the app is open (every 20 s, almost no CPU). When the
## background helper is on, it shows them instead, so they never pop up twice.
func _start_desktop_reminders() -> void:
	if OS.get_name() == "Android" or core == null or not core.has_method("remind_tick"):
		return
	remind_timer = Timer.new()
	remind_timer.wait_time = 20.0
	remind_timer.timeout.connect(_desktop_reminder_tick)
	add_child(remind_timer)
	remind_timer.start()
	_desktop_reminder_tick.call_deferred()


func _desktop_reminder_tick() -> void:
	if bool(_call(core.remind_status()).get("running", false)):
		return
	for f in _call(core.remind_tick(true)).get("fired", []):
		_flash("⏰ %s  (%s)" % [f.get("title", ""), f.get("body", "")], GOLD)


## The kwezt command that ships next to the app (runs reminders while the app is closed).
func _kwezt_command() -> String:
	var dir := OS.get_executable_path().get_base_dir()
	return dir.path_join("kwezt-cli.exe" if OS.get_name() == "Windows" else "kwezt-cli")


func _build_reminders_card() -> void:
	var c := _card("Reminders", "Check that reminders can reach you, and send yourself a test.")
	if _native_has("reminderStatus"):
		var st := _call(native.reminderStatus())
		var good: bool = st.get("notifications", false) and st.get("exact", false)
		if not st.get("notifications", false):
			c.add_child(_label("Notifications are off for Kwezt, so reminders can't appear.", BAD, 16))
		elif not st.get("exact", false):
			c.add_child(_label("\"Alarms and reminders\" is off for Kwezt, so Android may deliver reminders late.", BAD, 16))
		else:
			c.add_child(_label("Reminders are on and arrive on time, also when Kwezt is closed.", GOOD, 16))
		var nxt = st.get("next")
		if nxt is Dictionary:
			var dt := Time.get_datetime_dict_from_unix_time(int(float(nxt.get("fire_ms", 0)) / 1000.0) + _tz_offset_s())
			c.add_child(_label("Next: %s, %d.%d. at %02d:%02d" % [nxt.get("title", ""), dt["day"], dt["month"], dt["hour"], dt["minute"]], MUTED, 15))
		var row := HFlowContainer.new()
		row.add_theme_constant_override("h_separation", 8)
		row.add_theme_constant_override("v_separation", 8)
		c.add_child(row)
		if not good:
			row.add_child(_button("Fix it", "Opens the Android setting that keeps reminders from arriving.", func(): native.fixReminders()))
		row.add_child(_button("Send a test in 10 s", "A test notification in 10 seconds, sent the same way as real reminders. You can close Kwezt meanwhile.", func():
			native.testReminder(10)
			_flash("Test reminder in 10 seconds", GOOD)))
		return
	if core == null or not core.has_method("remind_status"):
		c.add_child(_label("Reminders need the Kwezt core.", MUTED, 15))
		return
	var rs := _call(core.remind_status())
	var nxt2 = rs.get("next")
	if nxt2 is Dictionary:
		c.add_child(_label("Next: %s, %s" % [nxt2.get("title", ""), nxt2.get("at", "")], MUTED, 15))
	var bg := CheckBox.new()
	bg.text = "Also when Kwezt is closed (starts with the computer)"
	bg.button_pressed = rs.get("installed", false)
	bg.tooltip_text = "A tiny helper (kwezt-cli, next to the app) checks every 20 seconds and shows reminders as desktop notifications."
	bg.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	bg.toggled.connect(func(on):
		var r := _call(core.remind_background(on, _kwezt_command()))
		if r.get("ok", false):
			_flash("Reminders also when Kwezt is closed: " + ("on" if on else "off"), GOOD)
		else:
			_flash(str(r.get("error", "could not change it")), BAD)
		_refresh())
	c.add_child(bg)
	c.add_child(_label("While Kwezt is open, reminders appear here and as desktop notifications.", MUTED, 15))
	c.add_child(_button("Send a test now", "Shows a desktop notification right away.", func():
		var r := _call(core.notify("Kwezt test reminder", "Reminders work. Real ones look like this."))
		_flash("Test sent" if r.get("shown", false) else "No desktop notification: on Linux install libnotify-bin (notify-send).", GOOD if r.get("shown", false) else BAD)))


func _tz_offset_s() -> int:
	return int(Time.get_time_zone_from_system().get("bias", 0)) * 60


func _build_screens_card() -> void:
	var c := _card("Screens", "Switch off the tabs you don't use. More always stays. Syncs to your other devices.")
	var flow := HFlowContainer.new()
	flow.add_theme_constant_override("h_separation", 12)
	flow.add_theme_constant_override("v_separation", 4)
	c.add_child(flow)
	for name in TABS:
		if name == "More":
			continue
		var n: String = name
		var cb := CheckBox.new()
		cb.text = n
		cb.button_pressed = not n in hidden_tabs
		cb.tooltip_text = "Show the %s tab." % n
		cb.toggled.connect(func(on): _set_tab_shown(n, on))
		flow.add_child(cb)
	c.add_child(_label("Your own views (filters, sorting, groups) are on the Tasks tab: tap ＋ View.", MUTED, 15))


func _refresh() -> void:
	for child in content.get_children():
		child.queue_free()
	_update_balance()
	cal_status = _calendar_status()
	buff_map = {}
	if core != null and tab in [0, 2, 3]:
		buff_map = rewards_call("buffs").get("buffs", {})
	if core == null and tab != MORE_TAB:
		var c := _card("Tasks are not available", core_error)
		c.add_child(_label("The More tab still works.", MUTED, 16))
	else:
		match tab:
			0: _build_today()
			1: _build_calendar()
			2: _build_tasks()
			3:
				_build_habits()
				preload("res://screens/bad_habits.gd").new().setup(self)
			4: _build_focus()
			5: preload("res://screens/shop_screen.gd").new().setup(self)
			6: preload("res://screens/progress_screen.gd").new().setup(self)
			7: _build_stats()
	# Touch scrolling: ScrollContainer only sees a finger drag if nothing above it stops the
	# event. Panels and rich text stop events by default, so let them pass through.
	let_touch_through(scroll)
	_push_schedule()



## Where the "Your devices" card sends its commands: the Android plugin, or on a computer the
## core inside the app. null when neither is there.
func _sync_target() -> Object:
	if _native_has("core"):
		return native
	return sync_api


func _check_sync_changes() -> void:
	var api := _sync_target()
	if api == null:
		return
	var at := float(_call(api.core("last_change", "{}")).get("at_ms", 0))
	if last_change_ms < 0:
		last_change_ms = at
		return
	if at <= last_change_ms:
		return
	last_change_ms = at
	# Don't rebuild a screen under the person's fingers: More (pairing code being typed) or an
	# open editor only get the new balance; the rest redraws.
	if tab != MORE_TAB and tab != SHOP_TAB and tab != TABS.find("Focus") and get_tree().get_nodes_in_group("kwezt_overlay").is_empty():
		_refresh()
	else:
		_update_balance()
		_push_schedule()


## True when the Android helper offers this method. Java plugin methods are not visible to
## has_method() (Godot keeps them in the JNISingleton's own table), so ask has_java_method too.
func _native_has(method: String) -> bool:
	if native == null:
		return false
	if native.has_method(method):
		return true
	return native.has_method("has_java_method") and native.has_java_method(method)

## Android: hand the next week and upcoming reminders to the native side, so reminders and
## the agenda widget keep working while the app is closed.
func _push_schedule() -> void:
	if not first_frame_done:
		return
	if native == null or core == null or not _native_has("updateSchedule"):
		return
	var json: String = core.schedule(7)
	if _call(json).get("ok", false):
		native.updateSchedule(json)


func _update_balance() -> void:
	if core == null:
		balance_label.text = ""
		return
	var b := _call(core.balance())
	if b.get("ok", false):
		var debt := int(b.get("debt", 0))
		balance_label.text = "Lv %d   %d Favor%s" % [int(b.get("level", 1)), int(b.get("favor", 0)), ("   %d Debt" % debt) if debt > 0 else ""]
	_update_shop_tab()


static func let_touch_through(root: Node) -> void:
	for child in root.get_children():
		if child is Control and child.mouse_filter == Control.MOUSE_FILTER_STOP:
			child.mouse_filter = Control.MOUSE_FILTER_PASS
		let_touch_through(child)


# ------------------------------------------------------------------ adding and finishing

func _on_add() -> void:
	var line := add_field.text.strip_edges()
	if line.is_empty() or core == null:
		return
	var r := _call(core.add(line))
	if not r.get("ok", false):
		_flash(str(r.get("error", "Could not add the task")), BAD)
		return
	add_field.text = ""
	_on_add_text("")
	var unclear: Array = r.get("unclear", [])
	var task: Dictionary = r.get("task", {})
	var msg := "Added: %s" % task.get("title", "")
	if not unclear.is_empty():
		msg += "  (not understood: %s)" % " ".join(unclear)
	_flash(msg, GOOD)
	_refresh()


func _finish(id: String) -> void:
	var r := _call(core.finish(id))
	if not r.get("ok", false):
		_flash(str(r.get("error", "Could not finish the task")), BAD)
		return
	if int(r.get("per_day", 1)) > 1:
		# Habits done several times a day: say which time this was.
		r["title"] = "%s  (%d of %d today)" % [str(r.get("title", "")), int(r.get("rep", 1)), int(r["per_day"])]
	celebration.finish_moment(r)
	if governor:
		governor.poke()
	check_badges()
	_refresh()


func _edit(task: Dictionary) -> void:
	_open_editor(task, {})


## The editor overlay (buttons for every option). preset: fields to start a new task with.
func _open_editor(task: Dictionary, preset: Dictionary) -> void:
	if core == null:
		return
	var ed: Control = TaskEditor.new()
	ed.add_to_group("kwezt_overlay")
	add_child(ed)
	ed.open(core, task, preset)
	ed.saved.connect(func(msg):
		if task.is_empty():
			add_field.text = ""
			_on_add_text("")
		_flash(msg, GOOD)
		_refresh())


func _task_row(parent: Control, task: Dictionary, show_day := false) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	parent.add_child(row)
	var check := _button("○", "Finish this task: +%d Favor." % int(task.get("favor", 0)), _finish.bind(task["id"]))
	check.custom_minimum_size = Vector2(48, 48)
	row.add_child(check)
	var col := VBoxContainer.new()
	col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	col.add_theme_constant_override("separation", 0)
	row.add_child(col)
	col.add_child(_label(task.get("title", ""), TEXT, 20))
	var bits: Array[String] = []
	if show_day and task.get("next_day") != null and task.get("due_day") != null:
		bits.append(_nice_day(task["next_day"]))
	if task.get("due_time") != null:
		bits.append(task["due_time"])
	if task.get("habit", false):
		bits.append("habit · streak %d" % int(task.get("streak", 0)))
	elif task.get("repeat_text") != null:
		bits.append(str(task["repeat_text"]))
	if not (task.get("reminders", []) as Array).is_empty():
		bits.append("reminder")
	var worth := "+%d" % int(task.get("favor", 0))
	if int(task.get("debt", 0)) > 0:
		worth += " / -%d" % int(task.get("debt", 0))
	bits.append("%s %s" % [task.get("grade", ""), worth])
	if int(task.get("overdue", 0)) > 0:
		bits.append("overdue: half Favor, Debt back")
	col.add_child(_label(" · ".join(bits), BAD if int(task.get("overdue", 0)) > 0 else MUTED, 15))
	var buffs: Array = buff_map.get(task.get("id", ""), [])
	if not buffs.is_empty():
		var chips := HFlowContainer.new()
		chips.add_theme_constant_override("h_separation", 6)
		chips.add_theme_constant_override("v_separation", 4)
		col.add_child(chips)
		for bf in buffs:
			var bounty: bool = bf.get("key") == "bounty"
			var chip := PanelContainer.new()
			chip.add_theme_stylebox_override("panel", KTheme.box(Color(GOLD if bounty else GOOD, 0.2), 10, GOLD if bounty else GOOD, 1, 8, 2))
			chip.tooltip_text = str(bf.get("tip", ""))
			var cl := _label("%s +%d%%" % [bf.get("name", ""), int(bf.get("pct", 0))], GOLD if bounty else GOOD, 13)
			cl.autowrap_mode = TextServer.AUTOWRAP_OFF
			chip.add_child(cl)
			chips.add_child(chip)
	var edit := _button("✎", "Change or delete this task: day, time, repeat, reminder, difficulty, importance.", _edit.bind(task))
	edit.custom_minimum_size = Vector2(48, 48)
	row.add_child(edit)


func _tasks() -> Array:
	var r := _call(core.tasks())
	return r.get("tasks", []) if r.get("ok", false) else []


# ------------------------------------------------------------------ views

func _build_today() -> void:
	# The core decides the order: overdue, due today (by time, then priority), important
	# (priority 1-2 or due tomorrow), soon, later.
	var today := str(core.today())
	var by_id := {}
	for t in _tasks():
		by_id[t["id"]] = t
	var groups := {"overdue": [], "today": [], "important": []}
	var later := 0
	var f := _call(core.focus())
	for e in f.get("focus", []):
		var u: String = e.get("urgency", "later")
		if groups.has(u) and by_id.has(e["id"]):
			groups[u].append(by_id[e["id"]])
		else:
			later += 1
	if not groups["overdue"].is_empty():
		var c := _card("Overdue", "Finish these for half Favor, and the Debt they cost comes back.")
		for t in groups["overdue"]:
			_task_row(c, t)
	var today_events := _events_on(_events(today, 1), today)
	var c2 := _card("Today, %s" % _nice_day(today), "Tap the circle to finish a task, ✎ to change it." + (" Coloured stripes are events from your phone calendar." if not today_events.is_empty() else ""))
	if groups["today"].is_empty() and today_events.is_empty():
		c2.add_child(_label("Nothing due today. Add a task above, e.g. \"Water plants @today #easy\".", MUTED, 16))
	# Events and tasks in one time line: all-day events, untimed tasks, then by time.
	var items := []
	for ev in today_events:
		items.append({"key": "" if ev.get("all_day", false) else "1" + str(ev.get("time", "")), "event": ev})
	for i in groups["today"].size():
		var t: Dictionary = groups["today"][i]
		items.append({"key": ("1" + str(t["due_time"])) if t.get("due_time") != null else "0", "task": t, "n": i})
	items.sort_custom(func(a, b): return a["key"] < b["key"] or (a["key"] == b["key"] and a.get("n", -1) < b.get("n", -1)))
	for it in items:
		if it.has("event"):
			_event_row(c2, it["event"], today)
		else:
			_task_row(c2, it["task"])
	if not groups["important"].is_empty():
		var c3 := _card("Important", "Priority !1 or !2, or due tomorrow.")
		for t in groups["important"]:
			_task_row(c3, t, true)
	if later > 0:
		content.add_child(_label("%d more task(s) under Calendar and Tasks." % later, MUTED, 15))


func _build_calendar() -> void:
	var seg := HBoxContainer.new()
	seg.add_theme_constant_override("separation", 6)
	content.add_child(seg)
	for pair in [["Week", "week"], ["Month", "month"]]:
		var mode: String = pair[1]
		var b := _button(pair[0], "Show the %s." % mode, func(): cal_mode = mode; _refresh())
		b.toggle_mode = true
		b.button_pressed = cal_mode == mode
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		seg.add_child(b)
	if cal_mode == "week":
		_build_week()
	else:
		_build_month()


func _build_habits() -> void:
	var today := str(core.today())
	var habits := []
	for t in _tasks():
		if t.get("habit", false):
			habits.append(t)
	var top := HBoxContainer.new()
	content.add_child(top)
	var l := _label("Habits", GOLD, 24)
	l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	top.add_child(l)
	top.add_child(_button("+ New habit", "Something you want to do regularly, with a streak and an optional daily reminder.",
		func(): _open_editor({}, {"habit": true, "repeat": "daily", "day": today})))
	if habits.is_empty():
		var c := _card("No habits yet", "A habit repeats (every day, on weekdays, or days you pick) and counts your streak. Give it a time and a reminder and your phone reminds you.")
		c.add_child(_label("Start with one of these, or tap + New habit:", TEXT, 16))
		var flow := HFlowContainer.new()
		flow.add_theme_constant_override("h_separation", 8)
		flow.add_theme_constant_override("v_separation", 8)
		c.add_child(flow)
		for ex in [["Meditate", "07:30", 0, "easy"], ["Drink water", "", -1, "trivial"], ["Walk 30 minutes", "18:00", 0, "medium"], ["Read", "21:00", 10, "easy"]]:
			var preset := {"habit": true, "repeat": "daily", "day": today, "title": ex[0], "time": ex[1], "reminder": ex[2], "grade": ex[3]}
			flow.add_child(_button(ex[0], "Start a daily \"%s\" habit (you can change everything before saving)." % ex[0], func(): _open_editor({}, preset)))
		return
	var prog := _call(core.progress(84))
	var strips := {}
	if prog.get("ok", false):
		# Habits only here: a 12-week check-in heatmap and a 4-week strip per habit. The overall
		# picture (all tasks, levels, badges) lives on the Progress tab.
		_build_habit_heatmap(prog)
		for hd in prog.get("habits", []):
			strips[str(hd["id"])] = str(hd["days"])
	var c := _card("Your habits", "Tap the circle when you have done it today (habits you do several times a day count up: 1/3, 2/3, 3/3). The streak counts the days in a row.")
	for h in habits:
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 10)
		c.add_child(row)
		var done: bool = h.get("done_today", false)
		var per_day := int(h.get("per_day", 1))
		var reps := int(h.get("reps_today", 0))
		var check: Button
		if per_day > 1:
			# Several times a day: a counter that goes up with each tap.
			check = _button("%d/%d" % [reps, per_day] if done else "+ %d/%d" % [reps, per_day],
				"Done all %d times today." % per_day if done else "Tap each time you do it: +%d Favor per time, %d of %d so far today." % [int(h.get("favor", 0)), reps, per_day],
				_finish.bind(h["id"]))
			check.custom_minimum_size = Vector2(76, 48)
		else:
			check = _button("✓" if done else "○", "Done for today." if done else "Mark as done today: +%d Favor." % int(h.get("favor", 0)), _finish.bind(h["id"]))
			check.custom_minimum_size = Vector2(48, 48)
		check.disabled = done
		row.add_child(check)
		var col := VBoxContainer.new()
		col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		col.add_theme_constant_override("separation", 0)
		row.add_child(col)
		col.add_child(_label(h.get("title", ""), MUTED if done else TEXT, 20))
		var bits: Array[String] = []
		if h.get("repeat_text") != null:
			bits.append(str(h["repeat_text"]))
		if per_day > 1:
			bits.append("%d times a day" % per_day)
		if h.get("due_time") != null:
			bits.append("at " + str(h["due_time"]))
		if not (h.get("reminders", []) as Array).is_empty():
			bits.append("reminder")
		if h.get("next_day") != null and str(h["next_day"]) > today and not done:
			bits.append("next " + _nice_day(str(h["next_day"])))
		col.add_child(_label(" · ".join(bits), MUTED, 15))
		var streak := int(h.get("streak", 0))
		var best := int(h.get("best_streak", 0))
		var bonus := int(h.get("streak_bonus_pct", 0))
		var stext := "Streak %d%s" % [streak, "  (best %d)" % best if best > streak else ""]
		if bonus > 0 and not done:
			stext += "  · today pays +%d %%" % bonus
		elif streak > 0 and streak < 7 and not done:
			stext += "  · bonus from day 8"
		var sl := _label(stext, GOLD if streak > 0 else MUTED, 15)
		sl.tooltip_text = "Keep the streak going: from day 8 each day pays 2 % more, up to +50 %."
		col.add_child(sl)
		var strip_text: String = strips.get(str(h["id"]), "")
		if not strip_text.is_empty():
			# The last four weeks, one square per day.
			var last := strip_text.right(28)
			var strip := Heatmap.new()
			strip.rows = 1
			strip.cell = 9.0
			strip.gap = 2.0
			strip.corner = 2.0
			_paint_heatmap(strip)
			var vals := []
			for ch in last:
				vals.append({"d": 1.0, "p": 0.5, "m": 0.0, "o": 0.0, "-": -1.0}[ch])
			strip.values = vals
			strip.tooltip_text = "The last 4 weeks: gold = done, dim = partly, dark = missed, faint = not due."
			col.add_child(strip)
		var edit := _button("✎", "Change or delete this habit.", _edit.bind(h))
		edit.custom_minimum_size = Vector2(48, 48)
		row.add_child(edit)


## All habits together, last 12 weeks: brighter = more of that day's habits done.
func _build_habit_heatmap(p: Dictionary) -> void:
	var habits: Array = p.get("habits", [])
	var days: Array = p.get("days", [])
	if habits.is_empty() or days.is_empty():
		return
	var c := _card("Habit check-ins", "The last 12 weeks, one square per day (Monday on top). Brighter = more of your habits done.")
	var n: int = str(habits[0]["days"]).length()
	var vals := []
	var labs := []
	for i in n:
		var due := 0.0
		var got := 0.0
		for hd in habits:
			var ch := str(hd["days"])[i]
			if ch == "-" or ch == "o":
				continue
			due += 1.0
			got += 1.0 if ch == "d" else (0.5 if ch == "p" else 0.0)
		vals.append(got / due if due > 0.0 else -1.0)
		labs.append("%s: %d of %d" % [_nice_day(str(days[i]["day"])) if i < days.size() else "", int(got), int(due)])
	var hm := Heatmap.new()
	_paint_heatmap(hm)
	var wd0 := int(Time.get_datetime_dict_from_datetime_string(str(p.get("from", "")) + "T12:00:00", true).get("weekday", 1))
	hm.first_weekday = (wd0 + 6) % 7
	hm.cell = clampf(floor((get_viewport_rect().size.x - 80.0) / 13.0) - 3.0, 10.0, 18.0)
	hm.values = vals
	hm.labels = labs
	hm.tooltip_text = "Each square is a day: brighter = more of your habits done."
	c.add_child(hm)


func _paint_heatmap(h: Heatmap) -> void:
	h.high_color = GOLD
	h.low_color = GOLD.darkened(0.65)
	h.empty_color = Color(TEXT, 0.09)
	h.none_color = Color(TEXT, 0.03)
	h.today_outline = Color(TEXT, 0.7)


# ------------------------------------------------------------------ quick add: live meaning and suggestions

## Called on every keystroke: colours each recognised word and suggests how to finish the
## word being typed.
func _on_add_text(text: String) -> void:
	if chips_flow == null:
		return
	for c in chips_flow.get_children():
		c.queue_free()
	for c in suggest_flow.get_children():
		c.queue_free()
	add_hint.visible = text.strip_edges().is_empty()
	chips_flow.visible = not add_hint.visible
	suggest_flow.visible = not add_hint.visible
	if add_hint.visible:
		return
	if core == null:
		return
	var r := _call(core.explain(text))
	var tokens: Array = r.get("tokens", [])
	var title_words: Array[String] = []
	var kinds := {}
	var typing_last := not text.ends_with(" ")
	for i in tokens.size():
		var tok: Dictionary = tokens[i]
		# The word still being typed is not an error yet (suggestions below help finish it).
		if typing_last and i == tokens.size() - 1 and not tok["ok"]:
			continue
		if tok["kind"] == "title":
			title_words.append(tok["text"])
			continue
		kinds[tok["kind"]] = true
		var col: Color = KTheme.TOKEN_COLORS.get(tok["kind"], MUTED) if tok["ok"] else BAD
		chips_flow.add_child(_token_chip(tok["text"], tok["meaning"], col))
	if not title_words.is_empty():
		chips_flow.add_child(_token_chip("Name", " ".join(title_words), TEXT))
		chips_flow.move_child(chips_flow.get_child(chips_flow.get_child_count() - 1), 0)
	# Suggestions for the word being typed, or the next marker after a space.
	var last := "" if text.ends_with(" ") else text.split(" ")[-1]
	var sugg: Array = _suggestions(last) if not last.is_empty() else _starters(kinds)
	for sg in sugg:
		var b := _button(sg[1], "Tap to use %s" % sg[0], _apply_suggestion.bind(sg[0]))
		b.custom_minimum_size = Vector2(0, 40)
		b.add_theme_font_size_override("font_size", 15)
		suggest_flow.add_child(b)


func _token_chip(word: String, meaning: String, col: Color) -> PanelContainer:
	var p := PanelContainer.new()
	p.add_theme_stylebox_override("panel", KTheme.box(Color(col, 0.18), 10, Color(col, 0.7), 1, 10, 4))
	p.mouse_filter = Control.MOUSE_FILTER_PASS
	var l := _label("%s  %s" % [word, meaning] if not meaning.is_empty() else word, col.lerp(TEXT, 0.25), 15)
	l.autowrap_mode = TextServer.AUTOWRAP_OFF
	p.add_child(l)
	return p


## [inserted word, button text] for the word being typed.
func _suggestions(word: String) -> Array:
	var m := word.substr(0, 1)
	var rest := word.substr(1).to_lower()
	var cands := []
	match m:
		"@":
			if rest.is_valid_int() and rest.length() <= 2 and int(rest) < 24:
				cands = [["@%s:00" % rest, "@%s:00  time" % rest], ["@%s:30" % rest, "@%s:30  time" % rest]]
				if int(rest) >= 1 and int(rest) <= 31:
					cands.append(["@%s.%d" % [rest, int(Time.get_datetime_dict_from_system()["month"])], "@%s.%d  date (day.month)" % [rest, int(Time.get_datetime_dict_from_system()["month"])]])
			else:
				for c in [["today", "today"], ["tomorrow", "tomorrow"], ["mon", "Monday"], ["tue", "Tuesday"], ["wed", "Wednesday"],
						["thu", "Thursday"], ["fri", "Friday"], ["sat", "Saturday"], ["sun", "Sunday"], ["+1w", "in a week"],
						["9:00", "9:00"], ["12:00", "12:00"], ["18:00", "18:00"]]:
					if c[0].begins_with(rest) or (c[1].to_lower().begins_with(rest) and not rest.is_empty()):
						cands.append(["@" + c[0], "@%s  %s" % [c[0], c[1]] if c[0] != c[1] else "@" + c[0]])
		"*":
			for c in [["daily", "every day"], ["weekdays", "Mon to Fri"], ["weekly", "every week"], ["2w", "every 2 weeks"],
					["monthly", "every month"], ["mon,thu", "Mon and Thu"], ["yearly", "every year"]]:
				if c[0].begins_with(rest):
					cands.append(["*" + c[0], "*%s  %s" % c])
		"^":
			for c in [["0", "at the time"], ["10m", "10 min before"], ["1h", "1 h before"], ["1d", "1 day before"]]:
				if c[0].begins_with(rest):
					cands.append(["^" + c[0], "^%s  %s" % c])
		"#":
			for g in ["trivial", "easy", "medium", "hard", "epic"]:
				if g.begins_with(rest):
					cands.append(["#" + g, "#" + g])
		"!":
			for c in [["1", "urgent"], ["2", "important"], ["3", "normal"], ["4", "low"]]:
				if c[0].begins_with(rest):
					cands.append(["!" + c[0], "!%s  %s" % c])
		"~":
			for c in [["15m", "15 min"], ["30m", "30 min"], ["1h", "1 hour"], ["2h", "2 hours"]]:
				if c[0].begins_with(rest):
					cands.append(["~" + c[0], "~%s  %s" % c])
	if cands.size() == 1 and cands[0][0] == word:
		return []
	return cands


## After a space: one starter per kind of detail not added yet.
func _starters(kinds: Dictionary) -> Array:
	var out := []
	if not kinds.has("day"):
		out.append(["@today", "+ day: @today"])
		out.append(["@tomorrow", "@tomorrow"])
	if not kinds.has("time"):
		out.append(["@18:00", "+ time: @18:00"])
	if not kinds.has("repeat"):
		out.append(["*daily", "+ repeat: *daily"])
	if not kinds.has("remind"):
		out.append(["^1h", "+ reminder: ^1h"])
	if not kinds.has("grade"):
		out.append(["#medium", "+ difficulty: #medium"])
	if not kinds.has("priority"):
		out.append(["!1", "+ urgent: !1"])
	return out


func _apply_suggestion(word: String) -> void:
	var text := add_field.text
	if not text.ends_with(" ") and not text.is_empty():
		var cut := text.rfind(" ")
		text = text.substr(0, cut + 1) if cut >= 0 else ""
	add_field.text = text + word + " "
	add_field.caret_column = add_field.text.length()
	add_field.grab_focus()
	_on_add_text(add_field.text)


## What the quick-add line says so far, as editor fields (so ⋯ keeps what you typed).
func _preset_from_line() -> Dictionary:
	var out := {}
	if core == null or add_field.text.strip_edges().is_empty():
		return out
	var words: Array[String] = []
	for tok in _call(core.explain(add_field.text)).get("tokens", []):
		if not tok["ok"]:
			continue
		var v: String = tok.get("value", "")
		match tok["kind"]:
			"title": words.append(tok["text"])
			"day": out["day"] = v
			"time": out["time"] = v
			"repeat": out["repeat"] = v
			"remind": out["reminder"] = int(v)
			"grade": out["grade"] = v
			"priority": out["priority"] = int(v)
			"estimate": out["estimate"] = int(v)
	out["title"] = " ".join(words)
	return out


# ------------------------------------------------------------------ guide

func _open_guide() -> void:
	var layer := Control.new()
	layer.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	layer.add_to_group("kwezt_overlay")
	add_child(layer)
	var dim := ColorRect.new()
	dim.color = Color(0, 0, 0, 0.55)
	dim.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	layer.add_child(dim)
	var frame := MarginContainer.new()
	frame.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	for side in ["left", "right", "top", "bottom"]:
		frame.add_theme_constant_override("margin_" + side, 10)
	layer.add_child(frame)
	var panel := PanelContainer.new()
	panel.add_theme_stylebox_override("panel", KTheme.box(BG, 18, KTheme.LINE, 1, 16, 16))
	frame.add_child(panel)
	var col := VBoxContainer.new()
	col.add_theme_constant_override("separation", 10)
	panel.add_child(col)
	var head := HBoxContainer.new()
	col.add_child(head)
	var t := _label("Guide", GOLD, 26)
	t.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(t)
	head.add_child(_button("Close", "Back to the app.", layer.queue_free))
	var sc := ScrollContainer.new()
	sc.size_flags_vertical = Control.SIZE_EXPAND_FILL
	sc.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	col.add_child(sc)
	var r := RichTextLabel.new()
	r.bbcode_enabled = true
	r.fit_content = true
	r.scroll_active = false
	r.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	r.add_theme_color_override("default_color", TEXT)
	r.add_theme_font_size_override("normal_font_size", 18)
	r.add_theme_font_size_override("bold_font_size", 18)
	r.text = Guide.bbcode()
	r.mouse_filter = Control.MOUSE_FILTER_PASS
	sc.add_child(r)


func _build_week() -> void:
	var monday := _monday_of(str(core.today()), week_shift)
	var sunday := _add_days(monday, 6)
	var nav := HBoxContainer.new()
	content.add_child(nav)
	nav.add_child(_button("‹", "Previous week.", func(): week_shift -= 1; _refresh()))
	var l := _label("%s – %s" % [_nice_day(monday), _nice_day(sunday)], GOLD, 20)
	l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	nav.add_child(l)
	nav.add_child(_button("›", "Next week.", func(): week_shift += 1; _refresh()))
	var entries := _agenda(monday, sunday)
	var events := _events(monday, 7)
	var today := str(core.today())
	for i in 7:
		var d := _add_days(monday, i)
		var c := _card(_nice_day(d) + ("   today" if d == today else ""), "")
		_day_entries(c, entries, d, _events_on(events, d))


func _build_month() -> void:
	var today := str(core.today())
	var first := _month_first(today, month_shift)
	var parts := first.split("-")
	var year := int(parts[0])
	var month := int(parts[1])
	var days_in := _days_in_month(year, month)
	var last := "%04d-%02d-%02d" % [year, month, days_in]
	if month_selected.is_empty() or month_selected.substr(0, 7) != first.substr(0, 7):
		month_selected = today if today.substr(0, 7) == first.substr(0, 7) else first
	var nav := HBoxContainer.new()
	content.add_child(nav)
	nav.add_child(_button("‹", "Previous month.", func(): month_shift -= 1; _refresh()))
	var l := _label("%s %d" % [MONTH_NAMES[month - 1], year], GOLD, 22)
	l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	nav.add_child(l)
	nav.add_child(_button("›", "Next month.", func(): month_shift += 1; _refresh()))

	var entries := _agenda(first, last)
	var events := _events(first, days_in)
	var grid := GridContainer.new()
	grid.columns = 7
	grid.add_theme_constant_override("h_separation", 4)
	grid.add_theme_constant_override("v_separation", 4)
	content.add_child(grid)
	for n in WEEKDAY_NAMES:
		var h := _label(n, MUTED, 14)
		h.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		h.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		grid.add_child(h)
	for i in _weekday(first):
		grid.add_child(Control.new())
	for dnum in range(1, days_in + 1):
		var d := "%04d-%02d-%02d" % [year, month, dnum]
		var open := 0
		for e in entries:
			if e["day"] == d and not e["done"]:
				open += 1
		var evs := _events_on(events, d).size()
		var marks := ("•" if open > 0 else "") + ("◦" if evs > 0 else "")
		var tip := "%d open task(s)" % open + (", %d calendar event(s)" % evs if evs > 0 else "")
		var b := _button("%d\n%s" % [dnum, marks if not marks.is_empty() else " "], tip, func(): month_selected = d; _refresh())
		b.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		b.custom_minimum_size = Vector2(0, 56)
		b.add_theme_font_size_override("font_size", 16)
		if d == today:
			b.add_theme_color_override("font_color", GOLD)
		b.toggle_mode = true
		b.button_pressed = (d == month_selected)
		grid.add_child(b)
	var c := _card(_nice_day(month_selected), "• Kwezt task   ◦ phone calendar event")
	_day_entries(c, entries, month_selected, _events_on(events, month_selected))


func _build_tasks() -> void:
	var views: Array = _views()
	if view_sel >= views.size():
		view_sel = -1
	# Views bar: all tasks, each saved view, and a button for a new one.
	var bar := HFlowContainer.new()
	bar.add_theme_constant_override("h_separation", 6)
	bar.add_theme_constant_override("v_separation", 6)
	content.add_child(bar)
	_view_chip(bar, "All tasks", view_sel == -1, "Every open task, with or without a date.", func(): view_sel = -1)
	for i in views.size():
		var idx := i
		_view_chip(bar, str(views[i].get("name", "View")), view_sel == i, "Your view. Tap again to change it.", func():
			if view_sel == idx:
				_open_view_editor(views, idx)
			else:
				view_sel = idx)
	var add := _button("＋ View", "Make your own view: filter by tags, project, difficulty, importance or date, then sort and group.", func(): _open_view_editor(views, -1))
	add.custom_minimum_size = Vector2(0, 40)
	add.add_theme_font_size_override("font_size", 16)
	bar.add_child(add)

	if view_sel >= 0:
		var spec: Dictionary = views[view_sel].duplicate(true)
		if not tag_filter.is_empty():
			spec["tags"] = [tag_filter]
		var r := _call(core.view(JSON.stringify(spec)))
		var groups: Array = r.get("groups", [])
		var tools := HBoxContainer.new()
		tools.add_theme_constant_override("separation", 8)
		content.add_child(tools)
		var info := _label(_view_summary(views[view_sel]), MUTED, 15)
		info.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		tools.add_child(info)
		tools.add_child(_button("Change view", "Change what this view shows, its order and groups.", _open_view_editor.bind(views, view_sel)))
		if groups.is_empty():
			_card("Nothing here right now", "No open task matches this view.")
			return
		for g in groups:
			var c := _card(str(g.get("name", "")) if not str(g.get("name", "")).is_empty() else str(views[view_sel].get("name", "")), "")
			for t in g.get("tasks", []):
				_task_row(c, t, true)
		return

	_tag_bar()
	var list := _tasks()
	if not tag_filter.is_empty():
		list = list.filter(func(t): return tag_filter in t.get("tags", []))
	var dated := []
	var undated := []
	for t in list:
		(dated if t.get("due_day") != null else undated).append(t)
	dated.sort_custom(func(a, b): return str(a.get("next_day", "")) + str(a.get("due_time", "")) < str(b.get("next_day", "")) + str(b.get("due_time", "")))
	if list.is_empty():
		_card("No open tasks", "Add one above, e.g. \"Water plants @tomorrow #easy\"." if tag_filter.is_empty() else "No open task has #%s." % tag_filter)
		return
	if not dated.is_empty():
		var c := _card("With a date", "")
		for t in dated:
			_task_row(c, t, true)
	if not undated.is_empty():
		var c2 := _card("No date", "Give one a date with ✎ and @fri.")
		for t in undated:
			_task_row(c2, t)


## Tags in use, as chips: tap one to see only tasks with that tag.
func _tag_bar() -> void:
	var r := _call(core.tags()) if core.has_method("tags") else {}
	var tags: Array = r.get("tags", [])
	if tags.is_empty():
		return
	var flow := HFlowContainer.new()
	flow.add_theme_constant_override("h_separation", 6)
	flow.add_theme_constant_override("v_separation", 6)
	content.add_child(flow)
	var lbl := _label("Tags:", MUTED, 15)
	lbl.autowrap_mode = TextServer.AUTOWRAP_OFF
	lbl.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	flow.add_child(lbl)
	for pair in tags:
		var tag := str(pair[0])
		var b := _button("#%s  %d" % [tag, int(pair[1])], "Show only tasks tagged #%s. Tap again for all." % tag, func():
			tag_filter = "" if tag_filter == tag else tag
			_refresh())
		b.toggle_mode = true
		b.button_pressed = tag_filter == tag
		b.custom_minimum_size = Vector2(0, 36)
		b.add_theme_font_size_override("font_size", 15)
		b.add_theme_color_override("font_color", KTheme.TOKEN_COLORS["tag"].lightened(0.3))
		flow.add_child(b)


func _view_chip(parent: Control, text: String, on: bool, tip: String, cb: Callable) -> void:
	var b := _button(text, tip, func():
		cb.call()
		_refresh())
	b.toggle_mode = true
	b.button_pressed = on
	b.custom_minimum_size = Vector2(0, 40)
	b.add_theme_font_size_override("font_size", 16)
	parent.add_child(b)


func _views() -> Array:
	if core == null or not core.has_method("views"):
		return []
	return _call(core.views()).get("views", [])


func _view_summary(v: Dictionary) -> String:
	var bits: Array[String] = []
	if not (v.get("tags", []) as Array).is_empty():
		bits.append("tags " + ", ".join(v["tags"].map(func(t): return "#" + str(t))))
	if not (v.get("projects", []) as Array).is_empty():
		bits.append("project " + ", ".join(v["projects"].map(func(p): return str(p) if str(p) != "" else "none")))
	if not (v.get("grades", []) as Array).is_empty():
		bits.append(", ".join(v["grades"]))
	var when := {"overdue": "overdue", "today": "due today", "week": "this week", "dated": "with a date", "nodate": "no date"}
	if when.has(str(v.get("when", ""))):
		bits.append(when[str(v["when"])])
	var sort := {"due": "by date", "priority": "by importance", "title": "by name", "newest": "newest first", "worth": "pays most first", "length": "shortest first"}
	bits.append(sort.get(str(v.get("sort", "")), "most urgent first"))
	var group := {"project": "project", "tag": "tag", "day": "day", "priority": "importance", "grade": "difficulty", "urgency": "urgency"}
	if group.has(str(v.get("group", ""))):
		bits.append("grouped by " + group[str(v["group"])])
	return " · ".join(bits)


func _open_view_editor(views: Array, at: int) -> void:
	var ed: Control = ViewEditor.new()
	ed.add_to_group("kwezt_overlay")
	add_child(ed)
	ed.open(core, views, at)
	ed.saved.connect(func(msg, idx):
		view_sel = idx
		_flash(msg, GOOD)
		_refresh())


func _build_focus() -> void:
	var screen: Control = preload("res://screens/focus_screen.tscn").instantiate()
	content.add_child(screen)
	screen.setup(self)


func _build_stats() -> void:
	var g := _card("Guide", "How days, times, repeats, reminders, habits, Favor and Debt work, with examples.")
	g.add_child(_button("Open the guide", "Every marker and rule on one page.", _open_guide))
	_build_reminders_card()
	if core != null and core.has_method("set_setting"):
		_build_screens_card()
	if _native_has("calendarStatus"):
		_build_calendar_settings()
	var cd := _card("Your devices", "Your phone and computers on the same Wi-Fi keep each other up to date. Pair once with a code.")
	var devices: VBoxContainer = preload("res://devices_card.gd").new()
	cd.add_child(devices)
	devices.setup(_sync_target(), self)
	var look: VBoxContainer = preload("res://ui/look_card.gd").new()
	content.add_child(look)
	look.setup(self, _native_has("setWidgetStyle"))
	var c1 := _card("Start-up", "How long this screen took to appear. Budget on a 2019 mid-range phone: %d ms." % JOURNAL_BUDGET_MS)
	startup_label = _rich(c1)
	startup_label.text = startup_text if not startup_text.is_empty() else _muted("Measuring…")
	history_label = _rich(c1)
	history_label.text = history_text
	var c2 := _card("Quick capture", "Time from tapping the tile, widget or shortcut until you can type. Budget: %d ms." % CAPTURE_BUDGET_MS)
	capture_label = _rich(c2)
	var c3 := _card("Inbox", "Tasks saved by quick capture. They move into your task list when the app opens.")
	inbox_box = VBoxContainer.new()
	inbox_box.mouse_filter = Control.MOUSE_FILTER_PASS
	c3.add_child(inbox_box)
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	c3.add_child(row)
	row.add_child(_button("Refresh", "Reload the inbox and capture timings.", _refresh_inbox))
	row.add_child(_button("Celebrate", "Preview the banner a finished task shows.", _on_celebrate_pressed))
	_refresh_inbox()


func _from_argb(v: int) -> Color:
	return Color8((v >> 16) & 0xFF, (v >> 8) & 0xFF, v & 0xFF, (v >> 24) & 0xFF)


func _day_entries(parent: Control, entries: Array, d: String, events: Array = []) -> void:
	# Tasks and phone-calendar events together: all-day events, untimed tasks, then by time.
	var items := []
	for e in entries:
		if e["day"] == d:
			items.append({"key": ("1" + str(e["time"])) if e["time"] != null else "0", "task": e})
	for ev in events:
		items.append({"key": "" if ev.get("all_day", false) else "1" + str(ev.get("time", "")), "event": ev})
	items.sort_custom(func(a, b): return a["key"] < b["key"])
	for it in items:
		if it.has("event"):
			_event_row(parent, it["event"], d)
			continue
		var e: Dictionary = it["task"]
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 10)
		parent.add_child(row)
		var mark := "✓" if e["done"] else ("!" if e["missed"] else "○")
		var b := _button(mark, "Finish this task." if not e["done"] else "Finished.", _finish.bind(e["id"]))
		b.custom_minimum_size = Vector2(44, 44)
		b.disabled = e["done"]
		row.add_child(b)
		var time: String = e["time"] if e["time"] != null else ""
		var l := _label(("%s  %s" % [time, e["title"]]).strip_edges() + ("  ↻" if e["repeating"] else ""), MUTED if e["done"] else TEXT, 18)
		l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		row.add_child(l)
	if items.is_empty():
		parent.add_child(_label("Nothing planned.", MUTED, 15))


func _agenda(from: String, to: String) -> Array:
	var r := _call(core.agenda(from, to))
	return r.get("entries", []) if r.get("ok", false) else []


# ------------------------------------------------------------------ phone calendar (Android)

func _calendar_status() -> Dictionary:
	if not _native_has("calendarStatus"):
		return {}
	var v = JSON.parse_string(native.calendarStatus())
	return v if v is Dictionary else {}


## Phone-calendar events from the start of `from` for `days` days (empty when switched off).
func _events(from: String, days: int) -> Array:
	if not (cal_status.get("enabled", false) and cal_status.get("permission", false)):
		return []
	var v = JSON.parse_string(native.readCalendarEvents(from, days))
	return v if v is Array else []


func _events_on(events: Array, d: String) -> Array:
	var out := []
	for ev in events:
		if d in ev.get("days", []):
			out.append(ev)
	return out


## One calendar event: a stripe in its calendar's colour, time, title, place. Read-only;
## "+" turns it into a Kwezt task so finishing it earns Favor.
func _event_row(parent: Control, ev: Dictionary, d: String) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 10)
	parent.add_child(row)
	var stripe := ColorRect.new()
	stripe.color = _from_argb(int(ev.get("color", 0)) | 0xFF000000)
	stripe.custom_minimum_size = Vector2(6, 40)
	stripe.mouse_filter = Control.MOUSE_FILTER_PASS
	row.add_child(stripe)
	var col := VBoxContainer.new()
	col.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	col.add_theme_constant_override("separation", 0)
	row.add_child(col)
	var when := "All day" if ev.get("all_day", false) else "%s–%s" % [ev.get("time", ""), ev.get("end_time", "")]
	col.add_child(_label("%s  %s" % [when, ev.get("title", "")], TEXT, 18))
	var bits := [str(ev.get("calendar", ""))]
	if not str(ev.get("location", "")).is_empty():
		bits.append(str(ev["location"]))
	col.add_child(_label(" · ".join(bits), MUTED, 14))
	var line := "%s @%s" % [ev.get("title", ""), d]
	if not ev.get("all_day", false):
		line += " @%s" % ev.get("time", "")
	row.add_child(_button("+", "Make this event a Kwezt task (%s), so finishing it earns Favor. Your phone calendar is not changed." % line, func():
		var r := _call(core.add(line))
		_flash("Added: %s" % ev.get("title", "") if r.get("ok", false) else str(r.get("error", "")), GOOD if r.get("ok", false) else BAD)
		_refresh()))


func _build_calendar_settings() -> void:
	var c := _card("Phone calendar", "Show events from the calendars on this phone next to your tasks, in the app and in the widgets. Kwezt never changes your own calendars.")
	var on := CheckBox.new()
	on.text = "Show phone calendar events"
	on.button_pressed = cal_status.get("enabled", false)
	on.tooltip_text = "The first time, Android asks to allow calendar access."
	on.toggled.connect(func(v):
		native.setCalendarEnabled(v)
		_refresh())
	c.add_child(on)
	if _native_has("setCalendarWrite"):
		var wr := CheckBox.new()
		wr.text = "Put my Kwezt tasks in the phone calendar"
		wr.button_pressed = cal_status.get("write", false)
		wr.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		wr.tooltip_text = "Kwezt keeps its own calendar \"Kwezt tasks\" with your dated tasks (last week and the next 8 weeks). Your other calendars are never changed. Switching this off removes that calendar."
		wr.toggled.connect(func(v):
			native.setCalendarWrite(v)
			_refresh())
		c.add_child(wr)
		if cal_status.get("write", false):
			c.add_child(_label("Your dated tasks appear in the calendar \"Kwezt tasks\". Change them here in Kwezt: edits made in the calendar app are replaced." if cal_status.get("write_permission", false) else "Calendar access is not allowed yet. Switch it off and on, or allow \"Calendar\" for Kwezt in Android Settings.", MUTED if cal_status.get("write_permission", false) else BAD, 15))
	if not cal_status.get("enabled", false):
		return
	if not cal_status.get("permission", false):
		c.add_child(_label("Calendar access is not allowed yet. Tap the switch off and on again, or allow \"Calendar\" for Kwezt in Android Settings > Apps > Kwezt > Permissions.", BAD, 15))
		return
	var cals: Array = cal_status.get("calendars", [])
	if cals.is_empty():
		c.add_child(_label("No calendars found on this phone.", MUTED, 15))
	for cal in cals:
		var row := HBoxContainer.new()
		row.add_theme_constant_override("separation", 10)
		c.add_child(row)
		var sw := ColorRect.new()
		sw.color = _from_argb(int(cal.get("color", 0)) | 0xFF000000)
		sw.custom_minimum_size = Vector2(18, 18)
		sw.size_flags_vertical = Control.SIZE_SHRINK_CENTER
		row.add_child(sw)
		var cb := CheckBox.new()
		cb.text = str(cal.get("name", "Calendar"))
		if not str(cal.get("account", "")).is_empty() and str(cal["account"]) != cb.text:
			cb.text += "  (%s)" % cal["account"]
		cb.button_pressed = cal.get("shown", true)
		cb.tooltip_text = "Show this calendar in Kwezt."
		var cal_id := str(int(cal.get("id", 0)))
		cb.toggled.connect(func(v): native.setCalendarShown(cal_id, v))
		cb.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		cb.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		row.add_child(cb)


# ------------------------------------------------------------------ focus timer

func _on_focus_round_ended(kind: String, start_ms: int, minutes: int, completed: bool) -> void:
	if core:
		core.log_time(focus_task_id, start_ms, minutes, "break" if kind == "long_break" else kind)
	if completed and not (kind == "focus" and pomodoro.rounds_done >= pomodoro.rounds_per_flow):
		if kind == "focus":
			celebration.simple_moment("Round %d of %d done!" % [pomodoro.rounds_done, pomodoro.rounds_per_flow],
				("Break starts now." if pomodoro.auto_start_breaks else "Take a break.")
				+ (" The task you focused on now pays +20 % (Focused) today." if not focus_task_id.is_empty() else ""))
			check_badges()
		else:
			_celebrate("Break over. Ready for round %d?" % (pomodoro.rounds_done + 1) if kind == "break" else "Rested. Start a new flow when you're ready.")
	_refresh()


## A whole flow on time: the big banner. Favor only comes from tasks, so the reward is the
## offer to tick off the task you focused on (Focus tab shows the button).
func _on_flow_finished(rounds: int, minutes: int) -> void:
	flow_done_task = focus_task_id
	celebration.simple_moment("🏆 Flow complete!", "%d rounds, %d min of focus. Long break: %d min.%s" % [rounds, minutes,
		pomodoro.long_break_minutes, " Tick off your task on the Focus tab if it's done." if not focus_task_id.is_empty() else ""])
	check_badges()
	if native != null and native.has_method("vibrate"):
		native.vibrate(300)


func _load_pomodoro_settings() -> void:
	if core == null or not core.has_method("setting"):
		return
	var text := str(core.setting("pomodoro"))
	var v = JSON.parse_string(text) if not text.is_empty() else null
	if v is Dictionary:
		pomodoro.apply_settings(v)


# ------------------------------------------------------------------ dates (YYYY-MM-DD strings)

func _unix(d: String) -> int:
	return Time.get_unix_time_from_datetime_string(d + "T12:00:00")


func _add_days(d: String, n: int) -> String:
	return Time.get_date_string_from_unix_time(_unix(d) + n * 86400)


func _weekday(d: String) -> int:
	# 0 = Monday
	var wd: int = Time.get_datetime_dict_from_unix_time(_unix(d))["weekday"]
	return (wd + 6) % 7


func _monday_of(d: String, shift_weeks: int) -> String:
	return _add_days(d, -_weekday(d) + 7 * shift_weeks)


func _month_first(d: String, shift: int) -> String:
	var p := d.split("-")
	var total := int(p[0]) * 12 + int(p[1]) - 1 + shift
	return "%04d-%02d-01" % [total / 12, total % 12 + 1]


func _days_in_month(year: int, month: int) -> int:
	var next := "%04d-%02d-01" % [year + (1 if month == 12 else 0), 1 if month == 12 else month + 1]
	return int(_add_days(next, -1).split("-")[2])


func _nice_day(d: String) -> String:
	var p := d.split("-")
	if p.size() != 3:
		return d
	return "%s %d %s" % [WEEKDAY_NAMES[_weekday(d)], int(p[2]), MONTH_NAMES[int(p[1]) - 1].substr(0, 3)]


# ------------------------------------------------------------------ start-up timing (spike 1)

func _record_startup() -> void:
	var lines: Array[String] = []
	var history: Array = []
	if native:
		var t: Dictionary = JSON.parse_string(native.markJournalReady())
		var total: int = int(t.get("total_ms", -1))
		var cold: bool = t.get("cold", false)
		lines.append(_verdict("Journal ready", total, JOURNAL_BUDGET_MS) + ("" if cold else "  [color=#%s](warm start, measured from screen open)[/color]" % MUTED.to_html(false)))
		lines.append(_muted("Process start → app screen created: %s ms" % _fmt(t.get("process_to_activity_ms"))))
		lines.append(_muted("Godot engine set up: %s ms" % _fmt(t.get("process_to_setup_ms"))))
		lines.append(_muted("First engine frame: %s ms" % _fmt(t.get("process_to_first_gl_frame_ms"))))
		if t.has("tap_to_process_ms"):
			lines.append(_muted("Tap → process started (Android 13+): %s ms" % _fmt(t.get("tap_to_process_ms"))))
		history = _parse_lines(native.readStartupLog())
	else:
		var total := Time.get_ticks_msec()
		lines.append(_verdict("Journal ready", total, JOURNAL_BUDGET_MS))
		lines.append(_muted("Measured from engine start (%s). Android also counts process start." % OS.get_name()))
		_append_line(STARTUP_LOG, {"total_ms": total, "cold": true, "at": Time.get_unix_time_from_system()})
		history = _parse_lines(_read_text(STARTUP_LOG))
	startup_text = "\n".join(lines)
	history_text = _history_text(history)
	if startup_label and is_instance_valid(startup_label):
		startup_label.text = startup_text
		history_label.text = history_text


func _history_text(entries: Array) -> String:
	var cold_times: Array[int] = []
	for e in entries:
		if e is Dictionary and e.get("cold", false):
			cold_times.append(int(e.get("total_ms", 0)))
	if cold_times.is_empty():
		return _muted("No cold starts recorded yet. Close the app fully and open it again.")
	var recent := cold_times.slice(-10)
	return _muted("Cold starts recorded: %d · median of last %d: %d ms · best: %d ms" % [
		cold_times.size(), recent.size(), _median(recent), recent.min()])


# ------------------------------------------------------------------ quick-capture inbox

## Moves texts saved by the Android quick-capture tile or widget into the task list.
func _import_inbox() -> void:
	# Quick-capture lines become tasks inside the core, with ids taken from the lines, so a line
	# is imported once on every device and syncing never doubles it (core/src/app_api.rs).
	if not _native_has("core"):
		return
	var r := _call(native.core("import_inbox", "{}"))
	if not r.get("ok", false):
		return
	native.clearInbox()
	var added := int(r.get("imported", 0))
	if added > 0:
		_flash("%d task(s) from quick capture added" % added, GOOD)


func _refresh_inbox() -> void:
	if inbox_box == null or not is_instance_valid(inbox_box):
		return
	for child in inbox_box.get_children():
		child.queue_free()
	if native == null:
		capture_label.text = _muted("The quick-capture tile is Android only. On this computer the screen only measures start-up time.")
		inbox_box.add_child(_label("Nothing here on desktop.", MUTED))
		let_touch_through(inbox_box)
		return

	var timings := _parse_lines(native.readCaptureTimings())
	if timings.is_empty():
		capture_label.text = _muted("No captures yet. Add the Kwezt tile to Quick Settings, or the Kwezt widget to your home screen, and tap it.")
	else:
		var last: Dictionary = timings[-1]
		var window_times: Array[int] = []
		for t in timings.slice(-10):
			window_times.append(int(t.get("window_ms", 0)))
		var text := _verdict("Last capture ready to type", int(last.get("window_ms", -1)), CAPTURE_BUDGET_MS)
		if last.has("ime_ms"):
			text += "\n" + _muted("Keyboard fully up: %s ms" % _fmt(last.get("ime_ms")))
		text += "\n" + _muted("Captures timed: %d · median of last %d: %d ms" % [timings.size(), window_times.size(), _median(window_times)])
		capture_label.text = text

	var items := _parse_lines(native.readInbox())
	if items.is_empty():
		inbox_box.add_child(_label("Inbox is empty (captures move into your tasks).", MUTED))
	else:
		for item in items:
			inbox_box.add_child(_label("• %s" % item.get("text", ""), TEXT))
	let_touch_through(inbox_box)


# ------------------------------------------------------------------ banner

func _on_celebrate_pressed() -> void:
	celebration.finish_moment({"title": "Preview", "favor": 30, "base": 20, "buffs": [{"name": "Bounty", "pct": 50}],
		"chest": {"tier": "rare"}, "xp": 180, "floor": 100, "next": 250, "level": 2, "level_before": 2})


## Rebuilds every screen with the current palette (after More > App look > Apply).
func rebuild_look() -> void:
	BG = KTheme.BG
	CARD = KTheme.CARD
	GOLD = KTheme.GOLD
	TEXT = KTheme.TEXT
	MUTED = KTheme.MUTED
	GOOD = KTheme.GOOD
	BAD = KTheme.BAD
	for child in get_children():
		if child == governor or child == pomodoro or child is Timer:
			continue   # long-lived helpers from _ready keep running
		remove_child(child)
		child.queue_free()
	_build_ui()
	_add_tab_icons()
	_show_tab(tab)


func _celebrate(text: String) -> void:
	# The 3-5 s celebration banner a finished task plays.
	banner.show_message(text, 3.5)
	if governor:
		governor.poke()


func _flash(text: String, color: Color) -> void:
	add_field.placeholder_text = text
	add_field.add_theme_color_override("font_placeholder_color", color)
	var tw := create_tween()
	tw.tween_interval(4.0)
	tw.tween_callback(func():
		add_field.placeholder_text = "Add a task: Dentist @fri @14:00 ^1h #medium"
		add_field.remove_theme_color_override("font_placeholder_color"))


# ------------------------------------------------------------------ UI helpers

func _card(title: String, tip: String) -> VBoxContainer:
	var panel := PanelContainer.new()
	var sb := StyleBoxFlat.new()
	sb.bg_color = CARD
	sb.set_corner_radius_all(12)
	sb.set_content_margin_all(14)
	panel.add_theme_stylebox_override("panel", sb)
	panel.tooltip_text = tip
	content.add_child(panel)
	var v := VBoxContainer.new()
	v.add_theme_constant_override("separation", 8)
	panel.add_child(v)
	v.add_child(_label(title, GOLD, 22))
	if not tip.is_empty():
		v.add_child(_label(tip, MUTED, 15))
	return v


func _label(text: String, color: Color, font_size := 20) -> Label:
	var l := Label.new()
	l.text = text
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	l.add_theme_color_override("font_color", color)
	l.add_theme_font_size_override("font_size", font_size)
	return l


func _rich(parent: Control) -> RichTextLabel:
	var r := RichTextLabel.new()
	r.bbcode_enabled = true
	r.fit_content = true
	r.scroll_active = false
	r.add_theme_color_override("default_color", TEXT)
	parent.add_child(r)
	return r


func _button(text: String, tip: String, callback: Callable) -> Button:
	var b := Button.new()
	b.text = text
	b.tooltip_text = tip
	b.custom_minimum_size = Vector2(0, 48)
	b.pressed.connect(callback)
	return b


func _verdict(what: String, ms: int, budget: int) -> String:
	if ms < 0:
		return "%s: not measured" % what
	var ok := ms <= budget
	return "%s in [b][color=#%s]%d ms[/color][/b] %s" % [
		what, (GOOD if ok else BAD).to_html(false), ms, "(within budget)" if ok else "(over the %d ms budget)" % budget]


func _muted(text: String) -> String:
	return "[color=#%s]%s[/color]" % [MUTED.to_html(false), text]


func _fmt(v) -> String:
	return "?" if v == null else str(int(v))


func _median(values: Array[int]) -> int:
	if values.is_empty():
		return 0
	var s := values.duplicate()
	s.sort()
	var mid := s.size() / 2
	if s.size() % 2 == 1:
		return s[mid]
	return (s[mid - 1] + s[mid]) / 2


func _parse_lines(text: String) -> Array:
	var out: Array = []
	for line in text.split("\n", false):
		var v = JSON.parse_string(line)
		if v is Dictionary:
			out.append(v)
	return out


func _read_text(path: String) -> String:
	if not FileAccess.file_exists(path):
		return ""
	return FileAccess.get_file_as_string(path)


func _append_line(path: String, data: Dictionary) -> void:
	var f := FileAccess.open(path, FileAccess.READ_WRITE if FileAccess.file_exists(path) else FileAccess.WRITE)
	if f:
		f.seek_end()
		f.store_line(JSON.stringify(data))


# ------------------------------------------------------------------ rewards

## Calls a bad-habit command in the core (list, save, delete, slip, undo, urge).
func bad_call(cmd: String, arg: Dictionary = {}) -> Dictionary:
	if core == null or not core.has_method("bad"):
		return {"ok": false, "error": "not available"}
	return _call(core.bad(cmd, JSON.stringify(arg)))


const TAB_ICONS := ["sun", "calendar", "list", "flame", "clock", "chest", "chart", "dots"]

## Small icons on the tabs (drawn once, after the first frame so start-up stays fast).
func _add_tab_icons() -> void:
	if tab_bar == null:
		return
	for i in mini(tab_bar.get_child_count(), TAB_ICONS.size()):
		var b := tab_bar.get_child(i) as Button
		b.icon = Icons.tex(TAB_ICONS[i], 20, TEXT)
		b.expand_icon = false


## Calls a rewards command in the core (summary, shop, buy, open, ...) and returns the reply.
func rewards_call(cmd: String, arg: Dictionary = {}) -> Dictionary:
	if core == null or not core.has_method("rewards"):
		return {"ok": false, "error": "rewards not available"}
	return _call(core.rewards(cmd, JSON.stringify(arg)))


## Puts the equipped celebration effect and sound on the celebration.
func apply_equipped() -> void:
	if celebration == null:
		return
	var eq: Dictionary = rewards_call("summary").get("equipped", {})
	celebration.effect = str(eq.get("effect", "effect:confetti"))
	celebration.sound = str(eq.get("sound", "sound:chime"))


## The Shop tab shows how many chests wait: "Shop (3)".
func _update_shop_tab() -> void:
	if tab_bar == null or tab_bar.get_child_count() <= SHOP_TAB or core == null:
		return
	var n: int = (rewards_call("summary").get("chests", []) as Array).size()
	(tab_bar.get_child(SHOP_TAB) as Button).text = "Shop (%d)" % n if n > 0 else "Shop"


## Celebrates badges earned since the last check. The first check only remembers, so an
## update never floods you with old badges.
func check_badges() -> void:
	var list: Array = rewards_call("badges").get("badges", [])
	var path := "user://seen_badges.json"
	var first := not FileAccess.file_exists(path)
	if seen_badges.is_empty() and not first:
		var v = JSON.parse_string(_read_text(path))
		if v is Dictionary:
			seen_badges = v
	var changed := false
	for b in list:
		var id := str(b.get("id"))
		var tier := int(b.get("tier", 0))
		if tier > int(seen_badges.get(id, 0)):
			if not first:
				celebration.badge_moment(str(b.get("name")), tier, str(b.get("desc")))
			seen_badges[id] = tier
			changed = true
	if changed or first:
		var f := FileAccess.open(path, FileAccess.WRITE)
		if f:
			f.store_string(JSON.stringify(seen_badges))


## Once after start: chests owed for levels reached and a clean week, then a hint.
func _rewards_catch_up() -> void:
	var r := rewards_call("catch_up")
	check_badges()
	if int(r.get("added", 0)) > 0:
		banner.show_message("%d chest%s waiting in the Shop!" % [int(r["added"]), "s" if int(r["added"]) > 1 else ""], 4.0)
		_update_balance()
