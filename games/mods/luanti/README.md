# Kwezt bridge for Luanti

Gives you the boons you buy in Kwezt's shop (5 diamonds, 10 iron, bread, torches, full health)
inside your Luanti world. Works with Minetest Game, MineClonia, VoxeLibre and games built on them.
Single player only.

## Install (Linux Mint)

1. Copy the folder `kwezt_bridge` into your Luanti mods folder: `~/.minetest/mods/`
   (newer versions: `~/.luanti/mods/`; Flatpak: `~/.var/app/org.luanti.luanti/.minetest/mods/`).
2. Start Luanti, pick your world, click **Select Mods** and tick **kwezt_bridge**. Save.
3. In a terminal: `kwezt-games bridge add luanti ~/.minetest/worlds/<your world>`
   You should see `Added Luanti (5 boons)`.
4. Run `kwezt-games start` (if it is not running yet).

## Test

1. Finish a task in Kwezt so you have at least 40 Favor.
2. Open the Kwezt app, go to the Shop, "In your games", and buy **5 diamonds (Luanti)**.
3. Play the world. Within a few seconds the chat says `Kwezt boon: 5 diamonds` and the diamonds
   are in your inventory. The shop shows the boon as claimed.

## How it works, and adding boons

See the comment at the top of `kwezt_bridge/init.lua` and `games/PACKS.md` (section "Mod bridges").
