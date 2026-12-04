extends HBoxContainer
## One task in a list: finish circle, title, details line, edit button. Layout in
## task_row.tscn. The screen decides what the details say and what the buttons do.

signal finish_pressed
signal edit_pressed

@onready var check: Button = %Check
@onready var title: Label = %Title
@onready var details: Label = %Details
@onready var edit: Button = %Edit
@onready var buffs: HFlowContainer = %Buffs


func setup(title_text: String, details_text: String, warn: bool, favor: int) -> void:
	if not is_node_ready():
		check = %Check
		title = %Title
		details = %Details
		edit = %Edit
	title.text = title_text
	details.text = details_text
	if warn:
		details.add_theme_color_override("font_color", get_theme_color("font_color", "WarningLabel"))
	check.tooltip_text = "Finish this task: +%d Favor." % favor
	check.pressed.connect(finish_pressed.emit)
	edit.pressed.connect(edit_pressed.emit)


## A reward buff on this task, shown as a small chip under the details ("Streak +10%").
## Bounties use the accent colour, other buffs the "good" colour.
func add_buff(buff_name: String, pct: int, tip: String, bounty: bool) -> void:
	var col := get_theme_color("font_color", "TitleLabel" if bounty else "GoodLabel")
	var chip := PanelContainer.new()
	var sb := StyleBoxFlat.new()
	sb.bg_color = Color(col, 0.2)
	sb.border_color = col
	sb.set_border_width_all(1)
	sb.set_corner_radius_all(10)
	sb.content_margin_left = 8
	sb.content_margin_right = 8
	sb.content_margin_top = 2
	sb.content_margin_bottom = 2
	chip.add_theme_stylebox_override("panel", sb)
	chip.tooltip_text = tip
	chip.mouse_filter = Control.MOUSE_FILTER_PASS
	var l := Label.new()
	l.text = "%s +%d%%" % [buff_name, pct]
	l.theme_type_variation = &"GoodLabel"
	l.add_theme_color_override("font_color", col)
	chip.add_child(l)
	%Buffs.add_child(chip)
	%Buffs.visible = true
