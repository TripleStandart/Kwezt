class_name StartupClock
extends RefCounted
## Measures how long the app took to show its first real frame and compares it with a budget.
##
##   func _ready():
##       build_screen()
##       var ms := await StartupClock.first_frame_ms(get_tree())
##       print(StartupClock.verdict("Cold start", ms, 1500))

## Milliseconds from engine start until the next frame has been drawn.
static func first_frame_ms(_tree: SceneTree) -> int:
	await RenderingServer.frame_post_draw
	return Time.get_ticks_msec()


## "Cold start: 820 ms (budget 1500 ms) OK" or "... TOO SLOW".
static func verdict(what: String, ms: int, budget_ms: int) -> String:
	if ms < 0:
		return "%s: not measured" % what
	return "%s: %d ms (budget %d ms) %s" % [what, ms, budget_ms, "OK" if ms <= budget_ms else "TOO SLOW"]


## Median of a list of timings (0 for an empty list).
static func median(values: Array) -> int:
	if values.is_empty():
		return 0
	var v := values.duplicate()
	v.sort()
	var mid := v.size() / 2
	return int(v[mid]) if v.size() % 2 == 1 else int((v[mid - 1] + v[mid]) / 2)
