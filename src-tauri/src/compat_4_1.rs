//! **An installation of Tapete 4.1.1 keeps everything, and what it sends is still read.**
//!
//! `tests/compat-4.1/` was written by code that still used the 4.1.1 names: a whole data directory
//! (database with every table filled, saved game, identity, themes, fonts, frame packs, friend
//! files…), the identity sealed as on Android, and what travels between devices (`.pbdeck`,
//! identity export, friend messages, deck transfer and game frames, codes).
//! `tests/compat-4.1/expected/` holds what each thing was read into. Rust identifiers do not change
//! when stored names do, so anything that stops being read shows up as a difference.
//!
//! 🛑 These files are never regenerated: a newer version writes other names, and rewriting them
//! would throw the proof away.
//!
//! Frame packs of versions 1 to 3 are renamed as they are loaded; that they still paint the same
//! is checked in `tapete-core/tests/frame_packs.rs`.

#![allow(clippy::unwrap_used)]

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{Debug, Write as _};
use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;

use crate::state::{AppState, Paths};
use crate::store::{
    collections, decks, friends, game_lists, games, lineage, presets, settings, tags,
};

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/compat-4.1")
}

fn read<T: DeserializeOwned>(name: &str) -> T {
    let text =
        std::fs::read_to_string(folder().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Members renamed after the expected files were written: shown under the recorded name.
const RECORDED: [(&str, &str); 4] = [
    ("player_deck: ", "library_zone: "),
    ("coin_flips: ", "cast_count: "),
    ("non_targeting: ", "not_logged: "),
    ("being_viewed: ", "gaze: "),
];

/// Members added after 4.1.1 (catalogue 10; changing deck between games, protocol 12; catalogue 11;
/// the playmat radii; the printing of a custom image), with
/// the value they have in anything 4.1.1 wrote: those lines did not exist then, so they are
/// left out of what is compared. A different value would show as a difference.
const ADDED: [&str; 49] = [
    "step: None,",
    // Catalogue 20: a pause stops the clock of the turn.
    "clock: false,",
    "paused_at: None,",
    "paused_ms: 0,",
    // The ids of Gatherer, for the sharp images.
    "multiverse_ids: None,",
    "steps: false,",
    "reminder: None,",
    "deck_change: false,",
    // Catalogue 11: lands piled by colour, controlling another player's turn.
    "mana: [],",
    "controller: None,",
    "next_controllers: [],",
    // The radius of the playmat's veil and blur: a 4.1.1 playmat covers it all.
    "veil_radius: 100,",
    "blur_radius: 100,",
    // Catalogue 12: the combat assistance.
    "combat: false,",
    "combat_traits: [],",
    "grants: [],",
    "combat_effect: None,",
    "combat_effects: {},",
    "combat_effects: [],",
    "combat_deaths: [],",
    "combat: None,",
    // The shared commander tax (protocol 15).
    "shared_tax: false,",
    "shares_tax: false,",
    // Unidentified cards.
    "unidentified: false,",
    // Experimental cards, written by hand.
    "experimental: false,",
    "own_data: None,",
    // Catalogue 13: the linked effects.
    "linked: [],",
    "holds: [],",
    "offers: [],",
    "table_rules: [],",
    // Catalogue 16: who has dealt its combat damage.
    "dealt_damage: [],",
    // Catalogue 17: the paired creatures.
    "pairs: [],",
    "pair_text: None,",
    // Catalogue 18: the ghosts that fight.
    "ghosts: None,",
    "board: None,",
    // The printing a linked custom image shows (read in its footer), kept apart from the linked one.
    "image_printing: None,",
    // What tells a collector printing, read from Scryfall's cached cards.
    "promo: false,",
    "promo_types: [],",
    "set_type: None,",
    // The ghosts that attack: what has been faced, its summary and who pays for a reaction.
    "faced: [],",
    "pressure: None,",
    "seat: None,",
    "paid: 0,",
    // Catalogue 19: loyalty abilities, what the assistance counts by itself and groups by toughness.
    "loyalty_text: None,",
    "loyalty_used: false,",
    "given: [],",
    "min_toughness: None,",
    "max_toughness: None,",
    "power_or_toughness: false,",
];

/// Members of several lines added after 4.1.1, as they read with their factory value (the look of
/// the Tapete seal in the print settings): left out like `ADDED`.
const ADDED_BLOCKS: [&str; 1] =
    ["seal: SealStyle {\nsize: 100,\nweight: Normal,\nposition: Auto,\npill: false,\n},\n"];

/// One member per line, without the indentation (it would be most of the file).
fn flat(value: &impl Debug) -> String {
    let text: String = format!("{value:#?}")
        .lines()
        .map(str::trim_start)
        .filter(|l| !ADDED.contains(l))
        .map(|l| format!("{l}\n"))
        .collect();
    let text = ADDED_BLOCKS
        .iter()
        .fold(text, |text, block| text.replace(block, ""));
    RECORDED
        .iter()
        .fold(text, |text, (now, then)| text.replace(now, then))
}

fn check(name: &str, got: &str) {
    let path = folder().join("expected").join(format!("{name}.txt"));
    let want = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
    if got != want {
        let line = got
            .lines()
            .zip(want.lines())
            .position(|(a, b)| a != b)
            .unwrap_or_else(|| got.lines().count().min(want.lines().count()));
        let from = line.saturating_sub(8);
        let around = |s: &str| s.lines().skip(from).take(16).collect::<Vec<_>>().join("\n");
        panic!(
            "{name} reads differently from line {line}\n--- now\n{}\n--- 4.1.1\n{}",
            around(got),
            around(&want)
        );
    }
}

fn copy_tree(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let t = to.join(e.file_name());
        if e.path().is_dir() {
            copy_tree(&e.path(), &t);
        } else {
            std::fs::copy(e.path(), t).unwrap();
        }
    }
}

/// A 4.1.1 data directory, copied to a temporary folder.
fn old_installation() -> (tempfile::TempDir, Paths) {
    let tmp = tempfile::tempdir().unwrap();
    let paths = Paths {
        data: tmp.path().join("data"),
        cache: tmp.path().join("cache"),
    };
    copy_tree(&folder().join("data"), &paths.data);
    (tmp, paths)
}

/// Friend message kinds and states as 4.1.1 stored them, and what they are called now.
fn message_value(v: &str) -> &str {
    match v {
        "texto" => "text",
        "invitacion" => "invitation",
        "pendiente" => "pending",
        "enviado" => "sent",
        "entregado" => "delivered",
        "fallido" => "failed",
        "recibido" => "received",
        other => other,
    }
}

/// Everything the app can read from its data, as text.
fn snapshot(st: &AppState) -> String {
    let mut out = String::new();
    let mut put = |title: &str, v: String| writeln!(out, "== {title}\n{v}").unwrap();

    let mut summaries = decks::list(&st.db).unwrap();
    summaries.sort_by(|a, b| a.id.cmp(&b.id));
    for s in &mut summaries {
        s.tags.sort();
    }
    put("decks", flat(&summaries));
    for s in &summaries {
        let id = &s.id;
        put("deck", flat(&decks::open(&st.db, id).unwrap()));
        put("lineage", flat(&lineage::of(&st.db, id).unwrap()));
        put(
            "game lists",
            flat(&game_lists::of_deck(&st.db, id).unwrap()),
        );
        put("deck tags", flat(&tags::of_deck(&st.db, id).unwrap()));
        put(
            "notes, language, format, cover",
            flat(&(
                decks::notes_of(&st.db, id).unwrap(),
                decks::language_of(&st.db, id).unwrap(),
                decks::kind_of(&st.db, id).unwrap(),
                decks::cover_of(&st.db, id).unwrap(),
            )),
        );
        put(
            "games of the deck",
            flat(&games::of_deck(&st.db, id).unwrap()),
        );
        put(
            "playmat",
            flat(&crate::table::playmat::own(st, Some(id)).unwrap()),
        );
    }
    put("tags", flat(&tags::list(&st.db).unwrap()));
    put("collections", flat(&collections::list(&st.db).unwrap()));

    for kind in [
        presets::PresetKind::Print,
        presets::PresetKind::FrontOffsets,
        presets::PresetKind::BackOffsets,
    ] {
        for p in presets::list(&st.db, kind).unwrap() {
            let content = match kind {
                presets::PresetKind::Print => flat(
                    &serde_json::from_str::<tapete_core::model::PrintSettings>(&p.json).unwrap(),
                ),
                _ => {
                    flat(&serde_json::from_str::<Vec<tapete_core::model::Offset>>(&p.json).unwrap())
                }
            };
            put(
                "preset",
                format!("{:?} {} {}\n{content}", p.kind, p.id.len(), p.name),
            );
        }
    }

    let history = games::all(&st.db, 500, 0).unwrap();
    put("history", flat(&history));
    for row in &history.rows {
        if let Some(log) = games::log(&st.db, &row.id).unwrap() {
            put(
                "history log",
                flat(&crate::table::saved_game::decode(&log).unwrap()),
            );
        }
    }
    let sha = std::fs::read_to_string(folder().join("history-image.txt")).unwrap();
    // The cache is empty: it can only come from the copy kept with the history.
    put(
        "history image",
        flat(&(
            crate::table::images::available(st, &sha),
            crate::table::images::serve(
                st,
                &crate::table::images::TableImage::Custom(sha.clone()),
                1_000,
            )
            .unwrap()
            .len(),
        )),
    );
    let saved = crate::table::saved_game::read(&st.paths.data)
        .unwrap()
        .expect("the game in progress");
    put(
        "game in progress",
        flat(&crate::table::saved_game::summary(&saved).unwrap()),
    );
    put("game in progress, whole", flat(&saved));
    put(
        "game in progress, resumed",
        flat(&crate::table::saved_game::session(saved).unwrap().game()),
    );

    for friend in ["ana", "bea"] {
        let messages: Vec<_> = friends::conversation(&st.db, friend, None, 100)
            .unwrap()
            .into_iter()
            .map(|m| {
                (
                    m.id,
                    m.friend.clone(),
                    m.mine,
                    message_value(&m.kind).to_string(),
                    m.text.clone(),
                    m.sent,
                    m.order,
                    message_value(&m.status).to_string(),
                )
            })
            .collect();
        put("conversation", flat(&messages));
    }
    put("unread", flat(&friends::unread(&st.db).unwrap()));
    put("personal", flat(&friends::personal(&st.db).unwrap()));
    // The same key as before: it only says what is known.
    put(
        "trust",
        flat(&(
            friends::record_key(&st.db, "ana", "bb22").unwrap(),
            friends::record_key(&st.db, "bea", "cc33").unwrap(),
        )),
    );
    let pending: Vec<_> = friends::pending(&st.db)
        .unwrap()
        .into_iter()
        .map(|(m, client)| (m.id, m.text, client))
        .collect();
    put("to send", flat(&pending));

    let setting = |key: &str| settings::get(&st.db, key).unwrap();
    put(
        "app icon",
        flat(
            &setting(crate::app_icon::KEY)
                .map(|j| serde_json::from_str::<crate::app_icon::IconColorsHex>(&j).unwrap()),
        ),
    );
    put("rejoin", flat(&crate::net::rejoin::read(&st.db).unwrap()));
    put(
        "rejoin code",
        flat(
            &crate::net::rejoin::to_rejoin(&st.db)
                .unwrap()
                .map(|(c, n)| (c.addr, c.secret, n)),
        ),
    );
    let key = st.net.key();
    put(
        "identity",
        flat(&crate::net::identity::read(&st.db, &key).unwrap()),
    );
    put("dice", flat(&crate::table::dice::read(st).unwrap()));
    put(
        "general playmat",
        flat(&crate::table::playmat::own(st, None).unwrap()),
    );
    use crate::commands::folders::{settings_key, FolderKind};
    put(
        "folders",
        flat(&(
            setting(settings_key(FolderKind::Import)),
            setting(settings_key(FolderKind::Export)),
        )),
    );
    put(
        "images not to optimize",
        flat(
            &setting(crate::optimize::DISCARDED)
                .map(|j| serde_json::from_str::<BTreeSet<String>>(&j).unwrap()),
        ),
    );
    put(
        "friends settings",
        flat(&[
            setting(crate::friends::ACTIVE),
            setting(crate::friends::CURSOR),
            setting(crate::friends::HELLO),
            setting(crate::friends::CODE),
        ]),
    );
    put("last deck", flat(&setting("last_deck_id")));
    put(
        "sparring card",
        flat(&setting(&crate::commands::table::sparring_card_key(
            "Swords to Plowshares",
        ))),
    );
    put(
        "generic back",
        flat(&setting(crate::store::blobs::BACK_KEY)),
    );
    let cached: serde_json::Value =
        serde_json::from_str(include_str!("scryfall/fixtures/dusk-dawn-es.json")).unwrap();
    let cached = cached["id"].as_str().unwrap();
    put(
        "scryfall cache",
        flat(
            &crate::scryfall::cache::read(&st.db, cached)
                .unwrap()
                .map(|(c, _)| c),
        ),
    );

    let data = &st.paths.data;
    put("themes", flat(&crate::themes::installed(data)));
    put(
        "theme font",
        flat(
            &crate::themes::font(data, &format!("{}.woff2", "ab".repeat(32)))
                .unwrap()
                .len(),
        ),
    );
    put("chosen icons", flat(&crate::icons::read_chosen(data)));
    put("fonts", flat(&st.design.fonts().unwrap()));
    put("packs", flat(&st.design.packs().unwrap()));
    put("symbols", flat(&st.design.symbols_info().unwrap()));
    let resources = st.design.snapshot("mi-pack").unwrap();
    // As its file says it (the engine's copy has the version 4 identifiers).
    let user_pack: tapete_core::design::pack::PackDef =
        serde_json::from_str(&resources.pack.files["pack.json"]).unwrap();
    put(
        "user pack and cjk fonts",
        format!(
            "{}\n{}",
            flat(&user_pack),
            flat(&resources.cjk_fingerprints)
        ),
    );
    put("ocr models", flat(&crate::ocr::models_ready(data)));
    out
}

/// The friend files read by the app and by the background check (their folder moves).
fn friend_files(data: &Path) -> String {
    use crate::friends::background;
    use crate::friends::notifications::NoticeTexts;
    let folder = background::folder(data);
    flat(&(
        background::read::<NoticeTexts>(&folder.join(background::TEXTS)),
        background::read::<BTreeMap<String, String>>(&folder.join(background::ALIAS)),
        background::read::<background::Notified>(&folder.join(background::NOTIFIED)).map(|n| n.ids),
    ))
}

#[test]
fn an_old_installation_keeps_everything() {
    let (_tmp, paths) = old_installation();
    let st = AppState::open(paths.clone()).unwrap();
    let first = snapshot(&st);
    let friends_first = friend_files(&paths.data);
    drop(st);
    // Opening again changes nothing.
    let st = AppState::open(paths.clone()).unwrap();
    assert_eq!(snapshot(&st), first, "the second start changed something");
    assert_eq!(friend_files(&paths.data), friends_first);
    check("installation", &first);
    check("friend-files", &friends_first);

    // The cleanup still knows what is in use: only the orphan image goes.
    let removed = st.blobs.gc(&st.db, false).unwrap().removed;
    check("cleanup", &flat(&removed));
    assert_eq!(snapshot(&st), first, "the cleanup removed something in use");
}

#[test]
fn the_identity_of_an_old_installation_is_the_same() {
    let (_tmp, paths) = old_installation();
    let st = AppState::open(paths.clone()).unwrap();
    let public = st.net.key().public();
    assert_eq!(public, iroh::SecretKey::from_bytes(&[7u8; 32]).public());
    drop(st);
    let again = AppState::open(paths.clone()).unwrap();
    assert_eq!(again.net.key().public(), public);
    // The one from before importing another is kept.
    assert_eq!(previous_key(&paths.data, false), [3u8; 32]);
}

/// The Android vault as the generator faked it.
struct XorVault;
impl crate::net::identity::Vault for XorVault {
    fn seal(&self, plain: &[u8]) -> crate::error::AppResult<Vec<u8>> {
        Ok(std::iter::once(1)
            .chain(plain.iter().map(|b| b ^ 0x5a))
            .collect())
    }
    fn open(&self, sealed: &[u8]) -> crate::error::AppResult<Vec<u8>> {
        Ok(sealed.iter().skip(1).map(|b| b ^ 0x5a).collect())
    }
}

/// The key saved before importing the current one, wherever the identity folder is now.
fn previous_key(data: &Path, sealed: bool) -> [u8; 32] {
    let bytes = crate::net::identity::previous_key_file(data, sealed);
    let bytes = std::fs::read(bytes).unwrap();
    let bytes = if sealed {
        crate::net::identity::Vault::open(&XorVault, &bytes).unwrap()
    } else {
        bytes
    };
    bytes.try_into().unwrap()
}

#[test]
fn a_sealed_android_identity_is_the_same() {
    let tmp = tempfile::tempdir().unwrap();
    copy_tree(&folder().join("sealed"), tmp.path());
    for _ in 0..2 {
        let key = crate::net::identity::load_or_create(tmp.path(), Some(&XorVault)).unwrap();
        assert_eq!(key.to_bytes(), [13u8; 32]);
    }
    assert_eq!(previous_key(tmp.path(), true), [11u8; 32]);
}

#[test]
fn an_exported_identity_is_imported() {
    let key =
        crate::net::identity::read_identity_file(&folder().join("exchange/identity.json")).unwrap();
    assert_eq!(key.to_bytes(), [21u8; 32]);
}

#[test]
fn friend_messages_are_read() {
    use crate::friends::encryption::{self, Letter};
    let me = iroh::SecretKey::from_bytes(&[32u8; 32]);
    let sender = iroh::SecretKey::from_bytes(&[31u8; 32]);
    let from = crypto_box::PublicKey::from(encryption::public_key(&sender));
    let closed: Vec<String> = read("exchange/letters-encrypted.json");
    let opened: Vec<Letter> = closed
        .iter()
        .map(|h| {
            let bytes: Vec<u8> = (0..h.len() / 2)
                .map(|i| u8::from_str_radix(&h[2 * i..2 * i + 2], 16).unwrap())
                .collect();
            encryption::open(&me, &from, &bytes).expect("a letter from 4.1.1")
        })
        .collect();
    check("letters", &flat(&opened));
    let plain: Vec<Letter> = read("exchange/letters.json");
    assert_eq!(plain, opened);
}

#[test]
fn transfer_and_game_frames_are_read() {
    use crate::net::protocol::{Datagram, FromHost, ToHost};
    use crate::transfer::protocol::{ToReceiver, ToSender};
    use crate::transfer::types::Decision;
    check(
        "to-receiver",
        &flat(&read::<Vec<ToReceiver>>("exchange/to-receiver.json")),
    );
    check(
        "to-sender",
        &flat(&read::<Vec<ToSender>>("exchange/to-sender.json")),
    );
    check(
        "decisions",
        &flat(&read::<Vec<Decision>>("exchange/decisions.json")),
    );
    check(
        "to-host",
        &flat(&read::<Vec<ToHost>>("exchange/to-host.json")),
    );
    check(
        "from-host",
        &flat(&read::<Vec<FromHost>>("exchange/from-host.json")),
    );
    check(
        "datagrams",
        &flat(&read::<Vec<Datagram>>("exchange/datagrams.json")),
    );
    // The first frames, which were already in the source tree.
    check(
        "to-host-first",
        &flat(
            &serde_json::from_str::<Vec<ToHost>>(include_str!(
                "../tests/compat-4.1/exchange/protocol-to-host.json"
            ))
            .unwrap(),
        ),
    );
    check(
        "from-host-first",
        &flat(
            &serde_json::from_str::<Vec<FromHost>>(include_str!(
                "../tests/compat-4.1/exchange/protocol-from-host.json"
            ))
            .unwrap(),
        ),
    );
    check(
        "datagrams-first",
        &flat(
            &serde_json::from_str::<Vec<Datagram>>(include_str!(
                "../tests/compat-4.1/exchange/protocol-datagrams.json"
            ))
            .unwrap(),
        ),
    );
}

#[test]
fn game_and_deck_codes_are_read() {
    use crate::net::code::Code;
    let codes: Vec<String> = read("exchange/codes.json");
    let game = Code::from_text(&codes[0]).unwrap();
    let deck = Code::from_deck_text(&codes[1]).unwrap();
    check("codes", &flat(&(game, deck)));
}

/// An imported deck with its ids (new on every import) replaced by their position.
fn imported(path: &Path) -> String {
    let tmp = tempfile::tempdir().unwrap();
    let st = AppState::open(Paths {
        data: tmp.path().join("data"),
        cache: tmp.path().join("cache"),
    })
    .unwrap();
    let file = std::fs::File::open(path).unwrap();
    let mut deck = crate::package::import(file, &st.blobs, &st.db).unwrap();
    let ids: Vec<String> = deck.cards.iter().map(|c| c.id.clone()).collect();
    let position = |id: &str| {
        ids.iter()
            .position(|x| x == id)
            .map_or_else(|| id.to_string(), |i| format!("card-{i}"))
    };
    let lists: Vec<_> = game_lists::of_deck(&st.db, &deck.id)
        .unwrap()
        .into_iter()
        .map(|l| {
            (
                l.name,
                l.commanders.iter().map(|i| position(i)).collect::<Vec<_>>(),
                l.cards.iter().map(|i| position(i)).collect::<Vec<_>>(),
            )
        })
        .collect();
    let mut deck_tags: Vec<_> = tags::of_deck(&st.db, &deck.id)
        .unwrap()
        .into_iter()
        .map(|t| (t.name, t.color, t.icon))
        .collect();
    deck_tags.sort();
    let details = (
        decks::notes_of(&st.db, &deck.id).unwrap(),
        decks::language_of(&st.db, &deck.id).unwrap(),
        decks::kind_of(&st.db, &deck.id).unwrap(),
        decks::cover_of(&st.db, &deck.id)
            .unwrap()
            .map(|c| position(&c)),
        lineage::of(&st.db, &deck.id).unwrap(),
    );
    let mut cols = collections::list(&st.db).unwrap();
    cols.sort_by(|a, b| a.id.cmp(&b.id));
    deck.id = "imported".into();
    for (i, c) in deck.cards.iter_mut().enumerate() {
        c.id = format!("card-{i}");
    }
    flat(&(deck, lists, deck_tags, details, cols))
}

#[test]
fn old_packages_are_imported() {
    for name in ["deck", "deck-optimized", "deck-without-proxies"] {
        let path = folder().join(format!("exchange/{name}.pbdeck"));
        check(name, &imported(&path));
        let summary = crate::package::read_summary(std::fs::File::open(&path).unwrap()).unwrap();
        check(&format!("{name}-summary"), &flat(&summary));
    }
}

#[test]
fn the_embedded_catalogues_say_the_same() {
    // The manifest of 4.1 (the embedded one now pins another commit).
    let manifest: crate::design::downloadable_packs::Manifest =
        read("exchange/packs-descargables.json");
    check("downloadable-packs", &flat(&manifest));
    check(
        "cjk-fonts",
        &flat(&crate::design::cjk_fonts::catalog().unwrap()),
    );
    check(
        "free-fonts",
        &flat(&crate::design::free_fonts::catalog().unwrap()),
    );
    check(
        "original-images",
        &flat(&crate::design::original::list().unwrap()),
    );
}
