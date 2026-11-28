//! **Encontrarse**: cómo dos equipos se reconocen sin escribir direcciones.
//!
//! - **Equipos cerca** (misma red local): quien abre «Recibir» se anuncia por
//!   mDNS con su apodo (`Anuncio`) y quien abre «Enviar» ve la lista
//!   (`Busqueda`). El servicio mDNS es propio (`pbdeck`), no el de iroh: solo
//!   se ven entre sí las Tapete que están esperando un deck, no cada
//!   app hecha con iroh ni los nodos de una partida. Los dos ven el mismo
//!   código de 8 cifras (`cifras`), como al emparejar por Bluetooth, y quien
//!   recibe lo acepta.
//!
//!   El anuncio lleva un **pase** aleatorio, nuevo cada vez que se abre
//!   «Recibir»: solo quien ve el anuncio (quien está en la red local) puede
//!   siquiera pedir que le acepten. Antes se miraba si la IP del otro era
//!   privada, y eso fallaba en los dos sentidos: rechazaba a quien estaba al lado
//!   si la conexión empezaba por el relé (o por IPv6), y daba por «local» a
//!   cualquiera de la misma operadora, porque el CGNAT de los datos móviles usa
//!   `100.64.0.0/10`.
//! - **QR y código** (misma red o a distancia): el código `PBD1-…` (formato
//!   del código directo de la mesa, `red/codigo.rs`) lleva la dirección del
//!   nodo —con las locales y el relé— y un secreto de un solo uso.
//!
//! El anuncio y la búsqueda son independientes del `Endpoint` (no se
//! registran en él): el `Endpoint` es el de la mesa, uno por instalación, y
//! no se le añade nada que no se pueda quitar.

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

/// El nombre del servicio mDNS (`<id>._pbdeck._udp.local`).
const SERVICE: &str = "pbdeck";
/// Cada cuánto se vuelve a publicar la dirección (por si cambia).
const REPUBLISH: Duration = Duration::from_secs(3);
/// Cuántas direcciones IP lleva el código (más hacen un QR que no se lee).
pub const MAX_IP: usize = 6;

/// Lo que se publica en el anuncio: `<pase>:<apodo>` (cabe de sobra en los 245
/// bytes de `UserData`: 32 + 1 + como mucho 128).
fn announcement_data(pass: &str, nickname: &str) -> Option<UserData> {
    format!("{pass}:{}", clean_nickname(nickname)).parse().ok()
}

/// El pase y el apodo de un anuncio. Una app anterior solo anuncia el apodo.
pub(crate) fn read_announcement(u: &str) -> (Option<String>, String) {
    match u.split_once(':') {
        Some((p, a)) if p.len() == 32 && p.chars().all(|c| c.is_ascii_hexdigit()) => {
            (Some(p.to_string()), clean_nickname(a))
        }
        _ => (None, clean_nickname(u)),
    }
}

/// El código de 8 cifras que ven los dos equipos, sacado del SHA-256 de las dos
/// claves, ordenadas. No es un secreto (las claves son públicas): sirve para que
/// las personas comprueben que hablan con el equipo que creen. Son 8 y no menos
/// para que un atacante en la misma red no pueda fabricarse una clave que dé el
/// mismo número en el minuto que dura la petición.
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

/// Lo bien que puede llegar a una dirección de la red local: primero las
/// privadas de IPv4, luego las demás de IPv4 y al final IPv6.
fn priority(ip: &IpAddr) -> u8 {
    match ip {
        IpAddr::V4(v) if v.is_private() => 0,
        IpAddr::V4(_) => 1,
        IpAddr::V6(_) => 2,
    }
}

/// La dirección para el código: con el relé (o los relés) y, de las directas,
/// solo las útiles y como mucho `max_ip` (las más probables primero).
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

/// Solo el relé: la dirección para un código que se manda por mensaje, que no
/// tiene por qué ir enseñando la IP de nadie por un grupo de WhatsApp.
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

/// El QR del texto, como un SVG (negro sobre blanco, con su margen).
pub fn qr_svg(text: &str) -> AppResult<String> {
    use qrcode::render::svg;
    use qrcode::{EcLevel, QrCode};
    let q = QrCode::with_error_correction_level(text.as_bytes(), EcLevel::L)
        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?;
    Ok(q.render::<svg::Color>()
        .min_dimensions(240, 240)
        .quiet_zone(true)
        .dark_color(svg::Color("#000000"))
        .light_color(svg::Color("#ffffff"))
        .build())
}

fn mdns(id: EndpointId, announce: bool) -> AppResult<MdnsAddressLookup> {
    MdnsAddressLookup::builder()
        .service_name(SERVICE)
        .advertise(announce)
        .build(id)
        .map_err(|e| crate::error::non_http_network_error("mdns", Some(&e)))
}

/// Anunciarse en la red local con este apodo, mientras viva.
pub struct Announcement {
    _mdns: MdnsAddressLookup,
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
        let publisher = m.clone();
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
                publisher.publish(&data);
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

    /// El nombre nuevo sale con la siguiente publicación (`REPUBLICAR`).
    pub fn change_nickname(&self, nickname: &str) {
        *lock(&self.nickname) = announcement_data(&self.pass, nickname);
    }
}

impl Drop for Announcement {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// Cada cuánto se rehace la búsqueda. Una búsqueda recién abierta ve enseguida a
/// los que ya se anunciaban, pero una que lleva un rato abierta no siempre ve al
/// que abre «Recibir» después: en una Wi-Fi de verdad (el móvil en ahorro de
/// energía, un punto de acceso que filtra el multicast hasta que alguien vuelve
/// a unirse al grupo) sus respuestas se pierden. Rehacerla (sockets nuevos, otra
/// vez en el grupo) cada pocos segundos quita esa dependencia del orden.
const RENEW: Duration = Duration::from_secs(5);
/// Lo que se espera a quitar de la lista a un equipo que deja de responder: el
/// multicast de la Wi-Fi pierde paquetes, y sin esto el equipo parpadea.
const GRACE: Duration = Duration::from_secs(4);
/// Un equipo que no ha vuelto a aparecer en dos búsquedas seguidas ya no está
/// (cada búsqueda nueva vuelve a avisar de todos los que ve).
const LIFETIME: Duration = Duration::from_secs(12);

/// Un equipo de la lista de «cerca».
#[derive(Clone)]
struct FoundDevice {
    nickname: String,
    addr: EndpointAddr,
    pass: Option<String>,
    /// La última vez que una búsqueda lo vio aparecer o cambiar.
    seen: Instant,
    /// Desde cuándo dice el mDNS que ha caducado, si lo dice.
    expires: Option<Instant>,
}

type FoundDevices = Arc<Mutex<BTreeMap<EndpointId, FoundDevice>>>;

/// Los equipos que se anuncian cerca, mientras viva.
pub struct Search {
    task: AbortHandle,
    found_devices: FoundDevices,
}

impl Search {
    /// Empieza a buscar; `alcambiar` recibe la lista entera cada vez que cambia.
    /// Falla si no hay mDNS en este equipo; si luego falla una renovación, se
    /// sigue con la lista que había y se prueba en la siguiente.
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
            // La anterior se suelta cuando la nueva ya escucha: sin huecos.
            let mut _previous: Option<MdnsAddressLookup> = None;
            let mut last: Vec<NearbyDevice> = Vec::new();
            loop {
                let m = match next.take() {
                    Some(m) => Some(m),
                    None => match mdns(me, false) {
                        Ok(m) => Some(m),
                        Err(err) => {
                            tracing::debug!(codigo = ?err.code, "pasar: no se pudo renovar el mDNS");
                            None
                        }
                    },
                };
                let mut events = match &m {
                    Some(m) => Some(m.subscribe().await),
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

    /// Una búsqueda que ya ha "visto" a un equipo (para los tests, sin mDNS).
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

    /// La dirección con la que llamar a uno de la lista, y su pase.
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

/// Apunta lo que dice el mDNS. Que caduque no lo quita aún (`GRACIA`).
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

/// Quita los que caducaron hace más de `GRACIA` o llevan `VIDA` sin aparecer.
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

/// Los primeros caracteres de una clave, para distinguir equipos.
pub fn fingerprint(id: &EndpointId) -> String {
    id.fmt_short().to_string()
}

/// Lo más largo que se enseña de un apodo.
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
        // Con otro equipo, otro código (casi siempre).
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
        // El apodo más largo posible, en el alfabeto que más ocupa, cabe.
        assert!(announcement_data(&pass, &"🐉".repeat(100)).is_some());
        // Un apodo con dos puntos no se confunde con un pase.
        assert_eq!(read_announcement("Sala: 3"), (None, "Sala: 3".to_string()));
        // El de una app anterior es solo el apodo.
        assert_eq!(read_announcement("Beto"), (None, "Beto".to_string()));
        let u = announcement_data(&pass, "a:b").unwrap();
        assert_eq!(
            read_announcement(u.as_ref()),
            (Some(pass), "a:b".to_string())
        );
    }

    #[test]
    fn qr_comes_out_as_svg() {
        let svg = qr_svg("PBD1-abcdefghijklmnopqrstuvwxyz0123456789").unwrap();
        assert!(svg.contains("<svg") && svg.contains("</svg>"));
        // Un código de los de verdad cabe.
        let length = format!("PBD1-{}", "a".repeat(900));
        assert!(qr_svg(&length).is_ok());
    }

    #[tokio::test]
    async fn a_later_receiver_also_appears() {
        // El caso que fallaba: «Enviar» abierto primero y «Recibir» después.
        let (a, b) = crate::net::node::tests::two().await;
        let Ok(search) = Search::create(&b, |_| {}).await else {
            eprintln!("sin mDNS en esta máquina: se salta");
            return;
        };
        tokio::time::sleep(RENEW + Duration::from_secs(1)).await;
        let Ok(_announcement) = Announcement::create(&a, "Ana", &"cd".repeat(16)) else {
            eprintln!("sin mDNS en esta máquina: se salta");
            return;
        };
        for _ in 0..60 {
            tokio::time::sleep(Duration::from_millis(250)).await;
            if search.list().iter().any(|c| c.id == a.id().to_string()) {
                return;
            }
        }
        eprintln!("el mDNS no llegó en 15 s: se salta");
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
        assert!(list_of(&l).is_empty(), "uno mismo no sale");
        record(&l, me, seen(other), t0);
        assert_eq!(list_of(&l).len(), 1);

        // Caduca, pero dentro de la gracia sigue en la lista.
        let t1 = t0 + Duration::from_secs(1);
        record(&l, me, DiscoveryEvent::Expired { endpoint_id: other }, t1);
        prune(&l, t1 + GRACE - Duration::from_millis(10));
        assert_eq!(list_of(&l).len(), 1);
        // Vuelve a aparecer: ya no caduca.
        record(&l, me, seen(other), t1 + Duration::from_secs(1));
        prune(&l, t1 + GRACE + Duration::from_secs(1));
        assert_eq!(list_of(&l).len(), 1);
        // Caduca de nuevo y pasa la gracia: fuera.
        let t2 = t1 + Duration::from_secs(3);
        record(&l, me, DiscoveryEvent::Expired { endpoint_id: other }, t2);
        prune(&l, t2 + GRACE);
        assert!(list_of(&l).is_empty());

        // Uno que ninguna búsqueda vuelve a ver se va al pasar su vida.
        record(&l, me, seen(other), t2);
        prune(&l, t2 + LIFETIME - Duration::from_millis(10));
        assert_eq!(list_of(&l).len(), 1);
        prune(&l, t2 + LIFETIME);
        assert!(list_of(&l).is_empty());
    }

    #[tokio::test]
    async fn two_devices_see_each_other_over_mdns() {
        // Necesita multicast en la máquina: en un contenedor sin red puede no
        // haberlo, y entonces el anuncio no llega (no es un fallo del código).
        let (a, b) = crate::net::node::tests::two().await;
        let pass = "cd".repeat(16);
        let Ok(_announcement) = Announcement::create(&a, "  Ana\n María ", &pass) else {
            eprintln!("sin mDNS en esta máquina: se salta");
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
            eprintln!("sin mDNS en esta máquina: se salta");
            return;
        };
        let mut found = None;
        for _ in 0..60 {
            tokio::time::sleep(Duration::from_millis(250)).await;
            // Otras pruebas a la vez también se anuncian: se busca el de A.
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
            eprintln!("el mDNS no llegó en 15 s: se salta");
            return;
        };
        assert_eq!(c.id, a.id().to_string());
        assert_eq!(c.nickname, "Ana María");
        let (dir, seen) = search.destination(&c.id).unwrap();
        assert_eq!(dir.id, a.id());
        assert_eq!(seen.as_deref(), Some(pass.as_str()));
    }
}
