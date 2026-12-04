extends VBoxContainer
## One badge in the trophy case: medal, name, progress. Layout in badge_tile.tscn. Labels
## don't wrap on purpose: wrapping labels get no width inside a GridContainer.


func show_badge(badge_name: String, count: String, tip: String, tier: int) -> void:
	var m := Celebration.Medal.new()
	m.tier = tier
	if tier == 0:
		m.modulate = Color(1, 1, 1, 0.5)
		%BadgeName.theme_type_variation = &"HintLabel"
	%MedalSlot.add_child(m)
	%BadgeName.text = badge_name
	%Count.text = count
	tooltip_text = tip
