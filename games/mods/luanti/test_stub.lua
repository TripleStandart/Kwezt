-- Runs the Luanti bridge mod against a tiny fake of the Luanti API (no game needed).
-- Usage: lua5.1 test_stub.lua <world folder>   Prints "given N" and the player's inventory.
local world = arg[1]
local inv, hp, chat, store = {}, 5, {}, {}
local function Stack(s) return { s = s, is_empty = function() return true end } end
ItemStack = Stack
local player = {
	get_inventory = function() return { add_item = function(_, _, st) inv[#inv + 1] = st.s return Stack("") end } end,
	set_hp = function(_, v) hp = v end,
	get_properties = function() return { hp_max = 20 } end,
	get_player_name = function() return "singleplayer" end,
	get_pos = function() return { x = 0, y = 0, z = 0 } end,
}
-- The JSON reader from the Balatro mod stands in for minetest.parse_json.
love = { filesystem = {}, update = function() end }
dofile(arg[0]:gsub("luanti/test_stub.lua$", "balatro/Kwezt/main.lua"))
minetest = {
	get_worldpath = function() return world end,
	get_mod_storage = function() return { get_string = function(_, k) return store[k] or "" end, set_string = function(_, k, v) store[k] = v end } end,
	registered_items = { ["default:diamond"] = {}, ["default:torch"] = {} },
	parse_json = function(t) return Kwezt.decode(t) end,
	get_connected_players = function() return { player } end,
	chat_send_player = function(_, m) chat[#chat + 1] = m end,
	colorize = function(_, m) return m end,
	log = function() end,
	is_singleplayer = function() return true end,
	register_globalstep = function() end,
	add_item = function() end,
}
dofile(arg[0]:gsub("test_stub.lua$", "kwezt_bridge/init.lua"))
local n = kwezt_bridge.tick()
local again = kwezt_bridge.tick()
print("given " .. n .. " again " .. again .. " hp " .. hp)
for _, s in ipairs(inv) do print("item " .. s) end
for _, m in ipairs(chat) do print("chat " .. m) end
