//! Game boons in the app's shop: the helper lists every boon of every boon pack in the synced
//! `game_boons` setting, so the shop (on the computer or the phone) can sell them. When a bought
//! boon's game runs in RetroArch, the helper applies it and marks it claimed.

use super::{safety, Ctx};
use kwezt_core::boons::{self, Poke};
use kwezt_core::ledger::{Event, EventKind};
use kwezt_core::retroarch::RetroArch;
use kwezt_core::{rewards, views};
use serde_json::Value;
use std::time::{Duration, Instant};

struct Hold {
    pokes: Vec<Poke>,
    until: Instant,
    name: String,
}

pub struct ShopBoons {
    published: Option<Value>,
    last_publish: Instant,
    /// Bought and not claimed yet: (bought event id, shop item id).
    pending: Vec<(String, String)>,
    holds: Vec<Hold>,
    /// Boons we already said are waiting (so the reason is shown once).
    told: std::collections::HashSet<String>,
}

impl ShopBoons {
    pub fn new(events: &[Event]) -> ShopBoons {
        let mut s = ShopBoons {
            published: views::settings(events).get("game_boons").cloned(),
            last_publish: Instant::now() - Duration::from_secs(3600),
            pending: Vec::new(),
            holds: Vec::new(),
            told: Default::default(),
        };
        s.refresh(events);
        s
    }

    /// Keeps the shop's list in step with the boon packs (checked every 30 s; a setting event is
    /// only written when something changed).
    pub fn publish(&mut self, ctx: &Ctx) -> Option<String> {
        if self.last_publish.elapsed() < Duration::from_secs(30) {
            return None;
        }
        self.last_publish = Instant::now();
        let mut list = boons::shop_entries(&ctx.packs());
        list.extend(kwezt_core::consolepack::shop_entries(&super::games_console::packs(ctx)));
        list.extend(kwezt_core::bridge::shop_entries(&super::games_bridge::packs(ctx)));
        let entries = Value::Array(list);
        let empty = entries.as_array().is_some_and(|a| a.is_empty());
        if self.published.as_ref() == Some(&entries) || (self.published.is_none() && empty) {
            return None;
        }
        let ev = views::setting_event(&ctx.cfg.device_id, "game_boons", entries.clone());
        ctx.ledger.append(&ev).ok()?;
        let n = entries.as_array().map_or(0, Vec::len);
        self.published = Some(entries);
        Some(format!("Shop updated: {n} game boon(s) can be bought in the app."))
    }

    /// Works out which bought boons still wait for their game (after the ledger changed).
    pub fn refresh(&mut self, events: &[Event]) {
        self.pending = rewards::inventory(events, kwezt_core::ledger::now_ms())
            .into_iter()
            .filter(|o| o.item.starts_with("boon:") && !o.redeemed && o.hold.as_ref().is_none_or(|h| h.state == "returned"))
            .map(|o| (o.id, o.item))
            .collect();
    }

    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Applies waiting boons that belong to the running game. Returns what to tell the player.
    pub fn apply(&mut self, ctx: &Ctx, ra: &RetroArch, game: &str, crc32: Option<&str>) -> Vec<String> {
        let mut said = Vec::new();
        if self.pending.is_empty() {
            return said;
        }
        let packs = ctx.packs();
        let mut keep = Vec::new();
        for (bought, item) in std::mem::take(&mut self.pending) {
            let Some((pack, boon)) = boons::by_shop_id(&packs, &item) else {
                keep.push((bought, item));
                continue;
            };
            if !pack.matches(game, crc32) {
                keep.push((bought, item));
                continue;
            }
            if let Some(b) = safety() {
                said.push(format!("Boon {} waits: {b}", boon.name));
                keep.push((bought, item));
                continue;
            }
            let Ok(pokes) = boon.pokes() else { continue };
            let ok = pokes.iter().all(|p| matches!(ra.write_memory(p.address, &p.bytes), Ok(Ok(_))));
            if !ok {
                said.push(format!("Boon {} could not be applied yet; trying again soon.", boon.name));
                keep.push((bought, item));
                continue;
            }
            let ev = Event::with_id(format!("redeem:{bought}"), &ctx.cfg.device_id, kwezt_core::ledger::now_ms(), EventKind::ItemRedeemed { bought: bought.clone() });
            let _ = ctx.ledger.append(&ev);
            let _ = ra.show_message(&format!("Boon from your shop: {}", boon.name));
            said.push(format!("Applied boon from the shop: {} in {}", boon.name, pack.game));
            if boon.hold_secs > 0 {
                self.holds.push(Hold { pokes, until: Instant::now() + Duration::from_secs(boon.hold_secs.into()), name: boon.name.clone() });
            }
        }
        self.pending = keep;
        said
    }

    /// Types waiting console boons into their game once it is the window in front (PC games
    /// with a console; see games/console.rs). Returns what to tell the player.
    pub fn apply_console(&mut self, ctx: &Ctx) -> Vec<(String, &'static str)> {
        let mut said = Vec::new();
        if self.pending.is_empty() {
            return said;
        }
        let packs = super::games_console::packs(ctx);
        if packs.is_empty() {
            return said;
        }
        let procs = kwezt_core::blocklist::processes();
        let mut keep = Vec::new();
        for (bought, item) in std::mem::take(&mut self.pending) {
            let Some((pack, boon)) = kwezt_core::consolepack::by_shop_id(&packs, &item) else {
                keep.push((bought, item));
                continue;
            };
            if super::games_console::running(pack, &procs).is_none() {
                keep.push((bought, item));
                continue;
            }
            if let Some(why) = super::games_console::not_now(pack, &procs) {
                // Say once per boon why it waits (not every 3 s).
                if self.told.insert(bought.clone()) {
                    said.push((format!("Boon {} waits: {why}", boon.name), "info"));
                }
                keep.push((bought, item));
                continue;
            }
            match super::games_console::send(&pack.console, &boon.commands) {
                Ok(()) => {
                    let ev = Event::with_id(format!("redeem:{bought}"), &ctx.cfg.device_id, kwezt_core::ledger::now_ms(), EventKind::ItemRedeemed { bought: bought.clone() });
                    let _ = ctx.ledger.append(&ev);
                    said.push((format!("Boon from your shop: {} in {}", boon.name, pack.game), "bonus"));
                }
                Err(e) => {
                    said.push((format!("Boon {} could not be typed: {e}", boon.name), "info"));
                    keep.push((bought, item));
                }
            }
        }
        self.pending = keep;
        said
    }

    /// Hands waiting boons to game mods through bridge files and claims what the mods gave
    /// (see kwezt_core::bridge). Returns what to tell the player.
    pub fn apply_bridge(&mut self, ctx: &Ctx) -> Vec<(String, &'static str)> {
        use kwezt_core::bridge;
        let mut said = Vec::new();
        let packs = super::games_bridge::packs(ctx);
        for pack in &packs {
            let mine: Vec<(String, &bridge::Boon)> = self
                .pending
                .iter()
                .filter_map(|(bought, item)| bridge::by_shop_id(std::slice::from_ref(pack), item).map(|(_, b)| (bought.clone(), b)))
                .collect();
            let claims = bridge::take_claims(pack);
            let mut given = Vec::new();
            for (bought, boon) in &mine {
                if claims.contains(bought) {
                    let ev = Event::with_id(format!("redeem:{bought}"), &ctx.cfg.device_id, kwezt_core::ledger::now_ms(), EventKind::ItemRedeemed { bought: bought.clone() });
                    let _ = ctx.ledger.append(&ev);
                    said.push((format!("Boon from your shop: {} in {}", boon.name, pack.game), "bonus"));
                    given.push(bought.clone());
                }
            }
            self.pending.retain(|(b, _)| !given.contains(b));
            let tickets: Vec<bridge::Ticket> = mine
                .iter()
                .filter(|(b, _)| !given.contains(b))
                .map(|(b, boon)| bridge::Ticket { ticket: b.clone(), boon: boon.id.clone(), name: boon.name.clone() })
                .collect();
            if let Err(e) = bridge::write_boons(pack, &tickets) {
                if self.told.insert(format!("bridge:{}", pack.game)) {
                    said.push((format!("{}: cannot hand boons to the mod: {e}", pack.game), "info"));
                }
            }
        }
        said
    }

    /// Keeps lasting boons (like invincibility) written until their time is up.
    pub fn tick_holds(&mut self, ra: &RetroArch, game_running: bool) {
        if self.holds.is_empty() {
            return;
        }
        let now = Instant::now();
        self.holds.retain(|h| {
            if !game_running || now >= h.until {
                if game_running {
                    let _ = ra.show_message(&format!("Boon ended: {}", h.name));
                }
                return false;
            }
            h.pokes.iter().all(|p| matches!(ra.write_memory(p.address, &p.bytes), Ok(Ok(_))))
        });
    }

    pub fn holding(&self) -> bool {
        !self.holds.is_empty()
    }
}
