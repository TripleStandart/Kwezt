-- Kwezt bridge for Luanti (Minetest Game, MineClonia, VoxeLibre and most games built on them).
--
-- How it works: Kwezt (kwezt-games start) writes the boons you bought into
-- <world>/kwezt_boons.json. Every 3 seconds this mod reads that file, gives each new boon to
-- you, remembers it in mod storage (so it is never given twice) and appends its ticket to
-- <world>/kwezt_claims.txt. Kwezt then marks the boon claimed in the shop.
--
-- Add a boon: add an entry to GIVE below (item names per game, first one that exists wins), and
-- the same id with a name and cost to Kwezt's bridge pack (core/packs/bridge/luanti.json).

local world = minetest.get_worldpath()
local BOONS_FILE = world .. "/kwezt_boons.json"
local CLAIMS_FILE = world .. "/kwezt_claims.txt"
local storage = minetest.get_mod_storage()

-- boon id -> { item names to try, count }
local GIVE = {
	diamonds = { { "mcl_core:diamond", "default:diamond" }, 5 },
	iron = { { "mcl_core:iron_ingot", "default:steel_ingot" }, 10 },
	food = { { "mcl_farming:bread", "farming:bread", "default:apple" }, 10 },
	torches = { { "mcl_torches:torch", "default:torch" }, 32 },
}

local function first_item(names)
	for _, n in ipairs(names) do
		if minetest.registered_items[n] then
			return n
		end
	end
end

-- Gives one boon to a player. Returns true, or false and why.
local function apply(player, boon)
	if boon == "heal" then
		player:set_hp(player:get_properties().hp_max or 20)
		return true
	end
	local g = GIVE[boon]
	if not g then
		return false, "this mod does not know the boon " .. tostring(boon)
	end
	local item = first_item(g[1])
	if not item then
		return false, "this game has no item for " .. boon
	end
	local left = player:get_inventory():add_item("main", ItemStack(item .. " " .. g[2]))
	if not left:is_empty() then
		minetest.add_item(player:get_pos(), left) -- inventory full: drop the rest at your feet
	end
	return true
end

local function read_boons()
	local f = io.open(BOONS_FILE, "r")
	if not f then
		return {}
	end
	local text = f:read("*a")
	f:close()
	local data = minetest.parse_json(text)
	return type(data) == "table" and type(data.boons) == "table" and data.boons or {}
end

local function claim(ticket)
	local f = io.open(CLAIMS_FILE, "a")
	if f then
		f:write(ticket .. "\n")
		f:close()
	end
end

local warned = {}

-- One round: give every boon not given yet to the player. Returns how many were given.
local function tick()
	local player = minetest.get_connected_players()[1]
	if not player then
		return 0
	end
	local n = 0
	for _, b in ipairs(read_boons()) do
		local key = "given:" .. tostring(b.ticket)
		if b.ticket and storage:get_string(key) == "" then
			local ok, why = apply(player, b.boon)
			if ok then
				storage:set_string(key, "1")
				claim(b.ticket)
				minetest.chat_send_player(player:get_player_name(), minetest.colorize("#9d87ff", "Kwezt boon: " .. tostring(b.name)))
				n = n + 1
			elseif not warned[key] then
				warned[key] = true
				minetest.log("warning", "[kwezt_bridge] " .. why)
			end
		elseif b.ticket then
			claim(b.ticket) -- given before Kwezt saw the claim: say so again
		end
	end
	return n
end

kwezt_bridge = { apply = apply, tick = tick, GIVE = GIVE }

if not minetest.is_singleplayer() then
	minetest.log("action", "[kwezt_bridge] not single player: Kwezt boons stay off on servers")
	return
end

local timer = 0
minetest.register_globalstep(function(dtime)
	timer = timer + dtime
	if timer >= 3 then
		timer = 0
		tick()
	end
end)
