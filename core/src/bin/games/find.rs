//! `kwezt-games find`: the guided memory search that turns any RetroArch game into one with boons.
//! The logic lives in `kwezt_core::memsearch`; this file talks to RetroArch and the player.

use super::{running, safety, Ctx};
use kwezt_core::boons::{slug, Boon, Match, Pack, Write};
use kwezt_core::memsearch::{self, Candidate, Region, Search, Seen};
use kwezt_core::retroarch::{RetroArch, Status};
use serde::{Deserialize, Serialize};
use std::io::{BufRead, IsTerminal, Write as _};
use std::path::PathBuf;

const CHUNK: usize = 2048;
/// Few enough to try one by one.
const FEW: usize = 6;

#[derive(Serialize, Deserialize)]
struct Meta {
    name: String,
    game: String,
    crc32: Option<String>,
    console: String,
}

fn search_path(ctx: &Ctx) -> PathBuf {
    ctx.dir.join("search.bin")
}

fn meta_path(ctx: &Ctx) -> PathBuf {
    ctx.dir.join("search.json")
}

fn read_region(ra: &RetroArch, r: &Region) -> Result<Vec<u8>, String> {
    let mut out = Vec::with_capacity(r.len as usize);
    while out.len() < r.len as usize {
        let n = CHUNK.min(r.len as usize - out.len());
        let got = ra
            .read_memory(r.start + out.len() as u32, n)
            .map_err(|e| e.to_string())?
            .map_err(|e| format!("{e} (address {:X})", r.start as usize + out.len()))?;
        if got.is_empty() {
            return Err(format!("RetroArch returned nothing at {:X}", r.start as usize + out.len()));
        }
        out.extend_from_slice(&got);
    }
    out.truncate(r.len as usize);
    Ok(out)
}

fn read_all(ra: &RetroArch, regions: &[Region]) -> Result<Vec<Vec<u8>>, String> {
    regions.iter().map(|r| read_region(ra, r)).collect()
}

/// Finds which console's RAM layout this game has: the first layout whose memory can be read.
fn detect(ra: &RetroArch, system: &str) -> Result<(String, Vec<Region>, Vec<Vec<u8>>), String> {
    for (name, regions) in memsearch::ram_regions(system) {
        if let Ok(Ok(_)) = ra.read_memory(regions[0].start, 1) {
            let mem = read_all(ra, &regions)?;
            return Ok((name.to_string(), regions, mem));
        }
    }
    Err(format!("cannot read this game's memory with the {system} core. Cores with a memory map: mGBA, Gambatte, Snes9x, Genesis Plus GX, FCEUmm"))
}

fn load(ctx: &Ctx) -> Result<(Meta, Search), String> {
    let meta: Meta = std::fs::read_to_string(meta_path(ctx))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .ok_or("no search is running. Start one with: kwezt-games find start lives")?;
    let s = Search::from_bytes(&std::fs::read(search_path(ctx)).map_err(|e| e.to_string())?)?;
    Ok((meta, s))
}

fn save(ctx: &Ctx, meta: &Meta, s: &Search) -> Result<(), String> {
    std::fs::create_dir_all(&ctx.dir).map_err(|e| e.to_string())?;
    std::fs::write(meta_path(ctx), serde_json::to_string_pretty(meta).unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(search_path(ctx), s.to_bytes()).map_err(|e| e.to_string())
}

fn same_game(ra: &RetroArch, meta: &Meta) -> Result<(), String> {
    let (game, crc) = running(ra)?;
    if game != meta.game || crc != meta.crc32 {
        return Err(format!("the search was for {}, but {game} is running. Start again with: kwezt-games find start <name>", meta.game));
    }
    Ok(())
}

fn start(ctx: &Ctx, name: &str) -> Result<(Meta, Search), String> {
    let ra = ctx.ra()?;
    let (system, game, crc32) = match ra.status().map_err(|e| e.to_string())? {
        Status::NoGame => return Err("RetroArch is open but no game is running".into()),
        Status::Running { system, game, crc32, .. } => (system, game, crc32),
    };
    let (console, regions, mem) = detect(&ra, &system)?;
    let meta = Meta { name: name.to_string(), game, crc32, console };
    let s = Search::new(name, regions, mem);
    save(ctx, &meta, &s)?;
    Ok((meta, s))
}

fn step(ctx: &Ctx, seen: Seen) -> Result<(Meta, Search), String> {
    let (meta, mut s) = load(ctx)?;
    let ra = ctx.ra()?;
    same_game(&ra, &meta)?;
    let now = read_all(&ra, &s.regions)?;
    s.step(now, seen);
    save(ctx, &meta, &s)?;
    Ok((meta, s))
}

fn show(s: &Search) {
    let n = s.count();
    match n {
        0 => println!("No place in memory fits. Start again with: kwezt-games find start {}", s.name),
        1..=FEW => {
            println!("{n} place(s) left:");
            for c in s.candidates(FEW) {
                println!("  {:06X}  shows {:<6} ({})", c.address, c.value, c.kind.label());
            }
        }
        _ => println!("{n} places left. Change the number in the game again, then tell me the new one."),
    }
}

/// Writes `value` into one candidate and reads it back. The game may only redraw the number later.
fn try_value(ctx: &Ctx, c: &Candidate, value: i64) -> Result<(), String> {
    if let Some(b) = safety() {
        return Err(format!("no test writes right now: {b}"));
    }
    let bytes = c.kind.encode(value).ok_or_else(|| format!("{value} does not fit in {}", c.kind.label()))?;
    let ra = ctx.ra()?;
    ra.write_memory(c.address, &bytes).map_err(|e| e.to_string())?.map_err(|e| e.to_string())?;
    Ok(())
}


/// Adds a boon for the found place to the game's pack (made if missing). Returns the pack file.
fn save_boon(ctx: &Ctx, meta: &Meta, c: &Candidate, title: &str, value: i64, cost: i64, hold_secs: u32) -> Result<PathBuf, String> {
    if cost <= 0 {
        return Err("the cost must be above 0".into());
    }
    let bytes = c.kind.encode(value).ok_or_else(|| format!("{value} does not fit in {}", c.kind.label()))?;
    let dir = ctx.boons_dir();
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.json", slug(&meta.game)));
    let mut pack = match std::fs::read_to_string(&path) {
        Ok(t) => serde_json::from_str::<Pack>(&t).map_err(|e| format!("{}: {e}", path.display()))?,
        Err(_) => Pack {
            game: meta.game.clone(),
            matcher: Match { name_contains: vec![meta.game.clone()], crc32: meta.crc32.iter().cloned().collect() },
            boons: Vec::new(),
        },
    };
    let base = slug(&meta.name);
    let mut id = base.clone();
    let mut i = 2;
    while pack.boons.iter().any(|b| b.id == id) {
        id = format!("{base}{i}");
        i += 1;
    }
    let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02X}")).collect();
    pack.boons.push(Boon {
        id,
        name: title.to_string(),
        cost,
        hold_secs,
        write: vec![Write { address: format!("{:X}", c.address), bytes: hex.join(" ") }],
    });
    pack.validate()?;
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(&pack).unwrap() + "\n").map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    Ok(path)
}

fn top(s: &Search) -> Result<Candidate, String> {
    s.candidates(1).into_iter().next().ok_or_else(|| "no place is left. Start again with: kwezt-games find start <name>".to_string())
}

pub fn cmd_find(ctx: &Ctx, args: &[String]) -> Result<(), String> {
    let sub = args.first().map(String::as_str).unwrap_or("");
    match sub {
        "" => {
            if !std::io::stdin().is_terminal() {
                return Err("run it in a terminal for the guided search, or use: kwezt-games find start <name>".into());
            }
            wizard(ctx)
        }
        "start" => {
            let name = args[1..].join(" ");
            let name = if name.trim().is_empty() { "lives".to_string() } else { name };
            let (meta, s) = start(ctx, &name)?;
            println!("Searching {} ({}) for \"{}\": {} places to look at.", meta.game, meta.console, name, s.count());
            println!("Next: kwezt-games find <the number you see now>, or after it changes: find up|down|changed|same");
            Ok(())
        }
        "list" => {
            let (_, s) = load(ctx)?;
            show(&s);
            Ok(())
        }
        "test" => {
            let (meta, s) = load(ctx)?;
            same_game(&ctx.ra()?, &meta)?;
            let value: i64 = args.get(1).and_then(|v| v.parse().ok()).ok_or("give a number, e.g. kwezt-games find test 9")?;
            let c = top(&s)?;
            try_value(ctx, &c, value)?;
            println!("Wrote {value} at {:06X}. Did the number in the game change? If not: kwezt-games find no", c.address);
            Ok(())
        }
        "no" => {
            let (meta, mut s) = load(ctx)?;
            let c = top(&s)?;
            s.drop_candidate(&c);
            save(ctx, &meta, &s)?;
            show(&s);
            Ok(())
        }
        "save" => {
            // find save <value> <cost> [hold seconds] [title...]
            let (meta, s) = load(ctx)?;
            let value: i64 = args.get(1).and_then(|v| v.parse().ok()).ok_or("usage: kwezt-games find save <value> <cost> [seconds] [title]")?;
            let cost: i64 = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(30);
            let hold: u32 = args.get(3).and_then(|v| v.parse().ok()).unwrap_or(0);
            let title = if args.len() > 4 { args[4..].join(" ") } else { format!("{} to {value}", capitalize(&meta.name)) };
            let c = top(&s)?;
            let path = save_boon(ctx, &meta, &c, &title, value, cost, hold)?;
            println!("Saved boon \"{title}\" ({cost} Favor) in {}", path.display());
            println!("Buy it while playing with: kwezt-games buy {}", slug(&meta.name));
            Ok(())
        }
        "stop" => {
            let _ = std::fs::remove_file(search_path(ctx));
            let _ = std::fs::remove_file(meta_path(ctx));
            println!("Search stopped.");
            Ok(())
        }
        other => match Seen::parse(other) {
            Some(seen) => {
                let (_, s) = step(ctx, seen)?;
                show(&s);
                Ok(())
            }
            None => Err(format!("unknown find step \"{other}\". Use a number, up, down, changed, same, list, test, no, save or stop")),
        },
    }
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

fn ask(q: &str) -> Result<String, String> {
    print!("{q} ");
    std::io::stdout().flush().ok();
    let mut line = String::new();
    let n = std::io::stdin().lock().read_line(&mut line).map_err(|e| e.to_string())?;
    if n == 0 {
        return Err("stopped".into());
    }
    Ok(line.trim().to_string())
}

fn yes(a: &str) -> bool {
    matches!(a.to_lowercase().as_str(), "y" | "yes" | "j" | "ja")
}

/// The guided version: asks plain questions and runs the steps above.
fn wizard(ctx: &Ctx) -> Result<(), String> {
    println!("Make a boon for the game that is running in RetroArch.");
    println!("Kwezt looks at the game's memory to find where it keeps a number, like lives or coins.");
    println!("It only reads memory until the very end, when it asks before trying a value.\n");
    let name = ask("What should the boon change? (for example: lives, coins, health)")?;
    let name = if name.is_empty() { "lives".to_string() } else { name };
    let (meta, mut s) = start(ctx, &name)?;
    println!("Found the game: {} ({}).", meta.game, meta.console);
    let first = ask(&format!("Type the {name} you see on screen now (or press Enter if there is no number, like a health bar):"))?;
    if let Ok(n) = first.parse::<i64>() {
        s = step(ctx, Seen::Is(n))?.1;
    }
    let mut asked = 0;
    while s.count() > FEW {
        asked += 1;
        if asked > 12 {
            println!("Still {} places after many steps. Try a bigger change in the game, or start again.", s.count());
            return Ok(());
        }
        println!("\n{} places left.", s.count());
        let a = ask(&format!("Play until the {name} changes, then type the new number (or: u = went up, d = went down, s = same, q = quit):"))?;
        if a == "q" {
            println!("Stopped. Continue later with: kwezt-games find <number>");
            return Ok(());
        }
        match Seen::parse(&a) {
            Some(seen) => s = step(ctx, seen)?.1,
            None => println!("Type a number, u, d, s or q."),
        }
        if s.count() == 0 {
            println!("Nothing fits. Numbers on screen are sometimes stored differently; start again and use u/d instead of numbers.");
            return Ok(());
        }
    }
    let target: i64 = loop {
        let a = ask(&format!("Found {} place(s). What should the boon set the {name} to? (for example 9)", s.count()))?;
        if let Ok(n) = a.parse() {
            break n;
        }
    };
    let mut found = None;
    for c in s.candidates(FEW) {
        let a = ask(&format!("Try {target} at {:06X}? This changes the running game. (y/n)", c.address))?;
        if !yes(&a) {
            continue;
        }
        if let Err(e) = try_value(ctx, &c, target) {
            println!("Could not write: {e}");
            continue;
        }
        let a = ask(&format!("Does the game show {target} {name} now? Some games only redraw it after the next change. (y/n)"))?;
        if yes(&a) {
            found = Some(c);
            break;
        }
        s.drop_candidate(&c);
    }
    let Some(c) = found else {
        println!("None of them worked. Start again and change the {name} a few more times.");
        return Ok(());
    };
    let cost = ask("How much Favor should it cost? (Enter = 30)")?.parse::<i64>().unwrap_or(30).max(1);
    let hold = ask("Should it last a while, like invincibility? Seconds, or Enter for once:")?.parse::<u32>().unwrap_or(0);
    let title = format!("{} to {target}", capitalize(&name));
    let path = save_boon(ctx, &meta, &c, &title, target, cost, hold)?;
    let _ = std::fs::remove_file(search_path(ctx));
    let _ = std::fs::remove_file(meta_path(ctx));
    println!("\nSaved: \"{title}\" for {cost} Favor ({}).", path.display());
    println!("Buy it while playing with: kwezt-games buy {}", slug(&name));
    Ok(())
}
