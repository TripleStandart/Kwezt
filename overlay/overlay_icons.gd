class_name OverlayIcons
## Small line icons for the overlay, drawn from SVG at run time (no image files to ship).
## White on transparent; tint with `modulate`. Reusable: copy this file into any Godot 4 project
## and call `OverlayIcons.texture("lock", 18)`.

const HEAD := "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24' fill='none' stroke='#fff' stroke-width='2' stroke-linecap='round' stroke-linejoin='round'>"

const SHAPES := {
	# Favor: a four-point sparkle.
	"favor": "<path d='M12 2 L14.2 9.8 L22 12 L14.2 14.2 L12 22 L9.8 14.2 L2 12 L9.8 9.8 Z' fill='#fff'/>",
	# Debt: two chain links.
	"debt": "<path d='M10 14 a4 4 0 0 1 0-5.6 l2.4-2.4 a4 4 0 0 1 5.6 5.6 l-1.2 1.2'/><path d='M14 10 a4 4 0 0 1 0 5.6 l-2.4 2.4 a4 4 0 0 1-5.6-5.6 l1.2-1.2'/>",
	"lock": "<rect x='4' y='11' width='16' height='10' rx='2'/><path d='M8 11 V7 a4 4 0 0 1 8 0 v4'/>",
	"unlock": "<rect x='4' y='11' width='16' height='10' rx='2'/><path d='M8 11 V7 a4 4 0 0 1 7.5-2'/>",
	# Combo: a lightning bolt.
	"bolt": "<path d='M13 2 L4 14 h7 l-1 8 9-12 h-7 Z' fill='#fff'/>",
	# Bounty: a target.
	"target": "<circle cx='12' cy='12' r='9'/><circle cx='12' cy='12' r='5'/><circle cx='12' cy='12' r='1.5' fill='#fff'/>",
	"cards": "<rect x='3' y='6' width='11' height='15' rx='2'/><path d='M8 3 h10 a2 2 0 0 1 2 2 v13'/>",
	"crown": "<path d='M3 18 L4 7 L9 11 L12 5 L15 11 L20 7 L21 18 Z'/>",
	"clock": "<circle cx='12' cy='12' r='9'/><path d='M12 7 v5 l3 2'/>",
	"check": "<circle cx='12' cy='12' r='9'/><path d='M8 12.5 l2.5 2.5 L16 9.5'/>",
	"dot": "<circle cx='12' cy='12' r='4' fill='#fff' stroke='none'/>",
	"alert": "<circle cx='12' cy='12' r='9'/><path d='M12 7 v6'/><circle cx='12' cy='16.5' r='0.6' fill='#fff'/>",
	"gift": "<rect x='3' y='8' width='18' height='4' rx='1'/><path d='M5 12 v9 h14 v-9'/><path d='M12 8 v13'/><path d='M12 8 c-2-4-6-4-6-1 c0 1 1 1 6 1 c5 0 6 0 6-1 c0-3-4-3-6 1'/>",
	"gamepad": "<rect x='2' y='7' width='20' height='11' rx='5'/><path d='M7 10.5 v4 M5 12.5 h4'/><circle cx='15.5' cy='11.5' r='1' fill='#fff'/><circle cx='18' cy='14' r='1' fill='#fff'/>",
	"flag": "<path d='M5 21 V4'/><path d='M5 4 h11 l-2 4 2 4 H5'/>",
}

static var _cache := {}


## A texture of the named icon, `px` pixels square (crisp at that size).
static func texture(name: String, px: int = 18) -> Texture2D:
	var key := "%s@%d" % [name, px]
	if _cache.has(key):
		return _cache[key]
	var img := Image.new()
	var svg: String = HEAD + str(SHAPES.get(name, SHAPES["dot"])) + "</svg>"
	if img.load_svg_from_string(svg, px / 24.0) != OK:
		return null
	var tex := ImageTexture.create_from_image(img)
	_cache[key] = tex
	return tex


## A ready TextureRect for a row: the icon tinted, not taking mouse clicks.
static func rect(name: String, px: int, color: Color) -> TextureRect:
	var r := TextureRect.new()
	r.texture = texture(name, px)
	r.modulate = color
	r.stretch_mode = TextureRect.STRETCH_KEEP_CENTERED
	r.custom_minimum_size = Vector2(px, px)
	r.mouse_filter = Control.MOUSE_FILTER_IGNORE
	return r


## Which icon fits a banner kind.
static func for_kind(kind: String) -> String:
	match kind:
		"done":
			return "check"
		"bonus":
			return "gift"
		"bane":
			return "lock"
		_:
			return "flag"
