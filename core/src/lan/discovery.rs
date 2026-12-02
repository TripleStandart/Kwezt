//! Finding other Kwezt devices on the local network with mDNS / DNS-SD (the same system
//! printers and Chromecasts use; Android's NsdManager and Apple's Bonjour speak it too).
//!
//! Each running device announces `_kwezt._tcp.local.` with TXT entries:
//! - `v`  protocol version
//! - `d`  device id
//! - `t`  profile tag (see [`crate::profile::Profile::tag`]): devices only sync with equal tags
//! - `pc` pairing slot, only while `kwezt pair` is waiting for a new device
//!
//! Names, keys and events are never announced.

use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use std::collections::HashMap;
use std::io;
use std::net::{IpAddr, SocketAddr};
use std::time::{Duration, Instant};

pub const SERVICE_TYPE: &str = "_kwezt._tcp.local.";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub device_id: String,
    pub tag: String,
    pub pairing_slot: Option<String>,
    pub addrs: Vec<SocketAddr>,
}

fn mdns_err(e: mdns_sd::Error) -> io::Error {
    io::Error::other(format!("network discovery: {e}"))
}

pub fn start() -> io::Result<ServiceDaemon> {
    ServiceDaemon::new().map_err(mdns_err)
}

/// Announces this device. Returns the full service name, for [`withdraw`].
pub fn announce(daemon: &ServiceDaemon, instance: &str, device_id: &str, port: u16, txt: &[(&str, &str)]) -> io::Result<String> {
    let short: String = device_id.chars().filter(|c| c.is_ascii_alphanumeric()).take(12).collect();
    let host = format!("kwezt-{short}.local.");
    let mut props: Vec<(&str, &str)> = vec![("v", "1"), ("d", device_id)];
    props.extend_from_slice(txt);
    let info = ServiceInfo::new(SERVICE_TYPE, instance, &host, "", port, &props[..]).map_err(mdns_err)?.enable_addr_auto();
    let name = info.get_fullname().to_string();
    daemon.register(info).map_err(mdns_err)?;
    Ok(name)
}

pub fn withdraw(daemon: &ServiceDaemon, fullname: &str) {
    if let Ok(rx) = daemon.unregister(fullname) {
        let _ = rx.recv_timeout(Duration::from_secs(1));
    }
}

fn found_from(ev: ServiceEvent) -> Option<Found> {
    let ServiceEvent::ServiceResolved(info) = ev else { return None };
    let device_id = info.get_property_val_str("d")?.to_string();
    let tag = info.get_property_val_str("t").unwrap_or("").to_string();
    let pairing_slot = info.get_property_val_str("pc").map(str::to_string);
    let port = info.get_port();
    let mut addrs: Vec<SocketAddr> = info
        .get_addresses()
        .iter()
        .map(|a| a.to_ip_addr())
        // IPv4 first: link-local IPv6 needs a scope id and fails more often.
        .filter(|ip| !matches!(ip, IpAddr::V6(v6) if (v6.segments()[0] & 0xffc0) == 0xfe80))
        .map(|ip| SocketAddr::new(ip, port))
        .collect();
    addrs.sort_by_key(|a| (a.is_ipv6(), a.ip().is_loopback()));
    if addrs.is_empty() {
        return None;
    }
    Some(Found { device_id, tag, pairing_slot, addrs })
}

/// Keeps listening and calls `on_found` for every device announced, until `keep_going` returns
/// false. Used by the background service.
pub fn watch(daemon: &ServiceDaemon, mut keep_going: impl FnMut() -> bool, mut on_found: impl FnMut(Found)) -> io::Result<()> {
    let rx = daemon.browse(SERVICE_TYPE).map_err(mdns_err)?;
    while keep_going() {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(ev) => {
                if let Some(f) = found_from(ev) {
                    on_found(f);
                }
            }
            Err(e) if e.to_string().contains("disconnected") => break,
            Err(_) => {}
        }
    }
    let _ = daemon.stop_browse(SERVICE_TYPE);
    Ok(())
}

/// Listens for `wait` and returns every announcement seen (one per device, plus one for a
/// pairing window). Stops early
/// once `enough` says so.
pub fn scan(daemon: &ServiceDaemon, wait: Duration, mut enough: impl FnMut(&Found) -> bool) -> io::Result<Vec<Found>> {
    let end = Instant::now() + wait;
    let mut seen: HashMap<String, Found> = HashMap::new();
    let done = std::cell::Cell::new(false);
    watch(
        daemon,
        || !done.get() && Instant::now() < end,
        |f| {
            done.set(enough(&f));
            seen.insert(format!("{}/{:?}", f.device_id, f.pairing_slot), f);
        },
    )?;
    Ok(seen.into_values().collect())
}
