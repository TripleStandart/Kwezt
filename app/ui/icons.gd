extends RefCounted
## Small flat icons drawn in code (no image files, no emoji fonts needed): each icon is a few
## shapes in a -1..1 box, rasterised once with smooth edges and cached. Works on every platform
## the app runs on, and follows any colour.
##
##   button.icon = Icons.tex("flame", 28, Color("f2b84b"))
##   button.expand_icon = false
##
## Shapes: ["c", x, y, r] circle · ["ring", x, y, r, width] · ["r", x0, y0, x1, y1] rectangle ·
## ["rr", x0, y0, x1, y1, radius] rounded rectangle · ["p", [x, y, x, y, ...]] polygon ·
## ["l", x0, y0, x1, y1, width] line. A shape whose name starts with "-" cuts out.

const SHAPES := {
	"sun": [["c", 0, 0, 0.42], ["l", 0, -0.95, 0, -0.62, 0.14], ["l", 0, 0.62, 0, 0.95, 0.14], ["l", -0.95, 0, -0.62, 0, 0.14], ["l", 0.62, 0, 0.95, 0, 0.14],
		["l", -0.67, -0.67, -0.45, -0.45, 0.14], ["l", 0.45, 0.45, 0.67, 0.67, 0.14], ["l", -0.67, 0.67, -0.45, 0.45, 0.14], ["l", 0.45, -0.45, 0.67, -0.67, 0.14]],
	"calendar": [["rr", -0.85, -0.7, 0.85, 0.85, 0.16], ["-r", -0.68, -0.28, 0.68, 0.7], ["r", -0.5, -0.12, -0.2, 0.15], ["r", 0.2, -0.12, 0.5, 0.15], ["r", -0.5, 0.3, -0.2, 0.55],
		["l", -0.45, -0.95, -0.45, -0.6, 0.16], ["l", 0.45, -0.95, 0.45, -0.6, 0.16]],
	"list": [["c", -0.72, -0.6, 0.13], ["c", -0.72, 0, 0.13], ["c", -0.72, 0.6, 0.13], ["l", -0.4, -0.6, 0.85, -0.6, 0.16], ["l", -0.4, 0, 0.85, 0, 0.16], ["l", -0.4, 0.6, 0.85, 0.6, 0.16]],
	"flame": [["p", [0.0, -0.95, 0.45, -0.3, 0.62, 0.25, 0.4, 0.75, 0.0, 0.92, -0.4, 0.75, -0.62, 0.25, -0.4, -0.15, -0.2, 0.05, -0.15, -0.45]],
		["-p", [0.0, 0.05, 0.22, 0.4, 0.25, 0.65, 0.0, 0.78, -0.25, 0.65, -0.2, 0.38]]],
	"clock": [["ring", 0, 0, 0.82, 0.16], ["l", 0, 0, 0, -0.5, 0.15], ["l", 0, 0, 0.38, 0.22, 0.15]],
	"chest": [["rr", -0.9, -0.55, 0.9, -0.05, 0.25], ["r", -0.9, 0.0, 0.9, 0.8], ["-r", -0.9, -0.08, 0.9, 0.04], ["-rr", -0.16, -0.18, 0.16, 0.22, 0.06], ["c", 0, 0.02, 0.07]],
	"chart": [["r", -0.85, 0.2, -0.45, 0.85], ["r", -0.2, -0.3, 0.2, 0.85], ["r", 0.45, -0.85, 0.85, 0.85]],
	"dots": [["c", -0.62, 0, 0.17], ["c", 0, 0, 0.17], ["c", 0.62, 0, 0.17]],
	"shield": [["p", [0.0, -0.92, 0.78, -0.62, 0.7, 0.15, 0.0, 0.92, -0.7, 0.15, -0.78, -0.62]], ["-p", [0.0, -0.66, 0.52, -0.46, 0.46, 0.08, 0.0, 0.62, 0.0, -0.66]]],
	"leaf": [["p", [-0.75, 0.75, -0.7, 0.0, -0.35, -0.55, 0.3, -0.85, 0.85, -0.85, 0.75, -0.2, 0.4, 0.4, -0.15, 0.7]], ["-l", -0.75, 0.75, 0.45, -0.45, 0.09]],
	"star": [["p", [0.0, -0.95, 0.24, -0.32, 0.92, -0.3, 0.38, 0.12, 0.58, 0.8, 0.0, 0.4, -0.58, 0.8, -0.38, 0.12, -0.92, -0.3, -0.24, -0.32]]],
	"heart": [["c", -0.38, -0.25, 0.42], ["c", 0.38, -0.25, 0.42], ["p", [-0.78, -0.1, 0.78, -0.1, 0.0, 0.85]]],
	"wave": [["l", -0.9, 0.1, -0.5, -0.3, 0.16], ["l", -0.5, -0.3, -0.1, 0.1, 0.16], ["l", -0.1, 0.1, 0.3, -0.3, 0.16], ["l", 0.3, -0.3, 0.7, 0.1, 0.16], ["l", -0.9, 0.6, 0.9, 0.6, 0.12]],
	"plus": [["l", 0, -0.75, 0, 0.75, 0.22], ["l", -0.75, 0, 0.75, 0, 0.22]],
	"minus": [["l", -0.75, 0, 0.75, 0, 0.22]],
	"check": [["l", -0.75, 0.0, -0.25, 0.5, 0.2], ["l", -0.25, 0.5, 0.8, -0.55, 0.2]],
	"trophy": [["p", [-0.6, -0.85, 0.6, -0.85, 0.5, -0.1, 0.0, 0.25, -0.5, -0.1]], ["ring", -0.62, -0.45, 0.28, 0.12], ["ring", 0.62, -0.45, 0.28, 0.12], ["r", -0.1, 0.2, 0.1, 0.6], ["rr", -0.5, 0.58, 0.5, 0.85, 0.08]],
	"coin": [["c", 0, 0, 0.85], ["-ring", 0, 0, 0.6, 0.1], ["-r", -0.08, -0.35, 0.08, 0.35]],
	"undo": [["ring", 0.1, 0.1, 0.62, 0.17], ["-r", -1, -1, 0.1, 0.1], ["p", [-0.95, 0.1, -0.2, 0.1, -0.57, 0.62]]],
	"gear": [["c", 0, 0, 0.62], ["-c", 0, 0, 0.26], ["r", -0.15, -0.92, 0.15, 0.92], ["r", -0.92, -0.15, 0.92, 0.15], ["l", -0.62, -0.62, 0.62, 0.62, 0.3], ["l", -0.62, 0.62, 0.62, -0.62, 0.3], ["-c", 0, 0, 0.26]],
	"ban": [["ring", 0, 0, 0.8, 0.18], ["l", -0.55, -0.55, 0.55, 0.55, 0.18]],
}

static var _cache := {}


## The icon `name` as a texture `px` pixels square in `color`.
static func tex(name: String, px := 28, color := Color.WHITE) -> Texture2D:
	var key := "%s/%d/%s" % [name, px, color.to_html()]
	if _cache.has(key):
		return _cache[key]
	var shapes: Array = SHAPES.get(name, SHAPES["dots"])
	var img := Image.create(px, px, false, Image.FORMAT_RGBA8)
	var ss := 3   # 3x3 samples per pixel for smooth edges
	for y in px:
		for x in px:
			var hits := 0
			for sy in ss:
				for sx in ss:
					var u := ((x + (sx + 0.5) / ss) / px) * 2.0 - 1.0
					var v := ((y + (sy + 0.5) / ss) / px) * 2.0 - 1.0
					if _inside(shapes, u * 1.08, v * 1.08):
						hits += 1
			if hits > 0:
				img.set_pixel(x, y, Color(color, color.a * hits / float(ss * ss)))
	var t := ImageTexture.create_from_image(img)
	_cache[key] = t
	return t


static func _inside(shapes: Array, u: float, v: float) -> bool:
	var inside := false
	for s in shapes:
		var name: String = s[0]
		var cut := name.begins_with("-")
		if cut:
			name = name.substr(1)
		var hit := false
		match name:
			"c":
				hit = Vector2(u - s[1], v - s[2]).length() <= s[3]
			"ring":
				var d := Vector2(u - s[1], v - s[2]).length()
				hit = absf(d - s[3]) <= s[4] / 2.0
			"r":
				hit = u >= s[1] and u <= s[3] and v >= s[2] and v <= s[4]
			"rr":
				var r: float = s[5]
				var cx := clampf(u, s[1] + r, s[3] - r)
				var cy := clampf(v, s[2] + r, s[4] - r)
				hit = u >= s[1] and u <= s[3] and v >= s[2] and v <= s[4] and Vector2(u - cx, v - cy).length() <= r
			"l":
				var a := Vector2(s[1], s[2])
				var b := Vector2(s[3], s[4])
				var p := Vector2(u, v)
				var t := clampf((p - a).dot(b - a) / maxf((b - a).length_squared(), 1e-6), 0.0, 1.0)
				hit = p.distance_to(a + (b - a) * t) <= s[5] / 2.0
			"p":
				hit = _in_poly(s[1], u, v)
		if hit:
			inside = not cut
	return inside


static func _in_poly(pts: Array, u: float, v: float) -> bool:
	var n := pts.size() / 2
	var c := false
	var j := n - 1
	for i in n:
		var xi: float = pts[i * 2]
		var yi: float = pts[i * 2 + 1]
		var xj: float = pts[j * 2]
		var yj: float = pts[j * 2 + 1]
		if ((yi > v) != (yj > v)) and (u < (xj - xi) * (v - yi) / (yj - yi + 1e-9) + xi):
			c = not c
		j = i
	return c
