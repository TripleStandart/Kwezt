extends HBoxContainer
## One task on a calendar day: finish mark (○, ✓ done, ! missed) and "time  title ↻".
## Layout in agenda_row.tscn.

signal finish_pressed


func setup(mark: String, text: String, done: bool) -> void:
	%Mark.text = mark
	%Mark.disabled = done
	%Mark.tooltip_text = "Finished." if done else "Finish this task."
	%Text.text = text
	if done:
		%Text.theme_type_variation = &"HintLabel"
	%Mark.pressed.connect(finish_pressed.emit)
