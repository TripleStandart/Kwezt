-- Kwezt bridge for Balatro (needs Steamodded).
--
-- How it works: Kwezt (kwezt-games start) writes the boons you bought into kwezt_boons.json in
-- Balatro's save folder. Every 2 seconds during a run this mod reads it, gives each new boon,
-- remembers it in kwezt_given.txt (so nothing is given twice) and appends its ticket to
-- kwezt_claims.txt. Kwezt then marks the boon claimed in the shop.
--
-- Add a boon: add a function to GIVE below, and the same id with a name and cost to Kwezt's
-- bridge pack (core/packs/bridge/balatro.json).

Kwezt = Kwezt or {}
local fs = love.filesystem

-- A small JSON reader (Kwezt's file holds only objects, arrays, strings and numbers).
local function decode(s)
	local i = 1
	local value
	local function ws()
		i = s:find("[^ \t\r\n]", i) or #s + 1
	end
	local function str()
		local out = {}
		i = i + 1
		while true do
			local c = s:sub(i, i)
			if c == "" then error("unterminated string") end
			if c == '"' then i = i + 1 break end
			if c == "\\" then
				local n = s:sub(i + 1, i + 1)
				local map = { n = "\n", t = "\t", r = "\r", b = "\b", f = "\f" }
				if n == "u" then
					local code = tonumber(s:sub(i + 2, i + 5), 16) or 63
					out[#out + 1] = code < 128 and string.char(code) or "?"
					i = i + 6
				else
					out[#out + 1] = map[n] or n
					i = i + 2
				end
			else
				out[#out + 1] = c
				i = i + 1
			end
		end
		return table.concat(out)
	end
	function value()
		ws()
		local c = s:sub(i, i)
		if c == "{" then
			local t = {}
			i = i + 1
			ws()
			if s:sub(i, i) == "}" then i = i + 1 return t end
			while true do
				ws()
				local k = str()
				ws()
				i = i + 1 -- :
				t[k] = value()
				ws()
				local d = s:sub(i, i)
				i = i + 1
				if d == "}" then return t end
			end
		elseif c == "[" then
			local t = {}
			i = i + 1
			ws()
			if s:sub(i, i) == "]" then i = i + 1 return t end
			while true do
				t[#t + 1] = value()
				ws()
				local d = s:sub(i, i)
				i = i + 1
				if d == "]" then return t end
			end
		elseif c == '"' then
			return str()
		else
			local lit = s:match("^[%w%.%-%+]+", i)
			i = i + #lit
			if lit == "true" then return true elseif lit == "false" then return false elseif lit == "null" then return nil end
			return tonumber(lit)
		end
	end
	return value()
end
Kwezt.decode = decode

local function in_run()
	return G and G.STAGE == G.STAGES.RUN and G.GAME ~= nil
end

local function selecting_hand()
	return in_run() and G.STATE == G.STATES.SELECTING_HAND
end

local function add_card(kind, area)
	if not area or #area.cards >= area.config.card_limit then
		return false, "no room"
	end
	local card = create_card(kind, area, nil, nil, nil, nil, nil, "kwezt")
	card:add_to_deck()
	area:emplace(card)
	return true
end

-- boon id -> function that gives it; returns true, or false and why (the boon then waits).
local GIVE = {
	money = function()
		ease_dollars(10)
		return true
	end,
	hand = function()
		if not selecting_hand() then return false, "waits for a blind" end
		ease_hands_played(1)
		return true
	end,
	discard = function()
		if not selecting_hand() then return false, "waits for a blind" end
		ease_discard(1)
		return true
	end,
	joker = function()
		return add_card("Joker", G.jokers)
	end,
	tarot = function()
		return add_card("Tarot", G.consumeables)
	end,
}
Kwezt.GIVE = GIVE

local given
local function load_given()
	given = {}
	local text = fs.read("kwezt_given.txt") or ""
	for t in text:gmatch("[^\n]+") do
		given[t] = true
	end
end

-- One round. Returns how many boons were given.
function Kwezt.tick()
	if not in_run() then return 0 end
	if not given then load_given() end
	local text = fs.read("kwezt_boons.json")
	if not text then return 0 end
	local ok, data = pcall(decode, text)
	if not ok or type(data) ~= "table" or type(data.boons) ~= "table" then return 0 end
	local n = 0
	for _, b in ipairs(data.boons) do
		local t = b.ticket
		if t and not given[t] and GIVE[b.boon] then
			if GIVE[b.boon]() then
				given[t] = true
				fs.append("kwezt_given.txt", t .. "\n")
				fs.append("kwezt_claims.txt", t .. "\n")
				if play_sound then play_sound("coin1") end
				n = n + 1
			end
		elseif t and given[t] then
			fs.append("kwezt_claims.txt", t .. "\n") -- given before Kwezt saw the claim
		end
	end
	return n
end

local timer = 0
local update = love.update
function love.update(dt)
	update(dt)
	timer = timer + dt
	if timer >= 2 then
		timer = 0
		pcall(Kwezt.tick)
	end
end
