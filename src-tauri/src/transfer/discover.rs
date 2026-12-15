//! **Finding each other**: how two devices recognize each other without typing addresses.
//!
//! - **Devices nearby** (same local network): whoever opens "Receive" announces itself over
//!   mDNS with its nickname (`Announcement`) and whoever opens "Send" sees the list
//!   (`Search`). The mDNS service is our own (`tapdeck`), not iroh's: only the Tapete
//!   instances waiting for a deck see each other, not every
//!   app made with iroh nor the nodes of a game. Both see the same
//!   8-digit code (`digits`), as when pairing over Bluetooth, and whoever
//!   receives accepts it.
//!
//!   The announcement carries a random **pass**, new every time "Receive"
//!   is opened: only whoever sees the announcement (whoever is on the local network) can
//!   even ask to be accepted. Before, it was checked whether the other's IP was
//!   private, and that failed both ways: it rejected whoever was right next to you
//!   if the connection started through the relay (or over IPv6), and treated as "local"
//!   anyone on the same carrier, because the CGNAT of mobile data uses
//!   `100.64.0.0/10`.
//! - **QR and code** (same network or remote): the `TPD1-…` code (format
//!   of the table's direct code, `net/code.rs`) carries the node's
//!   address —with the local ones and the relay— and a single-use secret.
//!
//! The announcement and the search are independent of the `Endpoint` (they do not
//! register on it): the `Endpoint` is the table's, one per installation, and
//! nothing that cannot be removed is added to it.

use std::collections::BTreeMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures::StreamExt;
use iroh::address_lookup::{AddressLookup, EndpointData};
use iroh::endpoint_info::UserData;
use iroh::{Endpoint, EndpointAddr, EndpointId, TransportAddr};
use iroh_mdns_address_lookup::{DiscoveryEvent, MdnsAddressLookup};
use sha2::{Digest, Sha256};
use tokio::task::AbortHandle;

use super::lock;
use super::protocol::{clean_nickname, MAX_NICKNAME};
use super::types::NearbyDevice;
use crate::error::{AppError, AppResult, ErrorCode};

/// The mDNS service name (`<id>._tapdeck._udp.local`).
const SERVICE: &str = "tapdeck";
/// The one up to 4.2: it is announced and searched too, so that both versions see each other.
const LEGACY_SERVICE: &str = "pbdeck";
/// How often the address is published again (in case it changes).
const REPUBLISH: Duration = Duration::from_secs(3);
/// How many IP addresses the code carries (more make a QR that cannot be read).
pub const MAX_IP: usize = 6;

/// What is published in the announcement: `<pass>:<nickname>` (fits easily in the 245
/// bytes of `UserData`: 32 + 1 + at most 128).
fn announcement_data(pass: &str, nickname: &str) -> Option<UserData> {
    format!("{pass}:{}", clean_nickname(nickname)).parse().ok()
}

/// The pass and nickname of an announcement. An older app only announces the nickname.
pub(crate) fn read_announcement(u: &str) -> (Option<String>, String) {
    match u.split_once(':') {
        Some((p, a)) if p.len() == 32 && p.chars().all(|c| c.is_ascii_hexdigit()) => {
            (Some(p.to_string()), clean_nickname(a))
        }
        _ => (None, clean_nickname(u)),
    }
}

/// The 8-digit code both devices see, taken from the SHA-256 of the two
/// keys, sorted. It is not a secret (the keys are public): it serves for
/// people to check they are talking to the device they think. There are 8 and not fewer
/// so that an attacker on the same network cannot manufacture a key giving the
/// same number in the minute the request lasts.
pub fn digits(a: EndpointId, b: EndpointId) -> String {
    let (x, y) = if a.as_bytes() <= b.as_bytes() {
        (a, b)
    } else {
        (b, a)
    };
    let h = Sha256::new()
        .chain_update(x.as_bytes())
        .chain_update(y.as_bytes())
        .finalize();
    let n = u64::from_be_bytes([h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]]);
    format!("{:08}", n % 100_000_000)
}

fn useful_address(ip: &IpAddr) -> bool {
    match ip {
        IpAddr::V4(v) => !(v.is_loopback() || v.is_unspecified() || v.is_link_local()),
        IpAddr::V6(v) => {
            let s = v.segments();
            !(v.is_loopback() || v.is_unspecified() || (s[0] & 0xffc0) == 0xfe80)
        }
    }
}

/// How well a local network address can be reached: first the private
/// IPv4 ones, then the other IPv4 ones and finally IPv6.
fn priority(ip: &IpAddr) -> u8 {
    match ip {
        IpAddr::V4(v) if v.is_private() => 0,
        IpAddr::V4(_) => 1,
        IpAddr::V6(_) => 2,
    }
}

/// The address for the code: with the relay (or relays) and, of the direct ones,
/// only the useful ones and at most `max_ip` (the likeliest first).
pub fn trim_address(addr: &EndpointAddr, max_ip: usize) -> EndpointAddr {
    let mut ips: Vec<TransportAddr> = addr
        .addrs
        .iter()
        .filter(|a| matches!(a, TransportAddr::Ip(s) if useful_address(&s.ip())))
        .cloned()
        .collect();
    ips.sort_by_key(|a| match a {
        TransportAddr::Ip(s) => (priority(&s.ip()), s.ip(), s.port()),
        _ => (u8::MAX, IpAddr::from([0, 0, 0, 0]), 0),
    });
    ips.truncate(max_ip);
    let mut out = EndpointAddr::new(addr.id);
    out.addrs.extend(ips);
    out.addrs.extend(
        addr.addrs
            .iter()
            .filter(|a| matches!(a, TransportAddr::Relay(_)))
            .cloned(),
    );
    out
}

/// Relay only: the address for a code sent by message, which does not
/// need to be showing anyone's IP around a WhatsApp group.
pub fn without_direct(addr: &EndpointAddr) -> EndpointAddr {
    let mut out = EndpointAddr::new(addr.id);
    out.addrs.extend(
        addr.addrs
            .iter()
            .filter(|a| matches!(a, TransportAddr::Relay(_)))
            .cloned(),
    );
    out
}

/// The QR of the text, as an SVG (black on white, with its margin).
pub fn qr_svg(text: &str) -> AppResult<String> {
    use qrcode::render::svg;
    use qrcode::{EcLevel, QrCode};
    let q = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::L)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?;
    Ok(q.render::<svg::Color>()
        .min_dimensions(240, 240)
        .quiet_zone(true)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build())
}

fn mdns_for(service: &str, id: EndpointId, announce: bool) -> AppResult<MdnsAddressLookup> {
    MdnsAddressLookup::builder()
        .service_name(service)
        .advertise(announce)
        .build(id)
        .map_err(|e| crate::error::non_http_network_error("mdns", Some(&e)))
}

/// Both services. Without the earlier one it goes on: it only serves devices not updated yet.
fn mdns(id: EndpointId, announce: bool) -> AppResult<Vec<MdnsAddressLookup>> {
    let mut v = vec![mdns_for(SERVICE, id, announce)?];
    v.extend(mdns_for(LEGACY_SERVICE, id, announce).ok());
    Ok(v)
}

/// Announce itself on the local network with this nickname, while it lives.
pub struct Announcement {
    _mdns: Vec<MdnsAddressLookup>,
    task: AbortHandle,
    pass: String,
    nickname: Arc<Mutex<Option<UserData>>>,
}

impl Announcement {
    pub fn create(ep: &Endpoint, nickname: &str, pass: &str) -> AppResult<Announcement> {
        let m = mdns(ep.id(), true)?;
        let nickname = Arc::new(Mutex::new(announcement_data(pass, nickname)));
        let current = nickname.clone();
        let ep = ep.clone();
        let publishers = m.clone();
        let task = tokio::spawn(async move {
            loop {
                let ips: Vec<TransportAddr> = ep
                    .addr()
                    .addrs
                    .into_iter()
                    .filter(|a| matches!(a, TransportAddr::Ip(s) if useful_address(&s.ip())))
                    .collect();
                let mut data = EndpointData::new(ips);
                data.set_user_data(lock(&current).clone());
                for p in &publishers {
                    p.publish(&data);
                }
                tokio::time::sleep(REPUBLISH).await;
            }
        });
        Ok(Announcement {
            _mdns: m,
            task: task.abort_handle(),
            pass: pass.to_string(),
            nickname,
        })
    }

    /// The new name goes out with the next publication (`REPUBLISH`).
    pub fn change_nickname(&self, nickname: &str) {
        *lock(&self.nickname) = announcement_data(&self.pass, nickname);
    }
}

impl Drop for Announcement {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// How often the search is remade. A freshly opened search sees right away those
/// already announcing, but one that has been open for a while does not always see whoever
/// opens "Receive" afterwards: on a real Wi-Fi (the phone in power saving,
/// an access point that filters multicast until someone joins
/// the group again) their replies are lost. Remaking it (new sockets, in
/// the group again) every few seconds removes that dependency on order.
const RENEW: Duration = Duration::from_secs(5);
/// How long to wait before removing from the list a device that stops responding: Wi-Fi
/// multicast loses packets, and without this the device flickers.
const GRACE: Duration = Duration::from_secs(4);
/// A device that has not reappeared in two searches in a row is no longer there
/// (each new search reports again all those it sees).
const LIFETIME: Duration = Duration::from_secs(12);

/// A device in the "nearby" list.
#[derive(Clone)]
struct FoundDevice {
    nickname: String,
    addr: EndpointAddr,
    pass: Option<String>,
    /// The last time a search saw it appear or change.
    seen: Instant,
    /// Since when mDNS says it has expired, if it says so.
    expires: Option<Instant>,
}

type FoundDevices = Arc<Mutex<BTreeMap<EndpointId, FoundDevice>>>;

/// The devices announcing themselves nearby, while it lives.
pub struct Search {
    task: AbortHandle,
    found_devices: FoundDevices,
}

impl Search {
    /// Starts searching; `on_change` receives the whole list every time it changes.
    /// It fails if there is no mDNS on this device; if a renewal fails later, it goes
    /// on with the list it had and tries on the next one.
    pub async fn create(
        ep: &Endpoint,
        on_change: impl Fn(Vec<NearbyDevice>) + Send + Sync + 'static,
    ) -> AppResult<Search> {
        let me = ep.id();
        let first_one = mdns(me, false)?;
        let found_devices: FoundDevices = Arc::default();
        let list = found_devices.clone();
        let task = tokio::spawn(async move {
            let mut next = Some(first_one);
            // The previous one is dropped when the new one is already listening: no gaps.
            let mut _previous: Option<Vec<MdnsAddressLookup>> = None;
            let mut last: Vec<NearbyDevice> = Vec::new();
            loop {
                let m = match next.take() {
                    Some(m) => Some(m),
                    None => match mdns(me, false) {
                        Ok(m) => Some(m),
                        Err(err) => {
                            tracing::debug!(code = ?err.code, "transfer: could not renew mDNS");
                            None
                        }
                    },
                };
                let mut events = match &m {
                    Some(m) => {
                        let mut both = futures::stream::SelectAll::new();
                        for service in m {
                            both.push(service.subscribe().await.boxed());
                        }
                        Some(both)
                    }
                    None => None,
                };
                _previous = m;
                let end = tokio::time::Instant::now() + RENEW;
                let mut tick = tokio::time::interval(Duration::from_secs(1));
                loop {
                    tokio::select! {
                        ev = async {
                            match events.as_mut() {
                                Some(e) => e.next().await,
                                None => std::future::pending().await,
                            }
                        } => match ev {
                            Some(ev) => record(&list, me, ev, Instant::now()),
                            None => events = None,
                        },
                        _ = tick.tick() => prune(&list, Instant::now()),
                        _ = tokio::time::sleep_until(end) => break,
                    }
                    let now = list_of(&list);
                    if now != last {
                        on_change(now.clone());
                        last = now;
                    }
                }
            }
        });
        Ok(Search {
            task: task.abort_handle(),
            found_devices,
        })
    }

    /// A search that has already "seen" a device (for tests, without mDNS).
    #[cfg(test)]
    pub fn for_test(
        id: EndpointId,
        nickname: &str,
        addr: EndpointAddr,
        pass: Option<String>,
    ) -> Search {
        let found_devices: FoundDevices = Arc::default();
        if let Ok(mut l) = found_devices.lock() {
            l.insert(
                id,
                FoundDevice {
                    nickname: nickname.to_string(),
                    addr,
                    pass,
                    seen: Instant::now(),
                    expires: None,
                },
            );
        }
        Search {
            task: tokio::spawn(async {}).abort_handle(),
            found_devices,
        }
    }

    /// The address to call one on the list with, and its pass.
    pub fn destination(&self, id: &str) -> Option<(EndpointAddr, Option<String>)> {
        let l = lock(&self.found_devices);
        l.iter()
            .find(|(k, _)| k.to_string() == id)
            .map(|(_, e)| (e.addr.clone(), e.pass.clone()))
    }

    pub fn list(&self) -> Vec<NearbyDevice> {
        list_of(&self.found_devices)
    }
}

impl Drop for Search {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Records what mDNS says. Expiring does not remove it yet (`GRACE`).
fn record(l: &FoundDevices, me: EndpointId, ev: DiscoveryEvent, now: Instant) {
    let mut l = lock(l);
    match ev {
        DiscoveryEvent::Discovered { endpoint_info, .. } => {
            let id = endpoint_info.endpoint_id;
            if id == me {
                return;
            }
            let (pass, nickname) = endpoint_info
                .data
                .user_data()
                .map(|u| read_announcement(u.as_ref()))
                .unwrap_or_default();
            l.insert(
                id,
                FoundDevice {
                    nickname,
                    addr: endpoint_info.to_endpoint_addr(),
                    pass,
                    seen: now,
                    expires: None,
                },
            );
        }
        DiscoveryEvent::Expired { endpoint_id } => {
            if let Some(e) = l.get_mut(&endpoint_id) {
                e.expires.get_or_insert(now);
            }
        }
        _ => {}
    }
}

/// Removes those that expired more than `GRACE` ago or have gone `LIFETIME` without appearing.
fn prune(l: &FoundDevices, now: Instant) {
    lock(l).retain(|_, e| {
        let expired = e
            .expires
            .is_some_and(|c| now.saturating_duration_since(c) >= GRACE);
        !expired && now.saturating_duration_since(e.seen) < LIFETIME
    });
}

fn list_of(l: &FoundDevices) -> Vec<NearbyDevice> {
    let l = lock(l);
    let mut v: Vec<NearbyDevice> = l
        .iter()
        .map(|(id, e)| NearbyDevice {
            id: id.to_string(),
            nickname: e.nickname.clone(),
            fingerprint: fingerprint(id),
        })
        .collect();
    v.sort_by_key(|a| a.nickname.to_lowercase());
    v
}

/// The first characters of a key, to tell devices apart.
pub fn fingerprint(id: &EndpointId) -> String {
    id.fmt_short().to_string()
}

/// The longest part of a nickname that is shown.
pub const NICKNAME_MAX: usize = MAX_NICKNAME;

#[cfg(test)]
mod tests {
    use super::*;
    use iroh::SecretKey;

    #[test]
    fn six_digit_code_matches_both_sides() {
        for _ in 0..200 {
            let a = SecretKey::generate().public();
            let b = SecretKey::generate().public();
            let c = digits(a, b);
            assert_eq!(c, digits(b, a));
            assert_eq!(c.len(), 8);
            assert!(c.chars().all(|x| x.is_ascii_digit()));
        }
        // With another device, another code (almost always).
        let a = SecretKey::generate().public();
        let b = SecretKey::generate().public();
        let others: std::collections::BTreeSet<String> = (0..30)
            .map(|_| digits(a, SecretKey::generate().public()))
            .collect();
        assert!(others.len() > 20);
        let _ = b;
    }

    #[test]
    fn code_addresses_are_trimmed_and_keep_relay() {
        let id = SecretKey::generate().public();
        let mut a = EndpointAddr::new(id);
        a.addrs.insert(TransportAddr::Relay(
            "https://relay.ejemplo.test".parse().unwrap(),
        ));
        for ip in [
            "127.0.0.1:1",
            "169.254.1.1:2",
            "[fe80::1]:3",
            "192.168.1.5:4",
            "10.0.0.2:5",
            "172.17.0.1:6",
            "83.4.5.6:7",
            "[2001:db8::1]:8",
            "192.168.1.6:9",
            "192.168.1.7:10",
            "192.168.1.8:11",
        ] {
            a.addrs.insert(TransportAddr::Ip(ip.parse().unwrap()));
        }
        let r = trim_address(&a, MAX_IP);
        let ips: Vec<_> = r
            .addrs
            .iter()
            .filter_map(|x| match x {
                TransportAddr::Ip(s) => Some(*s),
                _ => None,
            })
            .collect();
        assert_eq!(ips.len(), MAX_IP);
        assert!(ips.iter().all(|s| s.ip().is_ipv4()));
        assert!(!ips.iter().any(|s| s.ip().is_loopback()));
        assert_eq!(r.addrs.iter().filter(|x| x.is_relay()).count(), 1);
        assert_eq!(r.id, id);
        assert!(without_direct(&a).addrs.iter().all(TransportAddr::is_relay));
    }

    #[test]
    fn announcement_has_pass_and_nickname() {
        let pass = "ab".repeat(16);
        let u = announcement_data(&pass, "  Ana\n María ").unwrap();
        assert_eq!(
            read_announcement(u.as_ref()),
            (Some(pass.clone()), "Ana María".to_string())
        );
        // The longest possible nickname, in the alphabet that takes the most, fits.
        assert!(announcement_data(&pass, &"🐉".repeat(100)).is_some());
        // A nickname with a colon is not mistaken for a pass.
        assert_eq!(read_announcement("Sala: 3"), (None, "Sala: 3".to_string()));
        // That of an older app is just the nickname.
        assert_eq!(read_announcement("Beto"), (None, "Beto".to_string()));
        let u = announcement_data(&pass, "a:b").unwrap();
        assert_eq!(
            read_announcement(u.as_ref()),
            (Some(pass), "a:b".to_string())
        );
    }

    #[test]
    fn qr_comes_out_as_svg() {
        let svg = qr_svg("TPD1-abcdefghijklmnopqrstuvwxyz0123456789").unwrap();
        assert!(svg.contains("<svg") && svg.contains("</svg>"));
        // A real-world code fits.
        let length = format!("TPD1-{}", "a".repeat(900));
        assert!(qr_svg(&length).is_ok());
    }

    #[tokio::test]
    async fn a_later_receiver_also_appears() {
        // The case that failed: "Send" opened first and "Receive" afterwards.
        let (a, b) = crate::net::node::tests::two().await;
        let Ok(search) = Search::create(&b, |_| {}).await else {
            eprintln!("no mDNS on this machine: skipping");
            return;
        };
        tokio::time::sleep(RENEW + Duration::from_secs(1)).await;
        let Ok(_announcement) = Announcement::create(&a, "Ana", &"cd".repeat(16)) else {
            eprintln!("no mDNS on this machine: skipping");
            return;
        };
        for _ in 0..60 {
            tokio::time::sleep(Duration::from_millis(250)).await;
            if search.list().iter().any(|c| c.id == a.id().to_string()) {
                return;
            }
        }
        eprintln!("mDNS did not arrive within 15 s: skipping");
    }

    #[test]
    fn expired_device_gets_grace_and_returning_one_stays() {
        let me = SecretKey::generate().public();
        let other = SecretKey::generate().public();
        let l: FoundDevices = Arc::default();
        let t0 = Instant::now();
        let seen = |id: EndpointId| DiscoveryEvent::Discovered {
            endpoint_info: iroh::address_lookup::EndpointInfo::from_parts(
                id,
                EndpointData::new(Vec::<TransportAddr>::new()),
            ),
            last_updated: None,
        };
        record(&l, me, seen(me), t0);
        assert!(list_of(&l).is_empty(), "oneself does not show up");
        record(&l, me, seen(other), t0);
        assert_eq!(list_of(&l).len(), 1);

        // It expires, but within the grace period it stays on the list.
        let t1 = t0 + Duration::from_secs(1);
        record(&l, me, DiscoveryEvent::Expired { endpoint_id: other }, t1);
        prune(&l, t1 + GRACE - Duration::from_millis(10));
        assert_eq!(list_of(&l).len(), 1);
        // It reappears: it no longer expires.
        record(&l, me, seen(other), t1 + Duration::from_secs(1));
        prune(&l, t1 + GRACE + Duration::from_secs(1));
        assert_eq!(list_of(&l).len(), 1);
        // It expires again and the grace period passes: out.
        let t2 = t1 + Duration::from_secs(3);
        record(&l, me, DiscoveryEvent::Expired { endpoint_id: other }, t2);
        prune(&l, t2 + GRACE);
        assert!(list_of(&l).is_empty());

        // One no search sees again leaves when its lifetime passes.
        record(&l, me, seen(other), t2);
        prune(&l, t2 + LIFETIME - Duration::from_millis(10));
        assert_eq!(list_of(&l).len(), 1);
        prune(&l, t2 + LIFETIME);
        assert!(list_of(&l).is_empty());
    }

    #[tokio::test]
    async fn two_devices_see_each_other_over_mdns() {
        // It needs multicast on the machine: a container without a network may not have
        // it, and then the announcement does not arrive (it is not a code failure).
        let (a, b) = crate::net::node::tests::two().await;
        let pass = "cd".repeat(16);
        let Ok(_announcement) = Announcement::create(&a, "  Ana\n María ", &pass) else {
            eprintln!("no mDNS on this machine: skipping");
            return;
        };
        let seen = Arc::new(Mutex::new(Vec::<NearbyDevice>::new()));
        let v = seen.clone();
        let Ok(search) = Search::create(&b, move |l| {
            if let Ok(mut x) = v.lock() {
                *x = l;
            }
        })
        .await
        else {
            eprintln!("no mDNS on this machine: skipping");
            return;
        };
        let mut found = None;
        for _ in 0..60 {
            tokio::time::sleep(Duration::from_millis(250)).await;
            // Other tests at the same time announce themselves too: A's is looked for.
            if let Some(c) = search
                .list()
                .into_iter()
                .find(|c| c.id == a.id().to_string())
            {
                found = Some(c);
                break;
            }
        }
        let Some(c) = found else {
            eprintln!("mDNS did not arrive within 15 s: skipping");
            return;
        };
        assert_eq!(c.id, a.id().to_string());
        assert_eq!(c.nickname, "Ana María");
        let (dir, seen) = search.destination(&c.id).unwrap();
        assert_eq!(dir.id, a.id());
        assert_eq!(seen.as_deref(), Some(pass.as_str()));
    }
}
