extends PanelContainer
## The Focus tab: a pomodoro timer card. Layout lives in focus_screen.tscn (edit it in the 2D
## editor); colours come from the theme variations TitleLabel / HintLabel / DisplayLabel.
## The timer itself is a long-lived Pomodoro node (res://addons/pomodoro) owned by main.gd, so
## it keeps running while this screen is rebuilt.

@onready var hint: Label = %Hint
@onready var clock: Label = %Clock
@onready var task_pick: OptionButton = %TaskPick
@onready var start_focus: Button = %StartFocus
@onready var start_break: Button = %StartBreak
@onready var stop: Button = %Stop
@onready var today: Label = %Today

var pomodoro: Pomodoro
var main: Node


## `host` is main.gd (gives pomodoro, core, _tasks and focus_task_id).
func setup(host: Node) -> void:
	main = host
	pomodoro = host.pomodoro
	if not is_node_ready():
		await ready
	hint.text = hint.text.format({"focus": pomodoro.focus_minutes, "break": pomodoro.break_minutes})
	start_focus.tooltip_text = "Start %d minutes of focus." % pomodoro.focus_minutes
	start_break.tooltip_text = "Start a %d minute break." % pomodoro.break_minutes
	task_pick.clear()
	task_pick.add_item("No task")
	task_pick.set_item_metadata(0, "")
	var sel := 0
	for t in host._tasks():
		task_pick.add_item(t.get("title", ""))
		task_pick.set_item_metadata(task_pick.item_count - 1, t["id"])
		if t["id"] == host.focus_task_id:
			sel = task_pick.item_count - 1
	task_pick.select(sel)
	task_pick.item_selected.connect(func(i): host.focus_task_id = str(task_pick.get_item_metadata(i)))
	start_focus.pressed.connect(pomodoro.start_focus)
	start_break.pressed.connect(pomodoro.start_break)
	stop.pressed.connect(pomodoro.stop)
	pomodoro.tick.connect(_on_tick)
	if host.core:
		today.text = "Focused today: %d min" % int(host.core.focus_minutes_today())
	_show_state()


func _on_tick(_left: int) -> void:
	clock.text = _clock_text()


func _show_state() -> void:
	clock.text = _clock_text()
	task_pick.disabled = pomodoro.running
	start_focus.visible = not pomodoro.running
	start_break.visible = not pomodoro.running
	stop.visible = pomodoro.running


func _clock_text() -> String:
	var t := Pomodoro.clock_text(pomodoro.seconds_left())
	return ("Break " + t) if pomodoro.running and pomodoro.is_break else t
