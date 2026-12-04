@tool
extends PanelContainer
## A card: title, optional hint, then whatever the screen puts in its column. Layout in
## card.tscn; the look (background, rounding, shadow) comes from the theme's PanelContainer
## style. Title and hint can be set in the Inspector when the card is placed in a screen scene.

@export var title_text := "Card title":
	set(v):
		title_text = v
		if is_node_ready():
			%Title.text = v
@export_multiline var hint_text := "":
	set(v):
		hint_text = v
		if is_node_ready():
			%Hint.text = v
			%Hint.visible = not v.is_empty()
			tooltip_text = v

@onready var column: VBoxContainer = %Column


func _ready() -> void:
	%Title.text = title_text
	%Hint.text = hint_text
	%Hint.visible = not hint_text.is_empty()
	tooltip_text = hint_text


## Fills the card from code and returns the column to add rows to.
func setup(title: String, tip: String) -> VBoxContainer:
	title_text = title
	hint_text = tip
	if not is_node_ready():
		%Title.text = title
		%Hint.text = tip
		%Hint.visible = not tip.is_empty()
		tooltip_text = tip
	return %Column


## Removes rows added by code (keeps title and hint).
func clear_rows() -> void:
	for c in %Column.get_children():
		if c != %Title and c != %Hint:
			c.queue_free()
