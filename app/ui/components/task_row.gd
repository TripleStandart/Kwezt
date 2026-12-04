extends HBoxContainer
## One task in a list: finish circle, title, details line, edit button. Layout in
## task_row.tscn. The screen decides what the details say and what the buttons do.

signal finish_pressed
signal edit_pressed

@onready var check: Button = %Check
@onready var title: Label = %Title
@onready var details: Label = %Details
@onready var edit: Button = %Edit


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
