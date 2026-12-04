extends PanelContainer
## A card: title, optional hint, then whatever the screen puts in. Layout in card.tscn; the look
## (background, rounding, shadow) comes from the theme's PanelContainer style.

@onready var title: Label = %Title
@onready var hint: Label = %Hint
@onready var column: VBoxContainer = %Column


## Fills the card and returns the column to add rows to.
func setup(title_text: String, tip: String) -> VBoxContainer:
	if not is_node_ready():
		_bind()
	title.text = title_text
	hint.text = tip
	hint.visible = not tip.is_empty()
	tooltip_text = tip
	return column


func _bind() -> void:
	title = %Title
	hint = %Hint
	column = %Column
