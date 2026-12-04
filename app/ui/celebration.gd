class_name Celebration
extends Control
## The reward moment: a 3-5 second pop-up over the app when you finish a task, open a chest,
## reach a level or earn a badge. Count-up numbers, buff chips, a particle burst in the style
## you equipped (confetti, fireworks, hearts, gold rain, starfall), a short sound and a buzz
## on phones. Tap anywhere to skip. Moments that arrive while one plays wait in a queue.
##
## Everything is drawn and synthesised in code (no image or sound files), so it costs nothing
## to ship and stays light: particles run only while a moment plays.
##
##   var c := Celebration.new()
##   add_child(c)
##   c.finish_moment({"title": "Dishes", "favor": 23, "base": 15, "buffs": [...], ...})

const KTheme := preload("res://ui/kwezt_theme.gd")
const TIER_COLORS := {
	"common": Color("b8b3c9"), "rare": Color("5aa9ff"), "epic": Color("b48cff"), "legendary": Color("f2b84b"),
}
const MEDAL_COLORS := [Color("6d6880"), Color("cd7f32"), Color("c9d1d9"), Color("f2c14e")]

## Equipped cosmetics (ids from the core's COSMETICS list).
var effect := "effect:confetti"
var sound := "sound:chime"
## Seconds a moment stays (the rule: 3-5 s).
var seconds := 3.6

var _queue: Array = []
var _busy := false
var _panel: PanelContainer
var _box: VBoxContainer
var _particles: Array = []
var _player: AudioStreamPlayer
var _tween: Tween
var _dim: ColorRect
static var _sounds := {}
static var _textures := {}


func _init() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	z_index = 90
	visible = false
	_dim = ColorRect.new()
	_dim.color = Color(0, 0, 0, 0.45)
	_dim.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_dim.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_dim)
	_player = AudioStreamPlayer.new()
	_player.volume_db = -6.0
	add_child(_player)


func is_busy() -> bool:
	return _busy


# ------------------------------------------------------------------ moments

## A finished task: `r` is what KweztCore.finish returned.
func finish_moment(r: Dictionary) -> void:
	var lines: Array = []
	var head := "Quest complete!"
	if r.get("late", false):
		head = "Done late. Debt back!"
	elif r.get("habit", false) and int(r.get("streak", 0)) > 1:
		head = "%d-day streak!" % int(r["streak"])
	lines.append({"kind": "title", "text": head})
	lines.append({"kind": "sub", "text": str(r.get("title", ""))})
	lines.append({"kind": "count", "value": int(r.get("favor", 0)), "suffix": " Favor"})
	var chips: Array = []
	for b in r.get("buffs", []):
		chips.append("%s +%d%%" % [b.get("name", ""), int(b.get("pct", 0))])
	if int(r.get("bonus_pct", 0)) > 0:
		chips.append("Streak +%d%%" % int(r["bonus_pct"]))
	if int(r.get("debt_cleared", 0)) > 0:
		chips.append("-%d Debt" % int(r["debt_cleared"]))
	if not chips.is_empty():
		lines.append({"kind": "chips", "items": chips})
	var chest = r.get("chest")
	if chest is Dictionary:
		var tier := str(chest.get("tier", "common"))
		lines.append({"kind": "chest", "tier": tier, "text": "%s chest dropped! Open it in the Shop." % tier.capitalize()})
	lines.append({"kind": "bar", "xp": int(r.get("xp", 0)), "floor": int(r.get("floor", 0)), "next": int(r.get("next", 1)), "level": int(r.get("level", 1))})
	var strength := 1.0 + 0.5 * (r.get("buffs", []) as Array).size()
	if chest is Dictionary and str(chest.get("tier", "")) in ["epic", "legendary"]:
		strength += 1.0
	_enqueue({"lines": lines, "strength": strength, "sound": sound, "color": KTheme.GOLD})
	if int(r.get("level", 1)) > int(r.get("level_before", 1)):
		level_moment(int(r["level"]), str(r.get("level_title", "")))


func level_moment(level: int, title: String) -> void:
	_enqueue({"lines": [
		{"kind": "title", "text": "LEVEL UP!"},
		{"kind": "big", "text": "Level %d" % level},
		{"kind": "sub", "text": title},
		{"kind": "chest", "tier": "rare" if level % 5 != 0 else ("legendary" if level % 10 == 0 else "epic"), "text": "A level chest is waiting in the Shop."},
	], "strength": 3.0, "sound": "sound:fanfare", "color": KTheme.GOLD, "seconds": 4.5})


## Opened chests: `r` is what rewards("open") returned.
func chest_moment(r: Dictionary) -> void:
	var chests: Array = r.get("chests", [])
	if chests.is_empty():
		return
	var best := "common"
	for c in chests:
		if TIERS_ORDER.find(str(c.get("tier"))) > TIERS_ORDER.find(best):
			best = str(c.get("tier"))
	var lines: Array = [
		{"kind": "chest", "tier": best, "text": ("%d chests opened" % chests.size()) if chests.size() > 1 else "%s chest" % best.capitalize(), "shake": true},
		{"kind": "count", "value": int(r.get("favor", 0)), "suffix": " Favor"},
	]
	if int(r.get("shards", 0)) > 0:
		lines.append({"kind": "count", "value": int(r["shards"]), "suffix": " Shards", "small": true})
	var cards: Array = []
	for c in chests:
		for card in c.get("cards", []):
			cards.append("Card: " + str(card.get("name", "")))
	if not cards.is_empty():
		lines.append({"kind": "chips", "items": cards})
	var strength := 1.5 + TIERS_ORDER.find(best)
	_enqueue({"lines": lines, "strength": strength, "sound": "sound:coins" if best in ["common", "rare"] else "sound:fanfare", "color": TIER_COLORS.get(best, KTheme.GOLD), "seconds": 4.0})
	if int(r.get("level", 1)) > int(r.get("level_before", 1)):
		level_moment(int(r["level"]), str(r.get("level_title", "")))

const TIERS_ORDER := ["common", "rare", "epic", "legendary"]


func badge_moment(name: String, tier: int, desc: String) -> void:
	_enqueue({"lines": [
		{"kind": "title", "text": "Badge earned!"},
		{"kind": "medal", "tier": tier},
		{"kind": "big", "text": name},
		{"kind": "sub", "text": "%s: %s" % [["", "Bronze", "Silver", "Gold"][clampi(tier, 0, 3)], desc]},
	], "strength": 1.5 + tier * 0.5, "sound": "sound:chime", "color": MEDAL_COLORS[clampi(tier, 0, 3)]})


## A small moment with one line (focus round done, card played, reward bought).
func simple_moment(title: String, sub := "", color := Color(0, 0, 0, 0)) -> void:
	var lines: Array = [{"kind": "title", "text": title}]
	if not sub.is_empty():
		lines.append({"kind": "sub", "text": sub})
	_enqueue({"lines": lines, "strength": 0.8, "sound": sound, "color": color if color.a > 0 else KTheme.GOLD, "seconds": 2.6})


# ------------------------------------------------------------------ playing

func _enqueue(m: Dictionary) -> void:
	_queue.append(m)
	if _queue.size() > 5:
		_queue.pop_front()
	if not _busy:
		_next()


func _next() -> void:
	if _queue.is_empty():
		_busy = false
		visible = false
		mouse_filter = Control.MOUSE_FILTER_IGNORE
		return
	_busy = true
	var m: Dictionary = _queue.pop_front()
	visible = true
	mouse_filter = Control.MOUSE_FILTER_STOP
	_build_panel(m)
	_burst(float(m.get("strength", 1.0)), m.get("color", KTheme.GOLD))
	_play_sound(str(m.get("sound", sound)))
	if OS.has_feature("mobile"):
		Input.vibrate_handheld(40 + int(20 * float(m.get("strength", 1.0))))
	if _tween:
		_tween.kill()
	_dim.modulate.a = 0.0
	_panel.pivot_offset = _panel.size / 2.0
	_panel.scale = Vector2(0.6, 0.6)
	_panel.modulate.a = 0.0
	_tween = create_tween()
	_tween.set_parallel(true)
	_tween.tween_property(_dim, "modulate:a", 1.0, 0.2)
	_tween.tween_property(_panel, "modulate:a", 1.0, 0.15)
	_tween.tween_property(_panel, "scale", Vector2.ONE, 0.45).set_trans(Tween.TRANS_BACK).set_ease(Tween.EASE_OUT)
	_tween.set_parallel(false)
	_tween.tween_interval(float(m.get("seconds", seconds)))
	_tween.tween_callback(_close)


func _close() -> void:
	if _tween:
		_tween.kill()
	var t := create_tween()
	t.set_parallel(true)
	t.tween_property(_dim, "modulate:a", 0.0, 0.25)
	if is_instance_valid(_panel):
		t.tween_property(_panel, "modulate:a", 0.0, 0.25)
		t.tween_property(_panel, "scale", Vector2(1.08, 1.08), 0.25)
	t.set_parallel(false)
	t.tween_callback(func():
		if is_instance_valid(_panel):
			_panel.queue_free()
		_next())


func _gui_input(event: InputEvent) -> void:
	var tap: bool = (event is InputEventMouseButton and event.pressed) or (event is InputEventScreenTouch and event.pressed)
	if tap and _busy:
		accept_event()
		_close()


func _build_panel(m: Dictionary) -> void:
	if is_instance_valid(_panel):
		_panel.queue_free()
	var accent: Color = m.get("color", KTheme.GOLD)
	_panel = PanelContainer.new()
	_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var sb := StyleBoxFlat.new()
	sb.bg_color = KTheme.CARD
	sb.border_color = accent
	sb.set_border_width_all(3)
	sb.set_corner_radius_all(22)
	sb.set_content_margin_all(26)
	sb.shadow_color = Color(accent, 0.35)
	sb.shadow_size = 24
	_panel.add_theme_stylebox_override("panel", sb)
	var w: float = minf(size.x - 48.0, 560.0) if size.x > 0 else 480.0
	_panel.custom_minimum_size = Vector2(w, 0)
	add_child(_panel)
	_box = VBoxContainer.new()
	_box.alignment = BoxContainer.ALIGNMENT_CENTER
	_box.add_theme_constant_override("separation", 12)
	_panel.add_child(_box)
	for line in m["lines"]:
		_add_line(line, accent)
	_layout()


## Keeps the panel as small as its content and centred (content grows while it animates in,
## e.g. chips appearing), so it never ends up stretched over the whole screen.
func _layout() -> void:
	if not is_instance_valid(_panel):
		return
	var want := _panel.get_combined_minimum_size()
	_panel.size = want
	_panel.position = ((size - want) / 2.0 - Vector2(0, size.y * 0.05)).round()
	_panel.pivot_offset = want / 2.0


func _process(_delta: float) -> void:
	if _busy:
		_layout()


func _lbl(text: String, color: Color, fs: int) -> Label:
	var l := Label.new()
	l.text = text
	l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	l.add_theme_color_override("font_color", color)
	l.add_theme_font_size_override("font_size", fs)
	l.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return l


func _add_line(line: Dictionary, accent: Color) -> void:
	match str(line.get("kind")):
		"title":
			_box.add_child(_lbl(str(line["text"]), accent, 34))
		"big":
			_box.add_child(_lbl(str(line["text"]), KTheme.TEXT, 30))
		"sub":
			_box.add_child(_lbl(str(line["text"]), KTheme.MUTED, 18))
		"count":
			var l := _lbl("+0" + str(line.get("suffix", "")), KTheme.GOLD if not line.get("small", false) else KTheme.TEXT, 30 if line.get("small", false) else 52)
			_box.add_child(l)
			var target := int(line.get("value", 0))
			var suffix := str(line.get("suffix", ""))
			var t := create_tween()
			t.tween_method(func(v: float): l.text = "+%d%s" % [int(round(v)), suffix], 0.0, float(target), 0.9).set_trans(Tween.TRANS_QUART).set_ease(Tween.EASE_OUT)
			t.tween_callback(func():
				l.pivot_offset = l.size / 2.0
				var p := create_tween()
				p.tween_property(l, "scale", Vector2(1.18, 1.18), 0.08)
				p.tween_property(l, "scale", Vector2.ONE, 0.18))
		"chips":
			var flow := HFlowContainer.new()
			flow.alignment = FlowContainer.ALIGNMENT_CENTER
			flow.add_theme_constant_override("h_separation", 8)
			flow.add_theme_constant_override("v_separation", 8)
			flow.mouse_filter = Control.MOUSE_FILTER_IGNORE
			_box.add_child(flow)
			var i := 0
			for text in line["items"]:
				var chip := PanelContainer.new()
				chip.add_theme_stylebox_override("panel", KTheme.box(Color(accent, 0.22), 14, accent, 1, 12, 6))
				chip.mouse_filter = Control.MOUSE_FILTER_IGNORE
				var cl := _lbl(str(text), KTheme.TEXT, 17)
				cl.autowrap_mode = TextServer.AUTOWRAP_OFF   # wrapping labels get no width in a flow
				chip.add_child(cl)
				chip.modulate.a = 0.0
				flow.add_child(chip)
				var t := create_tween()
				t.tween_interval(0.35 + 0.15 * i)
				t.tween_property(chip, "modulate:a", 1.0, 0.2)
				i += 1
		"chest":
			var c := ChestIcon.new()
			c.tier = str(line.get("tier", "common"))
			c.custom_minimum_size = Vector2(0, 86)
			c.shake = line.get("shake", false)
			_box.add_child(c)
			_box.add_child(_lbl(str(line.get("text", "")), TIER_COLORS.get(c.tier, KTheme.TEXT), 18))
		"medal":
			var md := Medal.new()
			md.tier = int(line.get("tier", 1))
			md.custom_minimum_size = Vector2(0, 92)
			_box.add_child(md)
		"bar":
			var lv := int(line.get("level", 1))
			var lo := int(line.get("floor", 0))
			var hi := maxi(int(line.get("next", 1)), lo + 1)
			var xp := int(line.get("xp", 0))
			var bar := ProgressBar.new()
			bar.show_percentage = false
			bar.min_value = 0
			bar.max_value = hi - lo
			bar.value = clampi(xp - lo, 0, hi - lo)
			bar.custom_minimum_size = Vector2(0, 14)
			var fill := StyleBoxFlat.new()
			fill.bg_color = KTheme.GOLD
			fill.set_corner_radius_all(7)
			var back := StyleBoxFlat.new()
			back.bg_color = Color(KTheme.TEXT, 0.12)
			back.set_corner_radius_all(7)
			bar.add_theme_stylebox_override("fill", fill)
			bar.add_theme_stylebox_override("background", back)
			bar.mouse_filter = Control.MOUSE_FILTER_IGNORE
			_box.add_child(bar)
			_box.add_child(_lbl("Level %d · %d XP to level %d" % [lv, hi - xp, lv + 1], KTheme.MUTED, 15))


# ------------------------------------------------------------------ particles

func _burst(strength: float, accent: Color) -> void:
	for p in _particles:
		if is_instance_valid(p):
			p.queue_free()
	_particles.clear()
	var w := size.x if size.x > 0 else 720.0
	var h := size.y if size.y > 0 else 1280.0
	var colors: Array = [accent, KTheme.GOLD, KTheme.GOOD, Color("5aa9ff"), Color("ff7ab6"), Color("b48cff")]
	var n := int(70 * clampf(strength, 0.5, 4.0))
	match effect:
		"effect:fireworks":
			for i in 3 + int(strength):
				var p := _emitter(n / 2, colors, null)
				p.position = Vector2(randf_range(0.15, 0.85) * w, randf_range(0.15, 0.5) * h)
				p.spread = 180.0
				p.initial_velocity_min = 180.0
				p.initial_velocity_max = 420.0
				p.gravity = Vector2(0, 260)
				p.damping_min = 80.0
				p.damping_max = 140.0
				p.scale_amount_min = 4.0
				p.scale_amount_max = 7.0
				p.texture = _texture("dot")
				p.scale_amount_min = 0.35
				p.scale_amount_max = 0.6
				_start_later(p, 0.25 * i)
		"effect:goldrain":
			var p := _emitter(n, [Color("f2c14e"), Color("ffd977"), Color("e0a526")], _texture("coin"))
			_rain(p, w)
		"effect:hearts":
			var p := _emitter(n, [Color("ff6b8b"), Color("ff9eb5"), Color("ff3d6e")], _texture("heart"))
			p.position = Vector2(w / 2.0, h + 20)
			p.emission_shape = CPUParticles2D.EMISSION_SHAPE_RECTANGLE
			p.emission_rect_extents = Vector2(w / 2.0, 10)
			p.direction = Vector2(0, -1)
			p.spread = 20.0
			p.initial_velocity_min = 300.0
			p.initial_velocity_max = 620.0
			p.gravity = Vector2(0, 120)
			p.scale_amount_min = 0.5
			p.scale_amount_max = 1.0
			_start_later(p, 0.0)
		"effect:stars":
			var p := _emitter(n, [Color("fff4c2"), KTheme.GOLD, Color("bfe3ff")], _texture("star"))
			p.position = Vector2(-20, -20)
			p.emission_shape = CPUParticles2D.EMISSION_SHAPE_RECTANGLE
			p.emission_rect_extents = Vector2(w * 0.6, 10)
			p.direction = Vector2(1, 1).normalized()
			p.spread = 12.0
			p.initial_velocity_min = 500.0
			p.initial_velocity_max = 900.0
			p.gravity = Vector2.ZERO
			p.angular_velocity_min = -360
			p.angular_velocity_max = 360
			p.scale_amount_min = 0.4
			p.scale_amount_max = 0.9
			_start_later(p, 0.0)
		_:
			# Confetti from both lower corners.
			for side in [0, 1]:
				var p := _emitter(n / 2, colors, null)
				p.position = Vector2(w * side, h * 0.85)
				p.direction = Vector2(1 if side == 0 else -1, -1.6).normalized()
				p.spread = 22.0
				p.initial_velocity_min = 700.0
				p.initial_velocity_max = 1300.0
				p.gravity = Vector2(0, 900)
				p.damping_min = 40.0
				p.damping_max = 90.0
				p.angular_velocity_min = -540
				p.angular_velocity_max = 540
				p.scale_amount_min = 7.0
				p.scale_amount_max = 13.0
				_start_later(p, 0.0)


func _rain(p: CPUParticles2D, w: float) -> void:
	p.position = Vector2(w / 2.0, -20)
	p.emission_shape = CPUParticles2D.EMISSION_SHAPE_RECTANGLE
	p.emission_rect_extents = Vector2(w / 2.0, 10)
	p.explosiveness = 0.3
	p.direction = Vector2(0, 1)
	p.spread = 10.0
	p.initial_velocity_min = 200.0
	p.initial_velocity_max = 420.0
	p.gravity = Vector2(0, 600)
	p.angular_velocity_min = -200
	p.angular_velocity_max = 200
	p.scale_amount_min = 0.5
	p.scale_amount_max = 0.9
	p.lifetime = 2.2
	_start_later(p, 0.0)


func _emitter(amount: int, colors: Array, tex: Texture2D) -> CPUParticles2D:
	var p := CPUParticles2D.new()
	p.emitting = false
	p.one_shot = true
	p.amount = maxi(amount, 8)
	p.lifetime = 2.4
	p.explosiveness = 0.92
	p.texture = tex
	var g := Gradient.new()
	g.remove_point(1)
	g.set_color(0, colors[0])
	for i in range(1, colors.size()):
		g.add_point(float(i) / float(colors.size() - 1), colors[i])
	p.color_initial_ramp = g
	var fade := Gradient.new()
	fade.set_color(0, Color(1, 1, 1, 1))
	fade.add_point(0.75, Color(1, 1, 1, 1))
	fade.set_color(fade.get_point_count() - 1, Color(1, 1, 1, 0))
	p.color_ramp = fade
	p.z_index = 95
	add_child(p)
	move_child(p, 1)
	_particles.append(p)
	p.finished.connect(p.queue_free)
	return p


func _start_later(p: CPUParticles2D, delay: float) -> void:
	if delay <= 0.0:
		p.emitting = true
		return
	get_tree().create_timer(delay).timeout.connect(func():
		if is_instance_valid(p):
			p.emitting = true)


## Small particle pictures drawn once in code.
static func _texture(kind: String) -> Texture2D:
	if _textures.has(kind):
		return _textures[kind]
	var s := 32
	var img := Image.create(s, s, false, Image.FORMAT_RGBA8)
	for y in s:
		for x in s:
			var u := (x + 0.5) / s * 2.0 - 1.0
			var v := (y + 0.5) / s * 2.0 - 1.0
			var a := 0.0
			match kind:
				"dot":
					a = clampf(1.0 - sqrt(u * u + v * v), 0.0, 1.0) * 1.6
				"coin":
					var r := sqrt(u * u + v * v)
					a = 1.0 if r < 0.9 else 0.0
					if r < 0.62 and r > 0.5:
						a = 0.7
				"heart":
					var hx := u * 1.2
					var hy := -v * 1.2 + 0.25
					var q := hx * hx + hy * hy - 1.0
					a = 1.0 if q * q * q - hx * hx * hy * hy * hy < 0.0 else 0.0
				"star":
					var ang := atan2(v, u)
					var r2 := sqrt(u * u + v * v)
					var k := 0.5 + 0.45 * pow(abs(cos(2.5 * ang)), 3.0)
					a = 1.0 if r2 < k * 0.95 else 0.0
			img.set_pixel(x, y, Color(1, 1, 1, clampf(a, 0.0, 1.0)))
	var tex := ImageTexture.create_from_image(img)
	_textures[kind] = tex
	return tex


# ------------------------------------------------------------------ sounds

func _play_sound(id: String) -> void:
	if id == "sound:off" or sound == "sound:off":
		return
	_player.stream = _sound(id)
	_player.play()


## Short sounds synthesised once (16-bit mono PCM).
static func _sound(id: String) -> AudioStreamWAV:
	if _sounds.has(id):
		return _sounds[id]
	var rate := 22050
	var notes: Array = []   # [start s, freq, length s, kind]
	match id:
		"sound:coins":
			notes = [[0.0, 1975.5, 0.18, "bell"], [0.07, 2637.0, 0.35, "bell"], [0.16, 3135.9, 0.4, "bell"]]
		"sound:fanfare":
			notes = [[0.0, 392.0, 0.14, "brass"], [0.13, 523.3, 0.14, "brass"], [0.26, 659.3, 0.14, "brass"], [0.39, 784.0, 0.55, "brass"], [0.39, 523.3, 0.55, "brass"]]
		_:
			notes = [[0.0, 1046.5, 0.5, "bell"], [0.09, 1318.5, 0.5, "bell"], [0.18, 1568.0, 0.7, "bell"]]
	var total := 0.0
	for n in notes:
		total = maxf(total, n[0] + n[2])
	var count := int(total * rate) + 1
	var buf := PackedFloat32Array()
	buf.resize(count)
	for n in notes:
		var start := int(n[0] * rate)
		var length := int(n[2] * rate)
		for i in length:
			var t := float(i) / rate
			var v := 0.0
			if n[3] == "bell":
				v = (sin(TAU * n[1] * t) + 0.35 * sin(TAU * n[1] * 2.76 * t)) * exp(-t * 7.0)
			else:
				var ph := fmod(n[1] * t, 1.0)
				v = (0.6 * (1.0 if ph < 0.5 else -1.0) + 0.4 * sin(TAU * n[1] * t)) * minf(1.0, t * 60.0) * (1.0 - float(i) / length) * 0.5
			if start + i < count:
				buf[start + i] += v * 0.3
	var bytes := PackedByteArray()
	bytes.resize(count * 2)
	for i in count:
		bytes.encode_s16(i * 2, int(clampf(buf[i], -1.0, 1.0) * 32000.0))
	var w := AudioStreamWAV.new()
	w.format = AudioStreamWAV.FORMAT_16_BITS
	w.mix_rate = rate
	w.stereo = false
	w.data = bytes
	_sounds[id] = w
	return w


# ------------------------------------------------------------------ drawn icons

## A treasure chest drawn in the tier's colour. Wobbles while `shake` is on.
class ChestIcon extends Control:
	var tier := "common"
	var shake := false
	var _t := 0.0

	func _ready() -> void:
		mouse_filter = Control.MOUSE_FILTER_IGNORE
		set_process(shake)

	func _process(delta: float) -> void:
		_t += delta
		if _t > 1.2:
			set_process(false)
			_t = 0.0
		queue_redraw()

	func _draw() -> void:
		var col: Color = Celebration.TIER_COLORS.get(tier, Color.WHITE)
		var h := size.y
		var w := h * 1.25
		var o := Vector2((size.x - w) / 2.0, 0)
		var ang := sin(_t * 40.0) * 0.08 * (1.0 - _t / 1.2) if shake else 0.0
		draw_set_transform(o + Vector2(w / 2, h), ang, Vector2.ONE)
		var base := Rect2(-w / 2, -h * 0.62, w, h * 0.62)
		var lid := Rect2(-w / 2, -h * 0.95, w, h * 0.36)
		draw_rect(Rect2(base.position + Vector2(4, 6), base.size), Color(0, 0, 0, 0.25))
		draw_rect(base, col.darkened(0.35))
		draw_rect(lid, col.darkened(0.15))
		draw_rect(Rect2(-w / 2, -h * 0.62, w, h * 0.07), col.lightened(0.3))
		for x in [-w / 2 + w * 0.12, w / 2 - w * 0.12 - w * 0.08]:
			draw_rect(Rect2(x, -h * 0.95, w * 0.08, h * 0.95), col.lightened(0.2))
		draw_rect(Rect2(-w * 0.08, -h * 0.66, w * 0.16, h * 0.2), Color("2a2438"))
		draw_circle(Vector2(0, -h * 0.56), h * 0.035, col.lightened(0.5))
		if tier in ["epic", "legendary"]:
			for i in 6:
				var a := TAU * i / 6.0 + _t
				draw_line(Vector2(0, -h * 0.8) + Vector2(cos(a), sin(a)) * h * 0.55, Vector2(0, -h * 0.8) + Vector2(cos(a), sin(a)) * h * 0.7, Color(col, 0.7), 3.0)
		draw_set_transform(Vector2.ZERO, 0.0, Vector2.ONE)


## A medal: ribbon and disc in bronze, silver or gold (grey when not earned yet).
class Medal extends Control:
	var tier := 1
	var letter := ""

	func _ready() -> void:
		mouse_filter = Control.MOUSE_FILTER_IGNORE

	func _draw() -> void:
		var col: Color = Celebration.MEDAL_COLORS[clampi(tier, 0, 3)]
		var r := minf(size.y * 0.3, size.x * 0.36)
		var c := Vector2(size.x / 2.0, size.y - r - 2)
		var rib := Color("5aa9ff") if tier > 0 else Color("4a4658")
		draw_colored_polygon(PackedVector2Array([c + Vector2(-r * 0.9, -r * 2.2), c + Vector2(-r * 0.2, -r * 2.2), c + Vector2(r * 0.25, -r * 0.6), c + Vector2(-r * 0.45, -r * 0.6)]), rib.darkened(0.2))
		draw_colored_polygon(PackedVector2Array([c + Vector2(r * 0.9, -r * 2.2), c + Vector2(r * 0.2, -r * 2.2), c + Vector2(-r * 0.25, -r * 0.6), c + Vector2(r * 0.45, -r * 0.6)]), rib)
		draw_circle(c + Vector2(2, 3), r, Color(0, 0, 0, 0.3))
		draw_circle(c, r, col.darkened(0.25))
		draw_circle(c, r * 0.78, col)
		var pts := PackedVector2Array()
		for i in 10:
			var a := -PI / 2 + TAU * i / 10.0
			var rr := r * (0.5 if i % 2 == 0 else 0.22)
			pts.append(c + Vector2(cos(a), sin(a)) * rr)
		draw_colored_polygon(pts, col.lightened(0.45) if tier > 0 else col.lightened(0.15))
