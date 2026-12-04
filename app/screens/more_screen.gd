extends VBoxContainer
## More tab. Layout in more_screen.tscn: fixed cards (Guide, Start-up, Quick capture, Inbox)
## are placed in the scene; cards whose contents depend on the device (reminders, screens,
## phone calendar, devices, look) are drawn by code into the *Slot boxes, in the order the
## slots have in the scene. Move a slot or card in the editor to reorder the tab.

var host: Control


func setup(h: Control) -> void:
	host = h
	%OpenGuide.pressed.connect(host._open_guide)
	%Refresh.pressed.connect(host._refresh_inbox)
	%Celebrate.pressed.connect(host._on_celebrate_pressed)
	$StartupCard.hint_text = "How long this screen took to appear. Budget on a 2019 mid-range phone: %d ms." % host.JOURNAL_BUDGET_MS
	$CaptureCard.hint_text = "Time from tapping the tile, widget or shortcut until you can type. Budget: %d ms." % host.CAPTURE_BUDGET_MS
	for r in [%Startup, %History, %Capture]:
		(r as RichTextLabel).add_theme_color_override("default_color", host.TEXT)
	host.in_slot(%RemindersSlot, host._build_reminders_card)
	if host.core != null and host.core.has_method("set_setting"):
		host.in_slot(%ScreensSlot, host._build_screens_card)
	if host._native_has("calendarStatus"):
		host.in_slot(%PhoneCalendarSlot, host._build_calendar_settings)
	host.in_slot(%DevicesSlot, func():
		var cd: VBoxContainer = host._card("Your devices", "Your phone and computers on the same Wi-Fi keep each other up to date. Pair once with a code.")
		var devices: VBoxContainer = preload("res://devices_card.gd").new()
		cd.add_child(devices)
		devices.setup(host._sync_target(), host))
	var look: VBoxContainer = preload("res://ui/look_card.gd").new()
	%LookSlot.add_child(look)
	look.setup(host, host._native_has("setWidgetStyle"))
	for s in [%RemindersSlot, %ScreensSlot, %PhoneCalendarSlot, %DevicesSlot, %LookSlot]:
		(s as Control).visible = s.get_child_count() > 0
