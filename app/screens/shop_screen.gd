extends Node
## The Shop tab: chests to open, Boon cards to play, rewards you bought (to enjoy or claim),
## the Collector's holds, your own shop (real-life rewards, game time, in-game claims) and
## cosmetics bought with Shards. Built into the main screen's content column; all rules live in
## the Rust core (KweztCore.rewards).

const KTheme := preload("res://ui/kwezt_theme.gd")
const Charts := preload("res://ui/charts.gd")
const Icons := preload("res://ui/icons/icons.gd")
const KIND_NAMES := {"real": "Real-life reward", "playtime": "Game time", "game": "In-game claim"}

var main: Node
var summary := {}
var shop := {}
var editing := {}     # the shop item being edited ({} = none, {"id": ""} = new)


func setup(m: Node) -> void:
	main = m
	main.content.add_child(self)
	editing = main.shop_editing
	summary = main.rewards_call("summary")
	shop = main.rewards_call("shop")
	_build()


func _build() -> void:
	_treasury()
	_chests()
	_cards()
	_inventory()
	_shop_list()
	if not editing.is_empty():
		_editor()
	_cosmetics()


func _rebuild() -> void:
	main._refresh()


func _row(parent: Control) -> HBoxContainer:
	var r := HBoxContainer.new()
	r.add_theme_constant_override("separation", 10)
	parent.add_child(r)
	return r


## A short status word at the end of a row (never wraps: a wrapping label in a row can be
## squeezed to one letter per line).
func _tag(text: String, color: Color, fs := 16) -> Label:
	var l: Label = main._label(text, color, fs)
	l.autowrap_mode = TextServer.AUTOWRAP_OFF
	return l


func _grow(c: Control) -> Control:
	c.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	return c


# ------------------------------------------------------------------ cards

func _treasury() -> void:
	var c: VBoxContainer = main._card("Treasury", "Favor buys rewards. Shards (from chests) buy cosmetics. Every Favor point you ever earned is XP for your level.")
	var r := _row(c)
	var badge := Charts.LevelBadge.new()
	badge.custom_minimum_size = Vector2(84, 84)
	var lo := int(summary.get("floor", 0))
	var hi := maxi(int(summary.get("next", 1)), lo + 1)
	badge.setup(int(summary.get("level", 1)), float(int(summary.get("xp", 0)) - lo) / float(hi - lo), summary.get("equipped", {}).get("frame"))
	r.add_child(badge)
	var col := VBoxContainer.new()
	_grow(col)
	r.add_child(col)
	var title := str(summary.get("level_title", ""))
	if summary.get("title") != null:
		title += " · " + str(summary["title"])
	col.add_child(main._label(title, KTheme.GOLD, 22))
	col.add_child(main._label("%d Favor   ·   %d Shards%s" % [int(summary.get("favor", 0)), int(summary.get("shards", 0)),
		("   ·   %d Debt" % int(summary["debt"])) if int(summary.get("debt", 0)) > 0 else ""], KTheme.TEXT, 18))
	col.add_child(main._label("%d XP to level %d" % [hi - int(summary.get("xp", 0)), int(summary.get("level", 1)) + 1], KTheme.MUTED, 15))
	var fx: Array[String] = []
	if summary.get("bounty_title") != null:
		fx.append("Today's bounty: %s (+50 %%)" % summary["bounty_title"])
	if int(summary.get("combo", 0)) > 0:
		var left := int((float(summary.get("combo_until_ms", 0)) - float(main.core.now_ms())) / 60000.0)
		fx.append("Combo x%d: finish another task within %d min for +%d %%" % [int(summary["combo"]) + 1, maxi(left, 1), mini(10 * int(summary["combo"]), 50)])
	if int(summary.get("momentum", 0)) > 0:
		fx.append("Momentum: +50 %% on your next %d tasks" % int(summary["momentum"]))
	if int(summary.get("double", 0)) > 0:
		fx.append("Double up: your next task pays double")
	for f in fx:
		c.add_child(main._label("▸ " + f, KTheme.GOOD, 16))
	if summary.get("price_up", false):
		c.add_child(main._label("Debt of 100 or more: Favor prices are 25 % higher until you pay it down.", KTheme.BAD, 15))
	if int(summary.get("held", 0)) > 0:
		c.add_child(main._label("The Collector is holding %d of your rewards. See below." % int(summary["held"]), KTheme.BAD, 15))


func _chests() -> void:
	var chests: Array = summary.get("chests", [])
	if chests.is_empty():
		var c0: VBoxContainer = main._card("Chests", "Every finished task drops a chest. Bigger tasks drop better ones: common, rare, epic, legendary.")
		c0.add_child(main._label("No chests waiting. Finish a task to get one!", KTheme.MUTED, 16))
		return
	var c: VBoxContainer = main._card("Chests waiting: %d" % chests.size(), "Tap a chest to open it. Inside: Favor, Shards and sometimes a Boon card.")
	var flow := HFlowContainer.new()
	flow.add_theme_constant_override("h_separation", 10)
	flow.add_theme_constant_override("v_separation", 10)
	c.add_child(flow)
	for ch in chests.slice(0, 24):
		var b := Button.new()
		b.custom_minimum_size = Vector2(110, 120)
		b.tooltip_text = "%s chest%s" % [str(ch.get("tier")).capitalize(), (": " + str(ch.get("source"))) if str(ch.get("source", "")) != "" else ""]
		var v := VBoxContainer.new()
		v.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
		v.mouse_filter = Control.MOUSE_FILTER_IGNORE
		b.add_child(v)
		var icon := Celebration.ChestIcon.new()
		icon.tier = str(ch.get("tier", "common"))
		icon.custom_minimum_size = Vector2(0, 70)
		v.add_child(icon)
		var l: Label = main._label(str(ch.get("tier")).capitalize(), Celebration.TIER_COLORS.get(icon.tier, KTheme.TEXT), 15)
		l.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		l.mouse_filter = Control.MOUSE_FILTER_IGNORE
		v.add_child(l)
		b.pressed.connect(_open.bind(str(ch["id"])))
		flow.add_child(b)
	if chests.size() > 1:
		var all: Button = main._button("Open all %d" % chests.size(), "Open every waiting chest at once.", _open.bind(""))
		all.icon = Icons.CHEST
		c.add_child(all)


func _open(id: String) -> void:
	var r: Dictionary = main.rewards_call("open", {} if id.is_empty() else {"chest": id})
	if not r.get("ok", false):
		main._flash(str(r.get("error", "Could not open")), KTheme.BAD)
		return
	main.celebration.chest_moment(r)
	main.check_badges()
	_rebuild()


func _cards() -> void:
	var hand: Array = summary.get("hand", [])
	if hand.is_empty():
		return
	var c: VBoxContainer = main._card("Boon cards: %d" % hand.size(), "Cards come from chests. Play one when it helps most.")
	for card in hand:
		var p := PanelContainer.new()
		p.add_theme_stylebox_override("panel", KTheme.box(KTheme.RAISED, 12, KTheme.GOLD, 1, 14, 10))
		c.add_child(p)
		var r := HBoxContainer.new()
		r.add_theme_constant_override("separation", 10)
		p.add_child(r)
		var col := VBoxContainer.new()
		_grow(col)
		r.add_child(col)
		col.add_child(main._label(str(card.get("name")), KTheme.GOLD, 19))
		col.add_child(main._label(str(card.get("desc")), KTheme.TEXT, 15))
		if str(card.get("kind")) == "coupon":
			col.add_child(main._label("Use it from a shop item's Coupon button.", KTheme.MUTED, 14))
		else:
			var play: Button = main._button("Play", "Play this card now.", _play.bind(str(card["id"])))
			play.icon = Icons.STAR
			r.add_child(play)


func _play(id: String) -> void:
	var r: Dictionary = main.rewards_call("play", {"card": id})
	if not r.get("ok", false):
		main._flash(str(r.get("error", "Could not play")), KTheme.BAD)
		return
	main.celebration.simple_moment("Card played!", str(r.get("message", "")))
	main.check_badges()
	_rebuild()


func _inventory() -> void:
	var inv: Array = shop.get("inventory", [])
	var ready := inv.filter(func(o): return o.get("state") in ["ready", "held"])
	var gone := inv.filter(func(o): return o.get("state") == "destroyed").slice(0, 3)
	if ready.is_empty() and gone.is_empty():
		return
	var c: VBoxContainer = main._card("Your rewards", "Things you bought. Enjoy them for real, then tap Enjoyed (or Claimed for in-game gifts).")
	var now := float(main.core.now_ms())
	for o in ready:
		var r := _row(c)
		var col := VBoxContainer.new()
		_grow(col)
		r.add_child(col)
		col.add_child(main._label(str(o.get("name")), KTheme.TEXT, 18))
		if o.get("state") == "held":
			var hours := maxi(1, int((float(o.get("hold_until_ms", 0)) - now) / 3600000.0))
			col.add_child(main._label("The Collector took this because you missed \"%s\". Finish that task, or pay %d Favor, within %d h, or it is destroyed." % [o.get("hold_task", ""), int(o.get("ransom", 0)), hours], KTheme.BAD, 14))
			r.add_child(main._button("Pay %d" % int(o.get("ransom", 0)), "Pay the ransom and get it back now.", _ransom.bind(str(o["id"]))))
		else:
			col.add_child(main._label(KIND_NAMES.get(o.get("kind"), ""), KTheme.MUTED, 14))
			r.add_child(main._button("Claimed ✓" if o.get("kind") == "game" else "Enjoyed ✓", "Mark it as enjoyed. It counts for the Treat yourself badge.", _redeem.bind(str(o["id"]))))
	for o in gone:
		c.add_child(main._label("Destroyed by the Collector: %s" % o.get("name"), KTheme.MUTED, 14))


func _redeem(id: String) -> void:
	var r: Dictionary = main.rewards_call("redeem", {"bought": id})
	if r.get("ok", false):
		main.celebration.simple_moment("Enjoy it!", "You earned %s." % r.get("name", "it"))
		main.check_badges()
	else:
		main._flash(str(r.get("error", "")), KTheme.BAD)
	_rebuild()


func _ransom(id: String) -> void:
	var r: Dictionary = main.rewards_call("ransom", {"bought": id})
	if r.get("ok", false):
		main.celebration.simple_moment("Back from the Collector", "%s is yours again." % r.get("name", ""))
	else:
		main._flash(str(r.get("error", "")), KTheme.BAD)
	_rebuild()


func _coupon_id() -> String:
	for card in summary.get("hand", []):
		if str(card.get("kind")) == "coupon":
			return str(card["id"])
	return ""


func _shop_list() -> void:
	var c: VBoxContainer = main._card("Shop", "Your own rewards. Add what motivates you: treats, outings, game time. Prices are in Favor.")
	var items: Array = shop.get("items", [])
	var favor := int(shop.get("favor", 0))
	var coupon := _coupon_id()
	for kind in ["real", "playtime", "game"]:
		var of_kind := items.filter(func(i): return i.get("kind") == kind)
		if of_kind.is_empty():
			continue
		c.add_child(main._label({"real": "Real life", "playtime": "Game time", "game": "In your games"}[kind], KTheme.MUTED, 16))
		for it in of_kind:
			var r := _row(c)
			var col := VBoxContainer.new()
			_grow(col)
			r.add_child(col)
			col.add_child(main._label(str(it.get("name")), KTheme.TEXT, 18))
			if str(it.get("note", "")) != "":
				col.add_child(main._label(str(it["note"]), KTheme.MUTED, 14))
			var price := int(it.get("price", 0))
			var buy: Button = main._button("%d" % price, "Buy it for %d Favor. You have %d Favor." % [price, favor], _buy.bind(str(it["id"]), ""))
			buy.icon = Icons.COINS
			if price > favor:
				buy.modulate = Color(1, 1, 1, 0.55)
			r.add_child(buy)
			if coupon != "" and price <= 100:
				r.add_child(main._button("Coupon", "Use your Coupon card: free.", _buy.bind(str(it["id"]), coupon)))
			if not str(it["id"]).begins_with("boon:"):  # game boons come from boon packs, not the shop list
				var ed: Button = main._button("✎", "Change or delete this reward.", func(): editing = it.duplicate(); _rebuild_keep_edit())
				ed.custom_minimum_size = Vector2(48, 48)
				r.add_child(ed)
	c.add_child(main._button("+ Add a reward", "Add your own reward with a price.", func(): editing = {"id": "", "kind": "real", "cost": 100, "name": "", "note": "", "minutes": 30}; _rebuild_keep_edit()))


func _rebuild_keep_edit() -> void:
	var e := editing
	main.shop_editing = e
	main._refresh()


func _buy(id: String, coupon: String) -> void:
	var arg := {"item": id}
	if coupon != "":
		arg["coupon"] = coupon
	var r: Dictionary = main.rewards_call("buy", arg)
	if not r.get("ok", false):
		main._flash(str(r.get("error", "Could not buy")), KTheme.BAD)
		main.celebration.simple_moment("Not yet", str(r.get("error", "")), KTheme.BAD)
		return
	var sub := "Enjoy it, then tap Enjoyed under Your rewards."
	match str(r.get("kind")):
		"playtime": sub = "%d minutes added to your game time." % int(r.get("minutes", 0))
		"game": sub = "Claim it in your game, then tap Claimed."
		"digital": sub = "Equip it below."
	main.celebration.simple_moment("Bought: %s" % r.get("name", ""), sub)
	_rebuild()


func _editor() -> void:
	var c: VBoxContainer = main._card("New reward" if str(editing.get("id", "")) == "" else "Change reward", "Name, kind and price in Favor. Game time also needs minutes.")
	var name := LineEdit.new()
	name.placeholder_text = "e.g. Cinema evening"
	name.text = str(editing.get("name", ""))
	name.custom_minimum_size = Vector2(0, 48)
	c.add_child(name)
	var kind := OptionButton.new()
	for k in ["real", "playtime", "game"]:
		kind.add_item(KIND_NAMES[k])
	kind.selected = maxi(0, ["real", "playtime", "game"].find(str(editing.get("kind", "real"))))
	kind.custom_minimum_size = Vector2(0, 48)
	c.add_child(kind)
	var r := _row(c)
	r.add_child(_grow(main._label("Price (Favor)", KTheme.MUTED, 16)))
	var cost := SpinBox.new()
	cost.min_value = 0
	cost.max_value = 100000
	cost.step = 10
	cost.value = int(editing.get("cost", 100))
	cost.custom_minimum_size = Vector2(140, 48)
	r.add_child(cost)
	var r2 := _row(c)
	r2.add_child(_grow(main._label("Minutes (game time)", KTheme.MUTED, 16)))
	var mins := SpinBox.new()
	mins.min_value = 0
	mins.max_value = 1440
	mins.step = 5
	mins.value = int(editing.get("minutes", 30))
	mins.custom_minimum_size = Vector2(140, 48)
	r2.add_child(mins)
	var note := LineEdit.new()
	note.placeholder_text = "Note (optional)"
	note.text = str(editing.get("note", ""))
	note.custom_minimum_size = Vector2(0, 48)
	c.add_child(note)
	c.add_child(main._label("Tip: price it by effort. An easy task pays about 10 Favor, a hard one-hour task about 40.", KTheme.MUTED, 14))
	var b := _row(c)
	b.add_child(main._button("Save", "Save this reward to your shop (syncs to your devices).", func():
		if name.text.strip_edges().is_empty():
			main._flash("Give the reward a name", KTheme.BAD)
			return
		var k: String = ["real", "playtime", "game"][kind.selected]
		var item := {"id": str(editing.get("id", "")), "name": name.text.strip_edges(), "kind": k, "cost": int(cost.value), "minutes": int(mins.value) if k == "playtime" else 0, "note": note.text.strip_edges()}
		if item["id"] == "":
			item["id"] = "r%d" % int(main.core.now_ms())
		_save_item(item, false)))
	if str(editing.get("id", "")) != "":
		b.add_child(main._button("Delete", "Remove this reward from the shop. Rewards you already bought stay.", func(): _save_item(editing, true)))
	b.add_child(main._button("Cancel", "Close without saving.", func(): editing = {}; main.shop_editing = {}; main._refresh()))


func _save_item(item: Dictionary, delete: bool) -> void:
	var list: Array = []
	var found := false
	for it in shop.get("items", []):
		var clean := {"id": it["id"], "name": it["name"], "kind": it["kind"], "cost": int(it["cost"]), "minutes": int(it.get("minutes", 0)), "note": it.get("note", "")}
		if it["id"] == item["id"]:
			found = true
			if delete:
				continue
			clean = item
		list.append(clean)
	if not found and not delete:
		list.append(item)
	var r: Dictionary = main.rewards_call("save_shop", {"items": list})
	if not r.get("ok", false):
		main._flash(str(r.get("error", "")), KTheme.BAD)
	editing = {}
	main.shop_editing = {}
	main._refresh()


func _cosmetics() -> void:
	var c: VBoxContainer = main._card("Cosmetics", "Bought with Shards from chests. Yours forever: equipped cosmetics are never taken.")
	var eq: Dictionary = shop.get("equipped", {})
	var shards := int(shop.get("shards", 0))
	for slot in ["effect", "sound", "title", "frame"]:
		c.add_child(main._label({"effect": "Celebration effect", "sound": "Celebration sound", "title": "Title", "frame": "Level badge frame"}[slot], KTheme.MUTED, 16))
		for x in shop.get("cosmetics", []).filter(func(x): return x.get("slot") == slot):
			var r := _row(c)
			var col := VBoxContainer.new()
			_grow(col)
			r.add_child(col)
			col.add_child(main._label(str(x.get("name")), KTheme.TEXT, 17))
			col.add_child(main._label(str(x.get("note")), KTheme.MUTED, 13))
			var is_eq: bool = eq.get(slot) == x["id"]
			if x.get("owned", false):
				if is_eq:
					if slot in ["title", "frame"]:
						r.add_child(main._button("Equipped ✓", "Tap to take it off.", _equip.bind(slot, null)))
					else:
						r.add_child(_tag("Equipped ✓", KTheme.GOOD))
				else:
					r.add_child(main._button("Equip", "Use this one.", _equip.bind(slot, x["id"])))
				if slot in ["effect", "sound"]:
					r.add_child(main._button("▶", "Preview.", _preview.bind(slot, str(x["id"]))))
			elif x.get("locked", false):
				r.add_child(_tag("Level %d" % int(x.get("level", 1)), KTheme.MUTED))
			else:
				var b: Button = main._button("%d Shards" % int(x.get("price", 0)), "Buy with Shards. You have %d." % shards, _buy.bind(str(x["id"]), ""))
				if int(x.get("price", 0)) > shards:
					b.modulate = Color(1, 1, 1, 0.55)
				r.add_child(b)


func _equip(slot: String, id) -> void:
	var r: Dictionary = main.rewards_call("equip", {"slot": slot, "id": id})
	if not r.get("ok", false):
		main._flash(str(r.get("error", "")), KTheme.BAD)
	main.apply_equipped()
	_rebuild()


func _preview(slot: String, id: String) -> void:
	var c: Celebration = main.celebration
	var old_e := c.effect
	var old_s := c.sound
	if slot == "effect":
		c.effect = id
	else:
		c.sound = id
	c.simple_moment("Preview", "This is how it looks and sounds.")
	await get_tree().create_timer(0.3).timeout
	c.effect = old_e
	c.sound = old_s
