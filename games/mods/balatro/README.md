# Kwezt bridge for Balatro

Gives you the boons you buy in Kwezt's shop during a run: $10, +1 hand, +1 discard, a random
Joker or a random Tarot card. Balatro is single player and has no anti-cheat.

## Install

1. Install Steamodded (the standard Balatro mod loader) by following its guide:
   https://github.com/Steamodded/smods/wiki
2. Copy the folder `Kwezt` into Balatro's `Mods` folder
   (Windows: `%AppData%\Balatro\Mods`; Linux with Proton:
   `~/.local/share/Steam/steamapps/compatdata/2379780/pfx/drive_c/users/steamuser/AppData/Roaming/Balatro/Mods`).
3. In a terminal: `kwezt-games bridge add balatro` (Kwezt finds the save folder itself; if it
   cannot, add the folder from step 2 without `/Mods` at the end).
   You should see `Added Balatro (5 boons)`.
4. Run `kwezt-games start` (if it is not running yet).

## Test

1. Have at least 30 Favor. In the Kwezt app's Shop, under "In your games", buy **$10 (Balatro)**.
2. Start a run in Balatro. Within a few seconds you hear a coin and get $10. The shop shows the
   boon as claimed.
3. Buy **+1 hand this round**: it waits until you are choosing cards in a blind, then adds a hand.

## How it works, and adding boons

See the comment at the top of `Kwezt/main.lua` and `games/PACKS.md` (section "Mod bridges").
