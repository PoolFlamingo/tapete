//! **Where each image goes inside a `.tapdeck`**, so that whoever opens the package as a ZIP finds
//! it in order: a folder per kind and, in it, the number of the card in the deck and its name.
//!
//! - `cards/001 Sol Ring.jpg`: the finished cards; the other face of a double-faced one goes next to
//!   it (`… (back)`).
//! - `tokens/`: the same for tokens and emblems.
//! - `backs/`: the deck's back (`Deck back`) and those chosen for a single card.
//! - `art/`: the illustrations of the designs. `before/`: what each card was before being designed.
//! - `emblems/`: the custom set symbols.
//!
//! The number is the same in every folder: `art/001 …` is the illustration of `cards/001 …`. An
//! image used in several places goes once, in the first of these folders that claims it. The
//! names are only for people: what is read is the manifest's `images` (hash → path).

use std::collections::{BTreeSet, HashSet};

use tapete_core::design::model::{ArtSource, CardDesign, Collection, EmblemChoice};
use tapete_core::model::{BackSpec, Deck, DeckCard};

/// The longest a card name can be in a file name.
const MAX_NAME: usize = 80;

/// Collects each image once, with a path (without extension) nobody else has.
#[derive(Default)]
struct Paths {
    placed: BTreeSet<String>,
    taken: HashSet<String>,
    out: Vec<(String, String)>,
}

impl Paths {
    fn add(&mut self, hash: &str, folder: &str, name: &str) {
        if !self.placed.insert(hash.to_string()) {
            return;
        }
        let mut path = format!("{folder}/{name}");
        let mut n = 2;
        // Windows and macOS do not tell upper and lower case apart.
        while !self.taken.insert(path.to_lowercase()) {
            path = format!("{folder}/{name} ({n})");
            n += 1;
        }
        self.out.push((hash.to_string(), path));
    }
}

/// A card name as part of a file name.
fn clean(name: &str) -> String {
    let name: String = name.replace(" // ", " - ").chars().take(MAX_NAME).collect();
    if name.trim().is_empty() {
        return String::new();
    }
    crate::file_access::safe_name(&name)
}

fn numbered(i: usize, digits: usize, name: &str) -> String {
    let name = clean(name);
    let number = format!("{:0digits$}", i + 1);
    if name.is_empty() {
        number
    } else {
        format!("{number} {name}")
    }
}

fn is_token(c: &DeckCard) -> bool {
    c.design.as_ref().is_some_and(|d| d.card.is_token())
        || c.meta
            .layout
            .as_deref()
            .is_some_and(|l| l.contains("token") || l == "emblem")
        || c.meta
            .type_line
            .as_deref()
            .is_some_and(|t| t.starts_with("Token") || t.starts_with("Emblem"))
}

fn own_emblems(d: &CardDesign) -> impl Iterator<Item = &str> {
    std::iter::once(&d.emblem)
        .chain(
            d.faces
                .iter()
                .filter_map(|f| f.settings.as_ref().map(|s| &s.emblem)),
        )
        .filter_map(|e| match e {
            EmblemChoice::Own { image } => Some(image.blob.as_str()),
            _ => None,
        })
}

/// Every image of the deck and of its collections, in the order it is written, with its path
/// without extension.
pub fn paths(deck: &Deck, collections: &[Collection]) -> Vec<(String, String)> {
    let mut p = Paths::default();
    let digits = deck.cards.len().to_string().len().max(3);
    let cards: Vec<(String, &DeckCard)> = deck
        .cards
        .iter()
        .enumerate()
        .map(|(i, c)| (numbered(i, digits, &c.meta.name), c))
        .collect();
    // The deck back first: a card that has it chosen by hand does not take it away.
    if let Some(b) = &deck.default_back {
        p.add(&b.blob, "backs", "Deck back");
    }
    for (name, c) in &cards {
        let folder = if is_token(c) { "tokens" } else { "cards" };
        if let Some(f) = &c.front {
            p.add(&f.blob, folder, name);
        }
        match &c.back {
            BackSpec::Dfc { image } => p.add(&image.blob, folder, &format!("{name} (back)")),
            // On a double-faced card, the one chosen by hand is its other face.
            BackSpec::Custom { image } if c.meta.is_dfc => {
                p.add(&image.blob, folder, &format!("{name} (back)"));
            }
            BackSpec::Custom { image } => p.add(&image.blob, "backs", name),
            BackSpec::DeckDefault => {}
        }
    }
    let designs = || {
        cards
            .iter()
            .filter_map(|(name, c)| Some((name, c.design.as_ref()?)))
    };
    for (name, d) in designs() {
        for art in d.faces.iter().filter_map(|f| f.art.as_ref()) {
            p.add(&art.image.blob, "art", name);
        }
    }
    for (name, d) in designs() {
        if let Some(f) = &d.before.front {
            p.add(&f.blob, "before", name);
        }
        if let BackSpec::Dfc { image } | BackSpec::Custom { image } = &d.before.back {
            p.add(&image.blob, "before", &format!("{name} (back)"));
        }
        // The whole card an illustration was cropped from.
        for art in d.faces.iter().filter_map(|f| f.art.as_ref()) {
            if let ArtSource::CardCrop { blob } = &art.source {
                p.add(blob, "before", name);
            }
        }
    }
    for c in collections {
        if let Some(e) = &c.emblem {
            let name = clean(&c.name);
            let name = if name.is_empty() { "Emblem" } else { &name };
            p.add(&e.blob, "emblems", name);
        }
    }
    for (name, d) in designs() {
        for blob in own_emblems(d) {
            p.add(blob, "emblems", name);
        }
    }
    p.out
}
