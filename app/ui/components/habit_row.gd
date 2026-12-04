extends HBoxContainer
## One habit: tick button (or a 1/3 counter for habits done several times a day), name,
## details, streak line, a 4-week strip, edit button. Layout in habit_row.tscn; the Habits
## screen fills it.

signal finish_pressed
signal edit_pressed

const DONE_ICON := preload("res://ui/icons/circle-check.svg")


## done: finished for today. per_day > 1 shows a counter "reps/per_day" instead of a circle.
func setup(title: String, details: String, done: bool, reps: int, per_day: int, favor: int) -> void:
	var check: Button = %Check
	%Title.text = title
	if done:
		%Title.add_theme_color_override("font_color", get_theme_color("font_color", "HintLabel"))
	%Details.text = details
	%Details.visible = not details.is_empty()
	if per_day > 1:
		check.icon = null
		check.text = "%d/%d" % [reps, per_day] if done else "+ %d/%d" % [reps, per_day]
		check.custom_minimum_size = Vector2(76, 48)
		check.tooltip_text = "Done all %d times today." % per_day if done else \
			"Tap each time you do it: +%d Favor per time, %d of %d so far today." % [favor, reps, per_day]
	else:
		if done:
			check.icon = DONE_ICON
		check.tooltip_text = "Done for today." if done else "Mark as done today: +%d Favor." % favor
	check.disabled = done
	check.pressed.connect(finish_pressed.emit)
	%Edit.pressed.connect(edit_pressed.emit)


## Streak line; `hot` uses the accent colour.
func set_streak(text: String, hot: bool) -> void:
	%Streak.text = text
	if hot:
		%Streak.theme_type_variation = &"TitleLabel"
		%Streak.add_theme_font_size_override("font_size", get_theme_font_size("font_size", "HintLabel"))


## The small heat strip under the habit (or nothing).
func set_strip(strip: Control) -> void:
	%Strip.add_child(strip)
