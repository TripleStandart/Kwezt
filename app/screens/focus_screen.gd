extends PanelContainer
## The Focus tab: a pomodoro timer with flows (rounds of focus, short breaks, then a long break).
## Layout lives in focus_screen.tscn (edit it in the 2D editor); colours come from the theme
## variations TitleLabel / HintLabel / DisplayLabel. The timer itself is a long-lived Pomodoro
## node (res://addons/pomodoro) owned by main.gd, so it keeps running while this screen is
## rebuilt. Settings are the synced setting "pomodoro", so every device uses the same lengths.

@onready var hint: Label = %Hint
@onready var ring: ProgressRing = %Ring
@onready var phase: Label = %Phase
@onready var clock: Label = %Clock
@onready var rounds: Label = %Rounds
@onready var flow: Label = %Flow
@onready var task_pick: OptionButton = %TaskPick
@onready var start_focus: Button = %StartFocus
@onready var start_break: Button = %StartBreak
@onready var stop: Button = %Stop
@onready var skip: Button = %Skip
@onready var finish_task: Button = %FinishTask
@onready var today: Label = %Today
@onready var settings_toggle: Button = %SettingsToggle
@onready var settings: VBoxContainer = %Settings
@onready var focus_dial = %FocusDial
@onready var break_dial = %BreakDial
@onready var long_dial = %LongDial
@onready var rounds_dial = %RoundsDial
@onready var auto_breaks: CheckBox = %AutoBreaks
@onready var auto_focus: CheckBox = %AutoFocus
@onready var presets: HFlowContainer = %Presets

var pomodoro: Pomodoro
var main: Node
var focus_color := Color("f2b84b")
var break_color := Color("6fcf97")
var _save_timer: Timer


## `host` is main.gd (gives pomodoro, core, _tasks, focus_task_id, flow_done_task).
func setup(host: Node) -> void:
	main = host
	pomodoro = host.pomodoro
	if not is_node_ready():
		await ready
	if "GOLD" in host:
		focus_color = host.GOLD
	if "GOOD" in host:
		break_color = host.GOOD
	_save_timer = Timer.new()
	_save_timer.one_shot = true
	_save_timer.wait_time = 1.2
	_save_timer.timeout.connect(_save_settings)
	add_child(_save_timer)
	tree_exiting.connect(func():
		if not _save_timer.is_stopped():
			_save_settings())
	task_pick.clear()
	task_pick.add_item("No task")
	task_pick.set_item_metadata(0, "")
	var sel := 0
	for t in host._tasks():
		if t.get("finished", false):
			continue
		task_pick.add_item(t.get("title", ""))
		task_pick.set_item_metadata(task_pick.item_count - 1, t["id"])
		if t["id"] == host.focus_task_id:
			sel = task_pick.item_count - 1
	task_pick.select(sel)
	task_pick.item_selected.connect(func(i): host.focus_task_id = str(task_pick.get_item_metadata(i)))
	start_focus.pressed.connect(pomodoro.start_focus)
	start_break.pressed.connect(pomodoro.start_break)
	stop.pressed.connect(pomodoro.stop)
	skip.pressed.connect(pomodoro.start_focus)
	finish_task.pressed.connect(func():
		var id: String = host.flow_done_task
		host.flow_done_task = ""
		if not id.is_empty():
			host._finish(id))
	pomodoro.tick.connect(_on_tick)
	if host.core:
		today.text = "Focused today: %d min" % int(host.core.focus_minutes_today())
	_setup_settings()
	_show_state()
	# A round that just began gets a short glow.
	if pomodoro.running and int(pomodoro.clock.call()) - pomodoro.start_ms < 2500:
		ring.glow = 1.0
		create_tween().tween_property(ring, "glow", 0.0, 1.2).set_trans(Tween.TRANS_SINE)


func _on_tick(_left: int) -> void:
	clock.text = Pomodoro.clock_text(pomodoro.seconds_left())
	ring.value = pomodoro.progress()


func _show_state() -> void:
	var p := pomodoro
	hint.text = "{rounds} rounds of {focus} minutes with {break} minute breaks make a flow; then rest for {long} minutes. Time is logged to the task.".format(
		{"rounds": p.rounds_per_flow, "focus": p.focus_minutes, "break": p.break_minutes, "long": p.long_break_minutes})
	clock.text = Pomodoro.clock_text(p.seconds_left())
	ring.value = p.progress()
	var col := break_color if (p.running and p.is_break) else focus_color
	ring.fill_color = col
	clock.add_theme_color_override("font_color", col)
	# Dots: one per round of the flow, filled when done; the running one is a half-moon.
	var dots := PackedStringArray()
	for i in p.rounds_per_flow:
		if i < p.rounds_done:
			dots.append("●")
		elif i == p.rounds_done and p.running and not p.is_break:
			dots.append("◐")
		else:
			dots.append("○")
	rounds.text = " ".join(dots)
	var round_no := mini(p.rounds_done + 1, p.rounds_per_flow)
	if p.running:
		match p.kind():
			"focus":
				phase.text = "Focus"
				flow.text = "Last round of the flow: finish strong!" if p.next_is_last() else "Round %d of %d" % [round_no, p.rounds_per_flow]
			"break":
				phase.text = "Break"
				flow.text = "Stand up, stretch, drink some water. %d of %d rounds done." % [p.rounds_done, p.rounds_per_flow]
			"long_break":
				phase.text = "Long break"
				flow.text = "Flow complete! Enjoy a proper rest."
	else:
		phase.text = "Ready"
		if p.rounds_done == 0:
			flow.text = "A flow is %d rounds. Pick a task and start." % p.rounds_per_flow
		elif p.rounds_done >= p.rounds_per_flow:
			flow.text = "Flow complete: %d rounds, %d min of focus. Take your long break, or start a new flow." % [p.rounds_done, p.flow_minutes]
		else:
			flow.text = "%d of %d rounds done. Next: a %d minute break." % [p.rounds_done, p.rounds_per_flow, p.break_minutes] if p.rounds_done > 0 else ""
	task_pick.disabled = p.running
	start_focus.visible = not p.running
	start_focus.text = "▶  Start a new flow" if p.rounds_done >= p.rounds_per_flow else ("▶  Next round" if p.rounds_done > 0 else "▶  Start focus")
	start_focus.tooltip_text = "Start %d minutes of focus." % p.focus_minutes
	start_break.visible = not p.running and p.rounds_done > 0
	var long := p.rounds_done >= p.rounds_per_flow
	start_break.text = "Long break" if long else "Take a break"
	start_break.tooltip_text = "Start a %d minute break." % (p.long_break_minutes if long else p.break_minutes)
	stop.visible = p.running
	skip.visible = p.running and p.is_break
	var done_id: String = main.flow_done_task
	finish_task.visible = not done_id.is_empty()
	if finish_task.visible:
		var title := ""
		for t in main._tasks():
			if t["id"] == done_id:
				title = str(t.get("title", ""))
				finish_task.text = "✓  Mark \"%s\" done  +%d Favor" % [title, int(t.get("favor", 0))]
		finish_task.tooltip_text = "You finished a flow on this task. If the task is done, tick it off here."
		if title.is_empty():
			finish_task.visible = false


func _setup_settings() -> void:
	var p := pomodoro
	settings_toggle.toggled.connect(func(on): settings.visible = on)
	for pair in [[focus_dial, p.focus_minutes], [break_dial, p.break_minutes], [long_dial, p.long_break_minutes], [rounds_dial, p.rounds_per_flow]]:
		pair[0].value = pair[1]
		pair[0].value_changed.connect(func(_v): _settings_changed())
	auto_breaks.button_pressed = p.auto_start_breaks
	auto_focus.button_pressed = p.auto_start_focus
	auto_breaks.toggled.connect(func(_v): _settings_changed())
	auto_focus.toggled.connect(func(_v): _settings_changed())
	for preset in [["Classic 25/5", 25, 5, 15, 4], ["Short 15/3", 15, 3, 10, 4], ["Deep 50/10", 50, 10, 30, 3], ["Long 90/20", 90, 20, 30, 2]]:
		var b := Button.new()
		b.text = preset[0]
		b.custom_minimum_size = Vector2(0, 44)
		b.tooltip_text = "%d min focus, %d min breaks, %d min long break, %d rounds." % [preset[1], preset[2], preset[3], preset[4]]
		b.pressed.connect(func():
			focus_dial.value = preset[1]
			break_dial.value = preset[2]
			long_dial.value = preset[3]
			rounds_dial.value = preset[4]
			_settings_changed())
		presets.add_child(b)


func _settings_changed() -> void:
	pomodoro.apply_settings({"focus": focus_dial.value, "break": break_dial.value, "long_break": long_dial.value,
		"rounds": rounds_dial.value, "auto_breaks": auto_breaks.button_pressed, "auto_focus": auto_focus.button_pressed})
	_show_state()
	_save_timer.start()


func _save_settings() -> void:
	if main and main.core and main.core.has_method("set_setting"):
		main.core.set_setting("pomodoro", JSON.stringify(pomodoro.get_settings()))
