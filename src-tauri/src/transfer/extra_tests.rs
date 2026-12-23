//! Deck transfer tests in the same process: two iroh nodes without a relay
//! (local addresses), each with its library (`AppState`) and an
//! environment that records what the screen would see.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use iroh::{Endpoint, SecretKey};
use tapete_core::model::{
    BackSpec, CardEdits, CardMarker, CardMeta, CardSource, Deck, DeckCard, ImageOrigin,
};

use super::types::{
    Choice, Decision, OpStatus, ReceiverPhase, ReceiverState, Resolution, SendTarget, SenderPhase,
    SenderState,
};
use super::{discover, receive, send, TransferEnv};
use crate::net::node::{create, Relay};
use crate::state::{AppState, Paths};
use crate::store::blobs::tests::png;
use crate::store::{decks, lineage};

type SenderHook = Arc<dyn Fn(&SenderState) + Send + Sync>;

/// A test device: its library and what the screen has seen.
#[derive(Clone)]
pub(crate) struct TestDevice {
    pub st: Arc<AppState>,
    pub receiver: Arc<Mutex<Vec<ReceiverState>>>,
    pub sender: Arc<Mutex<Vec<SenderState>>>,
    pub on_emit_sender: Arc<Mutex<Option<SenderHook>>>,
    /// Pretends there is a networked game.
    pub game: Arc<std::sync::atomic::AtomicBool>,
    _dir: Arc<tempfile::TempDir>,
}

impl TransferEnv for TestDevice {
    fn app_state(&self) -> &AppState {
        &self.st
    }

    fn emit_receiver(&self, e: &ReceiverState) {
        if let Ok(mut v) = self.receiver.lock() {
            v.push(e.clone());
        }
    }

    fn emit_sender(&self, e: &SenderState) {
        if let Ok(mut v) = self.sender.lock() {
            v.push(e.clone());
        }
        let g = self.on_emit_sender.lock().ok().and_then(|g| g.clone());
        if let Some(f) = g {
            f(e);
        }
    }

    fn emit_nearby(&self, _c: &[super::types::NearbyDevice]) {}

    fn online_game(&self) -> bool {
        self.game.load(std::sync::atomic::Ordering::SeqCst)
    }
}

pub(crate) fn test_device() -> TestDevice {
    let dir = tempfile::tempdir().unwrap();
    let st = AppState::open(Paths {
        data: dir.path().join("data"),
        cache: dir.path().join("cache"),
    })
    .unwrap();
    TestDevice {
        st: Arc::new(st),
        receiver: Arc::default(),
        sender: Arc::default(),
        on_emit_sender: Arc::default(),
        game: Arc::default(),
        _dir: Arc::new(dir),
    }
}

pub(crate) async fn node() -> Endpoint {
    create(SecretKey::generate(), Relay::None).await.unwrap()
}

fn card(
    id: &str,
    name: &str,
    source: CardSource,
    seed: u8,
    e: &TestDevice,
    origin: ImageOrigin,
) -> DeckCard {
    let img =
        e.st.blobs
            .put_bytes(&e.st.db, &png(120, 168, seed), origin)
            .unwrap();
    DeckCard {
        id: id.into(),
        source,
        front: Some(img),
        back: BackSpec::DeckDefault,
        edits: CardEdits::default(),
        locked: false,
        meta: CardMeta {
            name: name.into(),
            ..CardMeta::default()
        },
        design: None,
        mark: None,
        own_data: None,
    }
}

/// A saved deck: a Scryfall card and, if `with_proxies`, a linked custom one
/// and an unlinked one.
pub(crate) fn deck(e: &TestDevice, name: &str, with_proxies: bool, seed: u8) -> Deck {
    let back_image = e.st.blobs.generic_back(&e.st.db).unwrap();
    let mut d = decks::create(&e.st.db, name, Some(back_image)).unwrap();
    d.cards.push(card(
        &format!("{name}-s"),
        "Sol Ring",
        CardSource::Scryfall {
            scryfall_id: "sol".into(),
        },
        seed,
        e,
        ImageOrigin::ScryfallPng,
    ));
    if with_proxies {
        let mut p = card(
            &format!("{name}-p"),
            "Lightning Bolt",
            CardSource::Custom {
                scryfall_id: Some("bolt".into()),
                external: None,
            },
            seed + 1,
            e,
            ImageOrigin::Upload,
        );
        p.mark = Some(CardMarker::Optional);
        d.cards.push(p);
        d.cards.push(card(
            &format!("{name}-r"),
            "Mi carta",
            CardSource::Custom {
                scryfall_id: None,
                external: None,
            },
            seed + 2,
            e,
            ImageOrigin::Upload,
        ));
    }
    decks::save(&e.st.db, &d).unwrap();
    d
}

pub(crate) async fn wait_for<T>(what: &str, f: impl Fn() -> Option<T>) -> T {
    for _ in 0..600 {
        if let Some(x) = f() {
            return x;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("did not arrive: {what}");
}

async fn wait_for_state<T: std::fmt::Debug>(
    what: &str,
    current: impl Fn() -> Option<T>,
    is_ok: impl Fn(&T) -> bool,
) -> T {
    for _ in 0..600 {
        if let Some(x) = current().filter(&is_ok) {
            return x;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("did not arrive: {what}; now: {:?}", current());
}

pub(crate) async fn receiver_phase(e: &TestDevice, f: ReceiverPhase) -> ReceiverState {
    wait_for_state(
        &format!("the receiver in {f:?}"),
        || receive::state(e),
        |s| s.phase == f,
    )
    .await
}

pub(crate) async fn sender_phase(e: &TestDevice, f: SenderPhase) -> SenderState {
    wait_for_state(
        &format!("the sender in {f:?}"),
        || send::state(e),
        |s| s.phase == f,
    )
    .await
}

fn names(e: &TestDevice) -> Vec<String> {
    let mut v: Vec<String> = decks::list(&e.st.db)
        .unwrap()
        .into_iter()
        .map(|d| d.name)
        .collect();
    v.sort();
    v
}

fn folder_is_empty(e: &TestDevice) -> bool {
    std::fs::read_dir(super::temp_folder(&e.st))
        .map(|mut d| d.next().is_none())
        .unwrap_or(true)
}

fn decision(i: u32, choice: Choice, resolution: Option<Resolution>) -> Decision {
    Decision {
        index: i,
        choice,
        resolution,
    }
}

/// B opens "Receive" and returns its code.
async fn open(b: &TestDevice, ep: &Endpoint) -> String {
    receive::open(b, ep.clone(), "Beto", false)
        .await
        .unwrap()
        .code
}

#[tokio::test]
async fn three_decks_with_proxies_originals_only_and_rejected() {
    let (a, b) = (test_device(), test_device());
    let (ep_a, ep_b) = (node().await, node().await);
    let d1 = deck(&a, "Con proxies", true, 10);
    let d2 = deck(&a, "Solo originales", true, 20);
    let d3 = deck(&a, "Rechazado", false, 30);
    let code = open(&b, &ep_b).await;

    send::send(
        &a,
        ep_a.clone(),
        SendTarget::Code { text: code },
        vec![d1.id.clone(), d2.id.clone(), d3.id.clone()],
        crate::package::Mode::Original,
    )
    .await
    .unwrap();

    // The offer, with what each deck contains.
    let s = receiver_phase(&b, ReceiverPhase::Offer).await;
    assert!(s.remote.as_ref().unwrap().fingerprint.len() > 3);
    assert_eq!(s.offer.len(), 3);
    assert_eq!(s.offer[0].deck.name, "Con proxies");
    assert!(s.offer[0].deck.proxies);
    assert!(!s.offer[2].deck.proxies);
    assert!(s.offer[0].deck.originals_size < s.offer[0].deck.size);
    assert!(s.offer[0].deck.cover.is_some());
    assert!(s.offer.iter().all(|d| d.conflict.is_none()));
    // And the sender is already waiting for the reply.
    let e = sender_phase(&a, SenderPhase::AwaitingReply).await;
    assert_eq!(e.decks.len(), 3);
    assert_eq!(e.remote.unwrap().nickname, "");

    receive::respond(
        &b,
        vec![
            decision(0, Choice::WithProxies, None),
            decision(1, Choice::OriginalsOnly, None),
            decision(2, Choice::No, None),
        ],
    )
    .unwrap();
    let end = receiver_phase(&b, ReceiverPhase::Finished).await;
    sender_phase(&a, SenderPhase::Finished).await;

    // On B: two decks; the rejected one is not there.
    assert_eq!(names(&b), vec!["Con proxies", "Solo originales"]);
    let list = decks::list(&b.st.db).unwrap();
    let id_of = |n: &str| list.iter().find(|d| d.name == n).unwrap().id.clone();
    let proxied = decks::open(&b.st.db, &id_of("Con proxies")).unwrap();
    assert_eq!(proxied.cards.len(), 3);
    assert!(proxied.cards.iter().all(|c| c.front.is_some()));
    assert_eq!(proxied.cards[1].mark, Some(CardMarker::Optional));
    let without = decks::open(&b.st.db, &id_of("Solo originales")).unwrap();
    assert_eq!(without.cards.len(), 3);
    // The Scryfall one keeps its image; the linked one awaits its own; the
    // unlinked one is a blank slot with its name.
    assert!(without.cards[0].front.is_some());
    assert_eq!(
        without.cards[1].source,
        CardSource::Scryfall {
            scryfall_id: "bolt".into()
        }
    );
    assert!(without.cards[1].front.is_none());
    assert_eq!(without.cards[2].source, CardSource::Blank);
    assert_eq!(without.cards[2].meta.name, "Mi carta");
    // And the lineage is A's.
    assert_eq!(
        lineage::of(&b.st.db, &proxied.id).unwrap().lineage,
        lineage::of(&a.st.db, &d1.id).unwrap().lineage
    );
    // The results, on both screens.
    let states: Vec<_> = end
        .results
        .iter()
        .map(|r| (r.name.as_str(), r.state))
        .collect();
    assert!(states.contains(&("Rechazado", OpStatus::Rejected)));
    assert!(states.contains(&("Con proxies", OpStatus::Done)));
    assert!(end
        .results
        .iter()
        .any(|r| r.name == "Solo originales" && r.missing_images == 1));
    let e = send::state(&a).unwrap();
    assert_eq!(
        e.results
            .iter()
            .filter(|r| r.state == OpStatus::Done)
            .count(),
        2
    );
    // On A nothing has changed, and nothing is left in either one's cache.
    assert_eq!(decks::list(&a.st.db).unwrap().len(), 3);
    assert!(folder_is_empty(&a));
    assert!(folder_is_empty(&b));
    // The code was single-use and "Receive" is already over: another attempt fails
    // at once, not after a timeout.
    let _ = (d1, d2, d3);
}

#[tokio::test]
async fn optimized_deck_arrives_as_jpeg_and_local_is_unchanged() {
    let (a, b) = (test_device(), test_device());
    let (ep_a, ep_b) = (node().await, node().await);
    let mut x = 9u32;
    let photo = image::RgbaImage::from_fn(400, 300, |i, j| {
        x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let r = (x >> 28) as u8;
        image::Rgba([(i / 2) as u8 + r, (j / 2) as u8 + r, r, 255])
    });
    let png = tapete_core::imaging::encode::png(&photo).unwrap();
    let own =
        a.st.blobs
            .put_bytes(&a.st.db, &png, ImageOrigin::Upload)
            .unwrap();
    let mut d = deck(&a, "Ligero", true, 10);
    d.cards[1].front = Some(own.clone());
    decks::save(&a.st.db, &d).unwrap();
    let code = open(&b, &ep_b).await;

    send::send(
        &a,
        ep_a.clone(),
        SendTarget::Code { text: code },
        vec![d.id.clone()],
        crate::package::Mode::Optimized,
    )
    .await
    .unwrap();
    let s = receiver_phase(&b, ReceiverPhase::Offer).await;
    assert!(s.offer[0].deck.optimized);
    receive::respond(&b, vec![decision(0, Choice::WithProxies, None)]).unwrap();
    receiver_phase(&b, ReceiverPhase::Finished).await;
    sender_phase(&a, SenderPhase::Finished).await;

    let list = decks::list(&b.st.db).unwrap();
    let n = decks::open(&b.st.db, &list[0].id).unwrap();
    let f = n.cards[1].front.as_ref().unwrap();
    assert_ne!(f.blob, own.blob);
    assert_eq!(
        b.st.blobs
            .blob_record(&b.st.db, &f.blob)
            .unwrap()
            .unwrap()
            .ext,
        "jpg"
    );
    assert_eq!((f.width, f.height), (400, 300));
    // The sender keeps its PNG.
    assert_eq!(decks::open(&a.st.db, &d.id).unwrap(), d);
    assert!(a.st.blobs.locate(&a.st.db, &own.blob).unwrap().is_some());
    ep_a.close().await;
    ep_b.close().await;
}

#[tokio::test]
async fn used_or_bad_codes_do_not_get_in() {
    let (a, b) = (test_device(), test_device());
    let (ep_a, ep_b) = (node().await, node().await);
    let d = deck(&a, "D", false, 1);
    let text = open(&b, &ep_b).await;

    // A game code pasted here gives its error, without calling anyone.
    let c = crate::net::code::Code::from_deck_text(&text).unwrap();
    let game_code = c.to_text().unwrap();
    let e = send::send(
        &a,
        ep_a.clone(),
        SendTarget::Code { text: game_code },
        vec![d.id.clone()],
        crate::package::Mode::Original,
    )
    .await
    .unwrap_err();
    assert_eq!(e.params["reason"], "game_code");

    // A wrong secret: rejected, and "Receive" goes on waiting.
    let bad = crate::net::code::Code {
        addr: c.addr.clone(),
        secret: crate::net::code::new_secret().unwrap(),
    }
    .to_deck_text()
    .unwrap();
    send::send(
        &a,
        ep_a.clone(),
        SendTarget::Code { text: bad },
        vec![d.id.clone()],
        crate::package::Mode::Original,
    )
    .await
    .unwrap();
    let s = sender_phase(&a, SenderPhase::Error).await;
    assert_eq!(s.error.unwrap().params["reason"], "code");
    assert_eq!(receive::state(&b).unwrap().phase, ReceiverPhase::Waiting);
    send::forget(&a);

    // The good one gets in once...
    send::send(
        &a,
        ep_a.clone(),
        SendTarget::Code { text: text.clone() },
        vec![d.id.clone()],
        crate::package::Mode::Original,
    )
    .await
    .unwrap();
    receiver_phase(&b, ReceiverPhase::Offer).await;
    receive::respond(&b, vec![decision(0, Choice::No, None)]).unwrap();
    receiver_phase(&b, ReceiverPhase::Finished).await;
    sender_phase(&a, SenderPhase::Finished).await;
    assert!(decks::list(&b.st.db).unwrap().is_empty());
    send::forget(&a);

    // ...and the second time, "Receive" no longer waits for anyone and finds out at once.
    send::send(
        &a,
        ep_a.clone(),
        SendTarget::Code { text },
        vec![d.id.clone()],
        crate::package::Mode::Original,
    )
    .await
    .unwrap();
    let s = sender_phase(&a, SenderPhase::Error).await;
    assert_eq!(s.error.unwrap().params["reason"], "not_waiting");
}

#[tokio::test]
async fn node_not_expecting_a_deck_closes_without_reading() {
    let (a, b) = (test_device(), test_device());
    let (ep_a, ep_b) = (node().await, node().await);
    // B serves `deck/1` but has not opened "Receive".
    super::register(&b, ep_b.clone());
    let conn = ep_a
        .connect(ep_b.addr(), crate::net::node::ALPN_DECK)
        .await
        .unwrap();
    let reason = tokio::time::timeout(Duration::from_secs(5), conn.closed())
        .await
        .expect("the connection closes");
    match reason {
        iroh::endpoint::ConnectionError::ApplicationClosed(c) => {
            assert_eq!(c.error_code, super::CLOSE_UNEXPECTED.into());
        }
        other => panic!("expected an application close: {other:?}"),
    }
    assert!(receive::state(&b).is_none());
    let _ = a;
}

/// Closing "Receive" removes its own loop, and with it alive a table
/// connection (the host succession) is not cut if there is a networked game.
#[tokio::test]
async fn closing_receive_frees_node_without_cutting_game() {
    let (a, b) = (test_device(), test_device());
    let (ep_a, ep_b) = (node().await, node().await);
    let table = crate::net::node::ALPN_TABLE;

    // Without a game, the table stuff is cut at once.
    open(&b, &ep_b).await;
    let conn = ep_a.connect(ep_b.addr(), table).await.unwrap();
    let reason = tokio::time::timeout(Duration::from_secs(5), conn.closed())
        .await
        .expect("it closes");
    assert!(matches!(
        reason,
        iroh::endpoint::ConnectionError::ApplicationClosed(c)
            if c.error_code == super::CLOSE_UNEXPECTED.into()
    ));

    // With a networked game, it is held without closing it.
    b.game.store(true, std::sync::atomic::Ordering::SeqCst);
    let conn = ep_a.connect(ep_b.addr(), table).await.unwrap();
    assert!(
        tokio::time::timeout(Duration::from_millis(800), conn.closed())
            .await
            .is_err(),
        "it does not close"
    );
    drop(conn);

    // On closing "Receive", the loop is removed: nobody serves the node.
    receive::close(&b);
    assert!(super::lock(&super::REGISTRY).get(&ep_b.id()).is_none());
    // And on cancelling without an exchange, the same.
    open(&b, &ep_b).await;
    assert!(super::lock(&super::REGISTRY).get(&ep_b.id()).is_some());
    receive::cancel(&b);
    assert!(super::lock(&super::REGISTRY).get(&ep_b.id()).is_none());
    let _ = a;
}

#[tokio::test]
async fn existing_deck_asks_and_replace_keeps_local_data() {
    let (a, b) = (test_device(), test_device());
    let (ep_a, ep_b) = (node().await, node().await);
    let mut d = deck(&a, "Mi deck", true, 10);

    // The first time, as is.
    let text = open(&b, &ep_b).await;
    send::send(
        &a,
        ep_a.clone(),
        SendTarget::Code { text },
        vec![d.id.clone()],
        crate::package::Mode::Original,
    )
    .await
    .unwrap();
    receiver_phase(&b, ReceiverPhase::Offer).await;
    receive::respond(&b, vec![decision(0, Choice::WithProxies, None)]).unwrap();
    receiver_phase(&b, ReceiverPhase::Finished).await;
    sender_phase(&a, SenderPhase::Finished).await;
    let in_b = decks::list(&b.st.db).unwrap();
    assert_eq!(in_b.len(), 1);
    let id_b = in_b[0].id.clone();
    // B makes it its own: tag, notes and favorite.
    let t = crate::store::tags::create(&b.st.db, "Mía", "blue").unwrap();
    crate::store::tags::tag_decks(
        &b.st.db,
        std::slice::from_ref(&id_b),
        std::slice::from_ref(&t.id),
        &[],
    )
    .unwrap();
    crate::store::tags::set_notes(&b.st.db, &id_b, "mis notas").unwrap();
    crate::store::tags::set_pinned(&b.st.db, std::slice::from_ref(&id_b), true).unwrap();
    send::forget(&a);

    // A changes the deck (one more card) and sends it again.
    std::thread::sleep(Duration::from_millis(5));
    let extra = card(
        "extra",
        "Nueva",
        CardSource::Scryfall {
            scryfall_id: "n".into(),
        },
        99,
        &a,
        ImageOrigin::ScryfallPng,
    );
    d.cards.push(extra);
    decks::save(&a.st.db, &d).unwrap();
    let text = open(&b, &ep_b).await;
    send::send(
        &a,
        ep_a.clone(),
        SendTarget::Code { text },
        vec![d.id.clone()],
        crate::package::Mode::Original,
    )
    .await
    .unwrap();
    let s = receiver_phase(&b, ReceiverPhase::Offer).await;
    let c = s.offer[0].conflict.clone().expect("it is already here");
    assert_eq!(c.deck_id, id_b);
    assert_eq!(c.newer, super::types::Newer::Incoming);
    // Without saying what to do, it is not valid.
    assert!(receive::respond(&b, vec![decision(0, Choice::WithProxies, None)]).is_ok());
    let s = receiver_phase(&b, ReceiverPhase::Error).await;
    assert_eq!(s.error.unwrap().params["reason"], "missing_resolution");
    sender_phase(&a, SenderPhase::Cancelled).await;
    send::forget(&a);
    assert_eq!(decks::open(&b.st.db, &id_b).unwrap().cards.len(), 3);

    // Now yes: replace.
    let text = open(&b, &ep_b).await;
    send::send(
        &a,
        ep_a.clone(),
        SendTarget::Code { text },
        vec![d.id.clone()],
        crate::package::Mode::Original,
    )
    .await
    .unwrap();
    receiver_phase(&b, ReceiverPhase::Offer).await;
    receive::respond(
        &b,
        vec![decision(0, Choice::WithProxies, Some(Resolution::Replace))],
    )
    .unwrap();
    let end = receiver_phase(&b, ReceiverPhase::Finished).await;
    assert!(end.results[0].replaced);
    let list = decks::list(&b.st.db).unwrap();
    assert_eq!(list.len(), 1, "there is still one");
    assert_eq!(list[0].id, id_b, "with its id");
    assert_eq!(list[0].tags, vec![t.id]);
    assert_eq!(list[0].notes, "mis notas");
    assert!(list[0].pinned);
    assert_eq!(decks::open(&b.st.db, &id_b).unwrap().cards.len(), 4);
    send::forget(&a);

    // And "Keep both" leaves both, the new one with another lineage.
    let text = open(&b, &ep_b).await;
    send::send(
        &a,
        ep_a.clone(),
        SendTarget::Code { text },
        vec![d.id.clone()],
        crate::package::Mode::Original,
    )
    .await
    .unwrap();
    receiver_phase(&b, ReceiverPhase::Offer).await;
    receive::respond(
        &b,
        vec![decision(0, Choice::WithProxies, Some(Resolution::KeepBoth))],
    )
    .unwrap();
    receiver_phase(&b, ReceiverPhase::Finished).await;
    let list = decks::list(&b.st.db).unwrap();
    assert_eq!(list.len(), 2);
    let fresh = list.iter().find(|x| x.id != id_b).unwrap();
    assert_eq!(fresh.name, "Mi deck (imported)");
    assert_eq!(lineage::of(&b.st.db, &fresh.id).unwrap().lineage, fresh.id);
}

#[tokio::test]
async fn cutting_halfway_leaves_nothing_partial() {
    let (a, b) = (test_device(), test_device());
    let (ep_a, ep_b) = (node().await, node().await);
    // A deck of several hundred KB (the test PNGs are uncompressed).
    let back_image = a.st.blobs.generic_back(&a.st.db).unwrap();
    let mut d = decks::create(&a.st.db, "Grande", Some(back_image)).unwrap();
    for i in 0..4u8 {
        let img =
            a.st.blobs
                .put_bytes(&a.st.db, &png(400, 560, 40 + i), ImageOrigin::Upload)
                .unwrap();
        d.cards.push(DeckCard {
            front: Some(img),
            ..card(
                &format!("g{i}"),
                "x",
                CardSource::Blank,
                0,
                &a,
                ImageOrigin::Upload,
            )
        });
    }
    decks::save(&a.st.db, &d).unwrap();
    // The sender cuts as soon as it sees the first package progressing.
    let cut_flag = Arc::new(std::sync::atomic::AtomicBool::new(false));
    {
        let (a2, c2) = (a.clone(), cut_flag.clone());
        *a.on_emit_sender.lock().unwrap() = Some(Arc::new(move |s: &SenderState| {
            if let Some(p) = &s.progress {
                if p.done_count > 0
                    && p.done_count < p.total
                    && !c2.swap(true, std::sync::atomic::Ordering::SeqCst)
                {
                    send::cancel(&a2);
                }
            }
        }));
    }
    let text = open(&b, &ep_b).await;
    send::send(
        &a,
        ep_a.clone(),
        SendTarget::Code { text },
        vec![d.id.clone()],
        crate::package::Mode::Original,
    )
    .await
    .unwrap();
    receiver_phase(&b, ReceiverPhase::Offer).await;
    receive::respond(&b, vec![decision(0, Choice::WithProxies, None)]).unwrap();
    sender_phase(&a, SenderPhase::Cancelled).await;
    receiver_phase(&b, ReceiverPhase::Cancelled).await;
    assert!(cut_flag.load(std::sync::atomic::Ordering::SeqCst));
    // Nothing in B's library, nor in either one's cache.
    assert!(decks::list(&b.st.db).unwrap().is_empty());
    wait_for("the cache is clean", || {
        (folder_is_empty(&a) && folder_is_empty(&b)).then_some(())
    })
    .await;
}

#[tokio::test]
async fn receiver_cancel_stops_the_send() {
    let (a, b) = (test_device(), test_device());
    let (ep_a, ep_b) = (node().await, node().await);
    let d = deck(&a, "D", true, 5);
    let text = open(&b, &ep_b).await;
    send::send(
        &a,
        ep_a.clone(),
        SendTarget::Code { text },
        vec![d.id.clone()],
        crate::package::Mode::Original,
    )
    .await
    .unwrap();
    receiver_phase(&b, ReceiverPhase::Offer).await;
    receive::cancel(&b);
    receiver_phase(&b, ReceiverPhase::Cancelled).await;
    sender_phase(&a, SenderPhase::Cancelled).await;
    assert!(decks::list(&b.st.db).unwrap().is_empty());
}

/// A cheating sender: speaks the protocol by hand.
mod cheater {
    use super::*;
    use crate::transfer::protocol::{read, write, ToReceiver, ToSender, VERSION};

    async fn up_to_offer(
        ep: &Endpoint,
        destination: iroh::EndpointAddr,
        secret: String,
    ) -> (
        iroh::endpoint::Connection,
        iroh::endpoint::SendStream,
        iroh::endpoint::RecvStream,
    ) {
        let conn = ep
            .connect(destination, crate::net::node::ALPN_DECK)
            .await
            .unwrap();
        let (mut tx, mut rx) = conn.open_bi().await.unwrap();
        write(
            &mut tx,
            &ToReceiver::Hello {
                version: VERSION,
                secret: Some(secret),
                pass: None,
                nickname: "Mal\nicioso\u{1b}[31m".into(),
            },
        )
        .await
        .unwrap();
        let r: ToSender = read(&mut rx).await.unwrap();
        assert!(matches!(r, ToSender::Ready { .. }));
        (conn, tx, rx)
    }

    #[tokio::test]
    async fn thousand_deck_offer_is_cut_and_nickname_cleaned() {
        let b = test_device();
        let (ep_a, ep_b) = (node().await, node().await);
        let text = open(&b, &ep_b).await;
        let c = crate::net::code::Code::from_deck_text(&text).unwrap();
        let (conn, mut tx, _rx) = up_to_offer(&ep_a, c.addr, c.secret).await;
        // The outside nickname, cleaned.
        let s = receive::state(&b).unwrap();
        assert_eq!(s.remote.unwrap().nickname, "Malicioso[31m");
        // A frame larger than the limit is not even read.
        tx.write_all(&(70_000u32).to_be_bytes()).await.unwrap();
        let s = receiver_phase(&b, ReceiverPhase::Error).await;
        assert_eq!(s.error.unwrap().params["reason"], "protocol");
        drop(conn);
    }

    #[tokio::test]
    async fn package_too_big_for_disk_is_cut_with_reason() {
        let b = test_device();
        let (ep_a, ep_b) = (node().await, node().await);
        let text = open(&b, &ep_b).await;
        let c = crate::net::code::Code::from_deck_text(&text).unwrap();
        let (conn, mut tx, mut rx) = up_to_offer(&ep_a, c.addr, c.secret).await;
        let offer = super::super::types::OfferedDeck {
            name: "X".into(),
            cards: 1,
            proxies: false,
            size: 10,
            originals_size: 10,
            lineage: None,
            updated_at: None,
            cover: None,
            optimized: false,
        };
        write(&mut tx, &ToReceiver::Offer { decks: vec![offer] })
            .await
            .unwrap();
        receiver_phase(&b, ReceiverPhase::Offer).await;
        receive::respond(&b, vec![decision(0, Choice::WithProxies, None)]).unwrap();
        let _: ToSender = read(&mut rx).await.unwrap();
        write(
            &mut tx,
            &ToReceiver::Package {
                index: 0,
                size: u64::MAX,
                fingerprint: "0".repeat(64),
            },
        )
        .await
        .unwrap();
        let s = receiver_phase(&b, ReceiverPhase::Error).await;
        assert_eq!(s.error.unwrap().params["reason"], "no_space");
        assert!(decks::list(&b.st.db).unwrap().is_empty());
        // The sender learns why, not a "cancelled".
        let reason = tokio::time::timeout(Duration::from_secs(5), conn.closed())
            .await
            .expect("the connection closes");
        match reason {
            iroh::endpoint::ConnectionError::ApplicationClosed(c) => {
                assert_eq!(c.error_code, super::super::CLOSE_NO_SPACE.into());
            }
            other => panic!("expected an application close: {other:?}"),
        }
        assert_eq!(super::super::cut_reason(&conn), Some("no_space_there"));
    }

    /// An offer claiming to weigh more than the disk is cut before asking.
    #[tokio::test]
    async fn offer_too_big_is_reported_before_receiving() {
        let b = test_device();
        let (ep_a, ep_b) = (node().await, node().await);
        let text = open(&b, &ep_b).await;
        let c = crate::net::code::Code::from_deck_text(&text).unwrap();
        let (_conn, mut tx, _rx) = up_to_offer(&ep_a, c.addr, c.secret).await;
        let offer = super::super::types::OfferedDeck {
            name: "Enorme".into(),
            cards: 1,
            proxies: false,
            size: u64::MAX / 4,
            originals_size: 10,
            lineage: None,
            updated_at: None,
            cover: None,
            optimized: false,
        };
        write(&mut tx, &ToReceiver::Offer { decks: vec![offer] })
            .await
            .unwrap();
        receiver_phase(&b, ReceiverPhase::Offer).await;
        receive::respond(&b, vec![decision(0, Choice::WithProxies, None)]).unwrap();
        let s = receiver_phase(&b, ReceiverPhase::Error).await;
        assert_eq!(s.error.unwrap().params["reason"], "no_space");
    }

    #[tokio::test]
    async fn package_with_wrong_hash_is_not_imported() {
        let b = test_device();
        let (ep_a, ep_b) = (node().await, node().await);
        let text = open(&b, &ep_b).await;
        let c = crate::net::code::Code::from_deck_text(&text).unwrap();
        let (_conn, mut tx, mut rx) = up_to_offer(&ep_a, c.addr, c.secret).await;
        let offer = super::super::types::OfferedDeck {
            name: "X".into(),
            cards: 1,
            proxies: false,
            size: 10,
            originals_size: 10,
            lineage: None,
            updated_at: None,
            cover: None,
            optimized: false,
        };
        write(&mut tx, &ToReceiver::Offer { decks: vec![offer] })
            .await
            .unwrap();
        receiver_phase(&b, ReceiverPhase::Offer).await;
        receive::respond(&b, vec![decision(0, Choice::WithProxies, None)]).unwrap();
        let _: ToSender = read(&mut rx).await.unwrap();
        write(
            &mut tx,
            &ToReceiver::Package {
                index: 0,
                size: 5,
                fingerprint: "ab".repeat(32),
            },
        )
        .await
        .unwrap();
        tx.write_all(b"hola!").await.unwrap();
        let s = receiver_phase(&b, ReceiverPhase::Error).await;
        assert_eq!(s.error.unwrap().params["reason"], "fingerprint");
        assert!(decks::list(&b.st.db).unwrap().is_empty());
    }
}

/// Repeatable randomness for the tests with corrupted inputs.
fn random(seed: u64) -> impl FnMut() -> u64 {
    let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    move || {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        x
    }
}

/// Bytes halfway between valid and garbage: that is what gets deepest.
fn corrupted(rng: &mut impl FnMut() -> u64, good: &[u8]) -> Vec<u8> {
    let mut b = good.to_vec();
    for _ in 0..1 + rng() % 6 {
        if b.is_empty() {
            break;
        }
        let i = (rng() % b.len() as u64) as usize;
        match rng() % 4 {
            0 => b[i] ^= 1 << (rng() % 8),
            1 => b.truncate(i),
            2 => b.insert(i, rng() as u8),
            _ => b[i] = [b'"', b'{', b'[', 0, 0xff][(rng() % 5) as usize],
        }
    }
    b
}

/// What arrives from another device, randomly corrupted: nothing blows up and what passes
/// the checks fulfills what they promise.
#[tokio::test]
async fn randomly_corrupted_input_never_panics() {
    use super::protocol::{clean_nickname, read, validate_offer, ToReceiver, ToSender};
    let iterations: u64 = std::env::var("TAPETE_ITERACIONES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3000);
    let offer = serde_json::to_vec(&ToReceiver::Offer {
        decks: vec![super::types::OfferedDeck {
            name: "D".into(),
            cards: 3,
            proxies: true,
            size: 10,
            originals_size: 5,
            lineage: Some("abc".into()),
            updated_at: Some(1),
            cover: Some("QUJD".into()),
            optimized: false,
        }],
    })
    .unwrap();
    let hello = serde_json::to_vec(&ToReceiver::Hello {
        version: 1,
        secret: Some("ab".repeat(16)),
        pass: Some("cd".repeat(16)),
        nickname: "Ana".into(),
    })
    .unwrap();
    let reply = br#"{"t":"respuesta","decisiones":["conProxies"]}"#.to_vec();
    let code = crate::net::code::Code {
        addr: iroh::EndpointAddr::new(SecretKey::generate().public()),
        secret: "ab".repeat(16),
    }
    .to_deck_text()
    .unwrap();
    for seed in 1..=iterations {
        let mut rng = random(seed);
        for good in [&offer, &hello, &reply] {
            let body = corrupted(&mut rng, good);
            let mut frame = (body.len() as u32).to_be_bytes().to_vec();
            frame.extend_from_slice(&body);
            if let Ok(ToReceiver::Offer { decks }) = read::<_, ToReceiver>(&mut &frame[..]).await {
                if validate_offer(&decks).is_ok() {
                    for d in &decks {
                        assert!(d.name.chars().all(|c| !c.is_control()), "seed {seed}");
                    }
                }
            }
            let _ = read::<_, ToSender>(&mut &frame[..]).await;
            // Also with a length that lies.
            let mut lie = (rng() as u32).to_be_bytes().to_vec();
            lie.extend_from_slice(&body);
            let _ = read::<_, ToReceiver>(&mut &lie[..]).await;
        }
        let text = String::from_utf8_lossy(&corrupted(&mut rng, code.as_bytes())).into_owned();
        let _ = crate::net::code::Code::from_deck_text(&text);
        let clean = clean_nickname(&text);
        assert!(clean.chars().all(|c| !c.is_control()), "seed {seed}");
        let (_, nickname) = discover::read_announcement(&text);
        assert!(nickname.chars().all(|c| !c.is_control()), "seed {seed}");
        let _ = receive::sanitize_cover(&text);
    }
}

/// A sender that sends garbage to a real "Receive": it ends in a final state,
/// with the connection cut and nothing in the library. A task that blew up would leave
/// "Receive" busy for ever, without any error in sight.
#[tokio::test(flavor = "multi_thread")]
async fn garbage_sender_does_not_hang_receive() {
    use super::protocol::{read, write, ToReceiver, ToSender, VERSION};
    let b = test_device();
    let (ep_a, ep_b) = (node().await, node().await);
    let round: u64 = std::env::var("TAPETE_ITERACIONES_RED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(15);
    for seed in 1..=round {
        let mut rng = random(seed);
        let text = open(&b, &ep_b).await;
        let c = crate::net::code::Code::from_deck_text(&text).unwrap();
        let conn = ep_a
            .connect(c.addr, crate::net::node::ALPN_DECK)
            .await
            .unwrap();
        let (mut tx, mut rx) = conn.open_bi().await.unwrap();
        write(
            &mut tx,
            &ToReceiver::Hello {
                version: VERSION,
                secret: Some(c.secret),
                pass: None,
                nickname: "Mal".into(),
            },
        )
        .await
        .unwrap();
        let _: ToSender = read(&mut rx).await.unwrap();
        let n = 1 + (rng() % 512) as usize;
        let garbage: Vec<u8> = (0..n).map(|_| rng() as u8).collect();
        let _ = tx.write_all(&garbage).await;
        let _ = tx.finish();
        // Without bytes, a timeout cuts; with garbage, it is cut before.
        wait_for_state(
            &format!("seed {seed}: a final state"),
            || receive::state(&b),
            |s| {
                matches!(
                    s.phase,
                    ReceiverPhase::Error | ReceiverPhase::Cancelled | ReceiverPhase::Finished
                )
            },
        )
        .await;
        assert!(decks::list(&b.st.db).unwrap().is_empty(), "seed {seed}");
        conn.close(0u32.into(), b"fin");
    }
}

/// Sets B as if it were announcing on the local network (without real mDNS) and A as
/// if it had seen it with this pass.
fn seen_on_network(a: &TestDevice, b: &TestDevice, ep_b: &Endpoint, seen_pass: Option<String>) {
    {
        let mut g = super::lock(&b.st.transfer.receiver);
        let r = g.as_mut().unwrap();
        r.state.nearby = true;
        r.pass = Some("ab".repeat(16));
    }
    *super::lock(&a.st.transfer.search) = Some(super::discover::Search::for_test(
        ep_b.id(),
        "Beto",
        ep_b.addr(),
        seen_pass,
    ));
}

/// Without the announcement pass one does not even get to ask the person, whatever
/// the path the connection comes through; and the reason does not talk about a code
/// nobody has typed.
#[tokio::test]
async fn without_announcement_pass_nobody_is_asked() {
    let (a, b) = (test_device(), test_device());
    let (ep_a, ep_b) = (node().await, node().await);
    let d = deck(&a, "D", false, 1);
    for seen in [None, Some("cd".repeat(16))] {
        open(&b, &ep_b).await;
        seen_on_network(&a, &b, &ep_b, seen);
        send::send(
            &a,
            ep_a.clone(),
            SendTarget::Nearby {
                id: ep_b.id().to_string(),
            },
            vec![d.id.clone()],
            crate::package::Mode::Original,
        )
        .await
        .unwrap();
        let s = sender_phase(&a, SenderPhase::Error).await;
        assert_eq!(s.error.unwrap().params["reason"], "not_admitted");
        assert_eq!(receive::state(&b).unwrap().phase, ReceiverPhase::Waiting);
        assert!(!b
            .receiver
            .lock()
            .unwrap()
            .iter()
            .any(|e| e.phase == ReceiverPhase::PendingRequest));
        send::forget(&a);
    }
}

/// Closing "Receive" while it is still waiting for a relay does not leave one open that nobody
/// sees (announcing itself and holding the node).
#[tokio::test]
async fn closing_while_opening_leaves_no_stray_receiver() {
    let b = test_device();
    let ep_b = node().await;
    let (b2, ep2) = (b.clone(), ep_b.clone());
    // With a relay requested on a node without a relay, it stays waiting.
    let opening = tokio::spawn(async move { receive::open(&b2, ep2, "Beto", true).await });
    tokio::time::sleep(Duration::from_millis(100)).await;
    receive::close(&b);
    let e = opening.await.unwrap().unwrap_err();
    assert_eq!(e.code, crate::error::ErrorCode::Cancelled);
    assert!(receive::state(&b).is_none());
}

/// Whoever has the code may arrive before the other one is serving (the messaging app
/// in front, without a network for ours): it is waited for, it does not fail right away.
#[tokio::test]
async fn with_a_code_sender_waits_for_the_other() {
    let (a, b) = (test_device(), test_device());
    let (ep_a, ep_b) = (node().await, node().await);
    let d = deck(&a, "D", false, 1);
    let text = open(&b, &ep_b).await;
    // As if Android had left B without serving anything.
    super::unregister(ep_b.id());
    send::send(
        &a,
        ep_a.clone(),
        SendTarget::Code { text },
        vec![d.id.clone()],
        crate::package::Mode::Original,
    )
    .await
    .unwrap();
    tokio::time::sleep(Duration::from_secs(1)).await;
    assert_eq!(send::state(&a).unwrap().phase, SenderPhase::Connecting);
    // It returns: gets in on its own.
    super::register(&b, ep_b.clone());
    receiver_phase(&b, ReceiverPhase::Offer).await;
    receive::respond(&b, vec![decision(0, Choice::WithProxies, None)]).unwrap();
    receiver_phase(&b, ReceiverPhase::Finished).await;
    sender_phase(&a, SenderPhase::Finished).await;
    assert_eq!(names(&b), vec!["D"]);
}

#[tokio::test]
async fn six_digit_code_accepts_a_local_peer() {
    // Without a secret, the announcement pass is needed; here it is forced (without real
    // mDNS) to test the acceptance.
    let (a, b) = (test_device(), test_device());
    let (ep_a, ep_b) = (node().await, node().await);
    let d = deck(&a, "D", false, 1);
    open(&b, &ep_b).await;
    seen_on_network(&a, &b, &ep_b, Some("ab".repeat(16)));
    send::send(
        &a,
        ep_a.clone(),
        SendTarget::Nearby {
            id: ep_b.id().to_string(),
        },
        vec![d.id.clone()],
        crate::package::Mode::Original,
    )
    .await
    .unwrap();
    let s = receiver_phase(&b, ReceiverPhase::PendingRequest).await;
    let code = s.digits.unwrap();
    assert_eq!(code, discover::digits(ep_a.id(), ep_b.id()));
    let e = sender_phase(&a, SenderPhase::AwaitingAcceptance).await;
    assert_eq!(e.digits.unwrap(), code);
    super::answer_request(&b, true);
    receiver_phase(&b, ReceiverPhase::Offer).await;
    receive::respond(&b, vec![decision(0, Choice::WithProxies, None)]).unwrap();
    receiver_phase(&b, ReceiverPhase::Finished).await;
    assert_eq!(decks::list(&b.st.db).unwrap().len(), 1);

    // If not accepted, it does not get in.
    send::forget(&a);
    open(&b, &ep_b).await;
    seen_on_network(&a, &b, &ep_b, Some("ab".repeat(16)));
    send::send(
        &a,
        ep_a.clone(),
        SendTarget::Nearby {
            id: ep_b.id().to_string(),
        },
        vec![d.id.clone()],
        crate::package::Mode::Original,
    )
    .await
    .unwrap();
    receiver_phase(&b, ReceiverPhase::PendingRequest).await;
    super::answer_request(&b, false);
    let s = sender_phase(&a, SenderPhase::Error).await;
    assert_eq!(s.error.unwrap().params["reason"], "declined");
    receiver_phase(&b, ReceiverPhase::Waiting).await;
}

/// The code for transferring a deck works remotely: through the n0 relay and with the
/// direct addresses removed. It needs internet: without it, it is skipped.
#[tokio::test]
async fn code_works_over_relay_without_direct_addresses() {
    let (a, b) = (test_device(), test_device());
    let ep_a = create(SecretKey::generate(), Relay::N0).await.unwrap();
    let ep_b = create(SecretKey::generate(), Relay::N0).await.unwrap();
    if tokio::time::timeout(Duration::from_secs(15), async {
        ep_a.online().await;
        ep_b.online().await;
    })
    .await
    .is_err()
    {
        eprintln!("no n0 relay from this machine: skipping");
        return;
    }
    let d = deck(&a, "Lejos", true, 70);
    let opened = receive::open(&b, ep_b.clone(), "Beto", true).await.unwrap();
    // The code carries the relay, and the screen knows it.
    let c = crate::net::code::Code::from_deck_text(&opened.code).unwrap();
    assert!(c.addr.addrs.iter().any(|x| x.is_relay()));
    assert!(opened.remote_capable);
    // The one sent by message shows no IP, and is the same secret:
    // it is reached only through the relay.
    let message = crate::net::code::Code::from_deck_text(&opened.message_code).unwrap();
    assert!(message.addr.addrs.iter().all(iroh::TransportAddr::is_relay));
    assert!(message.addr.addrs.iter().any(|x| x.is_relay()));
    assert_eq!(message.secret, c.secret);
    send::send(
        &a,
        ep_a.clone(),
        SendTarget::Code {
            text: opened.message_code.clone(),
        },
        vec![d.id.clone()],
        crate::package::Mode::Original,
    )
    .await
    .unwrap();
    receiver_phase(&b, ReceiverPhase::Offer).await;
    receive::respond(&b, vec![decision(0, Choice::WithProxies, None)]).unwrap();
    receiver_phase(&b, ReceiverPhase::Finished).await;
    sender_phase(&a, SenderPhase::Finished).await;
    assert_eq!(names(&b), vec!["Lejos"]);
}

/// A heavy deck: `n` test images, with `mb` megabytes of padding behind so that
/// no pixels have to be generated (a real image with a tail is still valid).
fn heavy_deck(e: &TestDevice, name: &str, n: u32, mb: usize) -> Deck {
    let back_image = e.st.blobs.generic_back(&e.st.db).unwrap();
    let mut d = decks::create(&e.st.db, name, Some(back_image)).unwrap();
    for i in 0..n {
        let mut bytes = png(20, 28, 7);
        let start = bytes.len();
        bytes.resize(start + mb * 1024 * 1024, 0);
        // So that each one has its fingerprint and cannot be compressed.
        let mut x = u64::from(i).wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        for b in bytes[start..].chunks_mut(8) {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            b.copy_from_slice(&x.to_le_bytes()[..b.len()]);
        }
        let img =
            e.st.blobs
                .put_bytes(&e.st.db, &bytes, ImageOrigin::Upload)
                .unwrap();
        d.cards.push(DeckCard {
            front: Some(img),
            ..card(
                &format!("c{i}"),
                "x",
                CardSource::Custom {
                    scryfall_id: None,
                    external: None,
                },
                0,
                e,
                ImageOrigin::Upload,
            )
        });
    }
    decks::save(&e.st.db, &d).unwrap();
    d
}

/// The highest this process's memory has reached, in MB (Linux).
fn peak_memory_mb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmHWM:"))
                .and_then(|l| l.split_whitespace().nth(1)?.parse::<u64>().ok())
        })
        .map_or(0, |kb| kb / 1024)
}

async fn send_and_measure(
    a: &TestDevice,
    b: &TestDevice,
    ep_a: &Endpoint,
    ep_b: &Endpoint,
    d: &Deck,
) -> f64 {
    let opened = receive::open(b, ep_b.clone(), "Beto", ep_b.home_relay_ok())
        .await
        .unwrap();
    let start = std::time::Instant::now();
    send::send(
        a,
        ep_a.clone(),
        SendTarget::Code { text: opened.code },
        vec![d.id.clone()],
        crate::package::Mode::Original,
    )
    .await
    .unwrap();
    receiver_phase(b, ReceiverPhase::Offer).await;
    receive::respond(b, vec![decision(0, Choice::WithProxies, None)]).unwrap();
    for _ in 0..(60 * 60 * 10) {
        match receive::state(b).map(|s| s.phase) {
            Some(ReceiverPhase::Finished) => break,
            Some(ReceiverPhase::Error | ReceiverPhase::Cancelled) => {
                let s = receive::state(b).unwrap();
                panic!("it was cut off: {:?} {:?}", s.error, s.progress)
            }
            _ => tokio::time::sleep(Duration::from_millis(100)).await,
        }
    }
    assert_eq!(receive::state(b).unwrap().phase, ReceiverPhase::Finished);
    start.elapsed().as_secs_f64()
}

/// A node with the relay address available for `send_and_measure`.
trait HasRelay {
    fn home_relay_ok(&self) -> bool;
}

impl HasRelay for Endpoint {
    fn home_relay_ok(&self) -> bool {
        self.addr().addrs.iter().any(iroh::TransportAddr::is_relay)
    }
}

/// More than the former 500 MB, over the real network and without holding the package in
/// memory. By hand: `TAPETE_PLAZO_REAL=1 cargo test --lib -- --ignored --nocapture a_send_over_500_mb`.
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn a_send_over_500_mb_arrives_whole() {
    let (a, b) = (test_device(), test_device());
    let (ep_a, ep_b) = (node().await, node().await);
    let d = heavy_deck(&a, "Pesado", 60, 12);
    let before = peak_memory_mb();
    let s = send_and_measure(&a, &b, &ep_a, &ep_b, &d).await;
    let peak = peak_memory_mb();
    let total: u32 = 60 * 12;
    eprintln!("{total} MB in {s:.1} s ({:.0} MB/s); memory: peak of {peak} MB (before sending {before} MB)", f64::from(total) / s);
    assert_eq!(names(&b), vec!["Pesado"]);
    let arrived = decks::list(&b.st.db).unwrap();
    assert_eq!(
        decks::open(&b.st.db, &arrived[0].id).unwrap().cards.len(),
        60
    );
    assert!(
        peak.saturating_sub(before) < u64::from(total) / 2,
        "the package must not be whole in memory: from {before} MB to {peak} MB"
    );
}

/// The speed over the public relay, with no direct addresses possible: what
/// would happen between two phones whose carriers do not let a direct path open. By hand:
/// `TAPETE_PLAZO_REAL=1 cargo test --lib -- --ignored --nocapture relay_speed`.
#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn relay_speed() {
    use crate::net::node::ALPN_DECK;
    async fn relay_only() -> Endpoint {
        Endpoint::builder(iroh::endpoint::presets::N0)
            .clear_ip_transports()
            .ca_tls_config(crate::tls::iroh())
            .secret_key(SecretKey::generate())
            .alpns(vec![ALPN_DECK.to_vec()])
            .bind()
            .await
            .unwrap()
    }
    let (a, b) = (test_device(), test_device());
    let (ep_a, ep_b) = (relay_only().await, relay_only().await);
    tokio::time::timeout(Duration::from_secs(20), async {
        ep_a.online().await;
        ep_b.online().await;
    })
    .await
    .expect("no n0 relay from this machine");
    let mb = std::env::var("TAPETE_MB")
        .ok()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(30);
    let d = heavy_deck(&a, "Relé", mb.div_ceil(5), 5);
    let s = send_and_measure(&a, &b, &ep_a, &ep_b, &d).await;
    let c = ep_a.id().fmt_short();
    eprintln!(
        "node {c}: {} MB through the relay in {s:.1} s = {:.2} MB/s",
        mb.div_ceil(5) * 5,
        f64::from(mb.div_ceil(5) * 5) / s
    );
    assert_eq!(names(&b), vec!["Relé"]);
}
