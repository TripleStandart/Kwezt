extends HBoxContainer
## One phone-calendar event in a list: colour stripe, time and title, calendar and place, and a
## "+" button that turns it into a task. Layout in event_row.tscn.

signal add_pressed

@onready var stripe: ColorRect = %Stripe
@onready var title: Label = %Title
@onready var details: Label = %Details
@onready var add: Button = %Add


func setup(color: Color, title_text: String, details_text: String, add_tip: String) -> void:
	if not is_node_ready():
		stripe = %Stripe
		title = %Title
		details = %Details
		add = %Add
	stripe.color = color
	title.text = title_text
	details.text = details_text
	add.tooltip_text = add_tip
	add.pressed.connect(add_pressed.emit)
