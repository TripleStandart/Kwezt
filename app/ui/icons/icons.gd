extends RefCounted
## Kwezt's icons (Lucide, ISC licence, see LICENSE.txt), white line drawings imported at 3x so
## they stay sharp on phones. Buttons tint them with the theme's icon colours and cap their
## size with icon_max_width, so they follow the look and the text size.
## Add an icon: drop the .svg here (stroke colour #ffffff), set svg/scale=3.0 in its import
## settings, and add a line below.

const TABS := {
	"Today": preload("res://ui/icons/sun.svg"),
	"Calendar": preload("res://ui/icons/calendar-days.svg"),
	"Tasks": preload("res://ui/icons/list-checks.svg"),
	"Habits": preload("res://ui/icons/flame.svg"),
	"Focus": preload("res://ui/icons/timer.svg"),
	"Shop": preload("res://ui/icons/shopping-bag.svg"),
	"Progress": preload("res://ui/icons/trophy.svg"),
	"More": preload("res://ui/icons/settings.svg"),
}
const ADD := preload("res://ui/icons/plus.svg")
const EDIT := preload("res://ui/icons/pencil.svg")
const CHECK := preload("res://ui/icons/circle.svg")
const DONE := preload("res://ui/icons/circle-check.svg")
const HELP := preload("res://ui/icons/circle-help.svg")
const PREV := preload("res://ui/icons/chevron-left.svg")
const NEXT := preload("res://ui/icons/chevron-right.svg")
const BELL := preload("res://ui/icons/bell.svg")
const COINS := preload("res://ui/icons/coins.svg")
const FLAME := preload("res://ui/icons/flame.svg")
const TROPHY := preload("res://ui/icons/trophy.svg")
const TIMER := preload("res://ui/icons/timer.svg")
const SETTINGS := preload("res://ui/icons/settings.svg")
const SHIELD := preload("res://ui/icons/shield-check.svg")
const LEAF := preload("res://ui/icons/leaf.svg")
const URGE := preload("res://ui/icons/wind.svg")
const UNDO := preload("res://ui/icons/undo-2.svg")
const MINUS := preload("res://ui/icons/minus.svg")
const STAR := preload("res://ui/icons/star.svg")
const CHEST := preload("res://ui/icons/package.svg")
