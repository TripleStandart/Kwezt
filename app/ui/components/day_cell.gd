extends Button
## One day in the month grid: the date and marks (• Kwezt task, ◦ phone calendar event).
## Layout and size in day_cell.tscn; "today" uses the theme's accent colour.

signal day_picked(day: String)

var day := ""


func setup(d: String, number: int, marks: String, tip: String, is_today: bool, selected: bool) -> void:
	day = d
	text = "%d\n%s" % [number, marks if not marks.is_empty() else " "]
	tooltip_text = tip
	button_pressed = selected
	if is_today:
		add_theme_color_override("font_color", get_theme_color("font_color", "TitleLabel"))
	pressed.connect(func(): day_picked.emit(day))
