-- Runs the Balatro bridge mod against a tiny fake of the game (no game needed).
-- Usage: lua5.1 test_stub.lua <save folder>   Prints "given N" and what changed.
local dir = arg[1]
local dollars, hands = 0, 0
love = {
	filesystem = {
		read = function(n) local f = io.open(dir .. "/" .. n, "r") if not f then return nil end local t = f:read("*a") f:close() return t end,
		append = function(n, t) local f = io.open(dir .. "/" .. n, "a") f:write(t) f:close() return true end,
	},
	update = function() end,
}
G = { STAGES = { RUN = 1 }, STATES = { SELECTING_HAND = 2 }, STAGE = 1, STATE = 2, GAME = {},
	jokers = { cards = {}, config = { card_limit = 5 }, emplace = function(self, c) self.cards[#self.cards + 1] = c end } }
G.consumeables = { cards = {}, config = { card_limit = 0 }, emplace = function() end }
function ease_dollars(n) dollars = dollars + n end
function ease_hands_played(n) hands = hands + n end
function ease_discard() end
function create_card(kind) return { kind = kind, add_to_deck = function() end } end
dofile(arg[0]:gsub("test_stub.lua$", "Kwezt/main.lua"))
local n = Kwezt.tick()
local again = Kwezt.tick()
print("given " .. n .. " again " .. again .. " dollars " .. dollars .. " hands " .. hands .. " jokers " .. #G.jokers.cards)
