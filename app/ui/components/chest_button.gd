extends Button
## A chest waiting to be opened: drawn chest in its tier colour, tier name under it.
## Layout in chest_button.tscn.

const KTheme := preload("res://ui/kwezt_theme.gd")


func show_chest(tier: String, source: String) -> void:
	var icon := Celebration.ChestIcon.new()
	icon.tier = tier
	icon.mouse_filter = Control.MOUSE_FILTER_IGNORE
	%IconSlot.add_child(icon)
	%Tier.text = tier.capitalize()
	%Tier.add_theme_color_override("font_color", Celebration.TIER_COLORS.get(tier, KTheme.TEXT))
	tooltip_text = "%s chest%s" % [tier.capitalize(), (": " + source) if source != "" else ""]
