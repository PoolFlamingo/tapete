//! **Live preview** of the editor: the frontend registers the design being edited and requests the
//! image through `tapimg://…/d/<fingerprint>/<width>`. This way no bytes travel through IPC and
//! WebKit caches by URL. The 64 most recent designs are kept (it grows with every keystroke).

use std::collections::{HashMap, VecDeque};

use image::RgbaImage;
use tapete_core::design::effective::EffectiveDesign;
use tapete_core::design::layout_engine::card_layout;
use tapete_core::design::model::{ArtFraming, CardDesign, DesignLang, DesignStatus, DesignWarning};
use tapete_core::design::render::RenderTarget;
use tapete_core::model::{BackSpec, CardEdits, CardSize, CardSource, DeckCard, ImageOrigin};

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::paint::{collections_by_id, effective_of, fingerprint_of, paint, paint_layer};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;

const MAX: usize = 64;
/// Width of the thumbnail saved as the `front` of the card.
pub const THUMBNAIL_WIDTH: u32 = 1000;

#[derive(Default)]
pub struct PreviewRegistry {
    m: HashMap<String, (EffectiveDesign, u32, DesignLang)>,
    order: VecDeque<String>,
}

impl PreviewRegistry {
    fn insert(&mut self, fingerprint: String, v: (EffectiveDesign, u32, DesignLang)) {
        if !self.m.contains_key(&fingerprint) {
            self.order.push_back(fingerprint.clone());
        }
        self.m.insert(fingerprint, v);
        while self.order.len() > MAX {
            if let Some(v) = self.order.pop_front() {
                self.m.remove(&v);
            }
        }
    }

    pub fn get(&self, fingerprint: &str) -> Option<(EffectiveDesign, u32, DesignLang)> {
        self.m.get(fingerprint).cloned()
    }
}

/// Registers a design for the preview and returns its fingerprint.
pub fn register(
    state: &AppState,
    d: &CardDesign,
    face: u32,
    lang: DesignLang,
) -> AppResult<String> {
    let cols = collections_by_id(state)?;
    let e = effective_of(d, &cols);
    let h = fingerprint_of(state, &e, face, lang)?;
    state
        .views
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?
        .insert(h.clone(), (e, face, lang));
    Ok(h)
}

/// The preview image (PNG with rounded corners), from the cache if it is already there.
pub fn image(state: &AppState, fingerprint: &str, width: u32) -> AppResult<Vec<u8>> {
    let path = state
        .renders_dir()
        .join("d")
        .join(format!("{fingerprint}-{width}.png"));
    if let Ok(b) = std::fs::read(&path) {
        return Ok(b);
    }
    let (e, face, lang) = state
        .views
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?
        .get(fingerprint)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("design", fingerprint))?;
    let r = paint(
        state,
        &e,
        face,
        lang,
        CardSize::MTG,
        width,
        RenderTarget::Screen,
    )?;
    let bytes = tapete_core::imaging::encode::png(&r.image)?;
    let _ = crate::store::blobs::write_atomic(&path, &bytes);
    Ok(bytes)
}

/// For moving the art without waiting for Rust: the card without the art
/// (`tapimg://…/c/<fingerprint>/<width>`) and where the art goes. The fingerprint does not depend on
/// the framing, so it stays valid while only the framing changes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LayerInfo {
    #[serde(alias = "huella")]
    pub fingerprint: String,
    /// The art window in fractions of the card: x, y, width, height.
    #[serde(alias = "arte")]
    pub art: [f32; 4],
    /// How far the art goes on below the window (extension of the fade), in fractions of the card
    /// height.
    #[serde(default)]
    pub extension: f32,
    /// The color of the art border (RGB): the background of the window if the image does not cover
    /// it (zoom below 1).
    #[serde(default)]
    #[serde(alias = "fondo")]
    pub background: [u8; 3],
    /// The corner radius in fractions of the width and of the height.
    #[serde(alias = "radio")]
    pub radius: [f32; 2],
    /// The design face whose art goes in the window.
    #[serde(alias = "cara")]
    pub face: u32,
    /// How the art looks rotated in the window (degrees, positive to the right): 90 in the bottom
    /// half of an Aftermath card, -90 in split cards.
    #[serde(default)]
    #[serde(alias = "giro")]
    pub rotation: f32,
}

/// Accepted sides of the reduced art (`/b/<blob>/<side>`).
pub const ART_SIDES: [u32; 2] = [1000, 2000];

fn layer_path(state: &AppState, fingerprint: &str, width: u32) -> std::path::PathBuf {
    state
        .renders_dir()
        .join("c")
        .join(format!("{fingerprint}-{width}.png"))
}

fn layer_info_path(state: &AppState, fingerprint: &str) -> std::path::PathBuf {
    state
        .renders_dir()
        .join("c")
        .join(format!("{fingerprint}.json"))
}

/// Paints (or takes from the cache) the layer of a design. `None` if the face carries no art of its
/// own or has no art.
pub fn layer(
    state: &AppState,
    d: &CardDesign,
    face: u32,
    lang: DesignLang,
    width: u32,
) -> AppResult<Option<LayerInfo>> {
    let cols = collections_by_id(state)?;
    let mut e = effective_of(d, &cols);
    // Without framing, only the art that moves: this way the layer stays useful while it changes.
    // The one of the other part of a composite goes painted in the layer and keeps its own
    // (otherwise, on switching to part 2, part 1 went back to the initial framing).
    if let Some(a) = e
        .design
        .faces
        .get_mut(face as usize)
        .and_then(|f| f.art.as_mut())
    {
        a.framing = ArtFraming::default();
    }
    let h = fingerprint_of(state, &e, face, lang)?;
    state
        .views
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?
        .insert(h.clone(), (e.clone(), face, lang));
    let (path, info_path) = (layer_path(state, &h, width), layer_info_path(state, &h));
    if path.exists() {
        if let Some(i) = std::fs::read(&info_path)
            .ok()
            .and_then(|b| serde_json::from_slice::<LayerInfo>(&b).ok())
        {
            return Ok(Some(i));
        }
    }
    let Some(c) = paint_layer(state, &e, face, lang, width)? else {
        return Ok(None);
    };
    let has_art = e.design.faces.get(c.face).is_some_and(|f| f.art.is_some());
    if !has_art {
        return Ok(None);
    }
    let info = LayerInfo {
        fingerprint: h,
        art: c.art,
        extension: c.extension,
        background: c.background,
        radius: c.radius,
        face: c.face as u32,
        rotation: c.rotation,
    };
    let _ = crate::store::blobs::write_atomic(&path, &tapete_core::imaging::encode::png(&c.image)?);
    if let Ok(b) = serde_json::to_vec(&info) {
        let _ = crate::store::blobs::write_atomic(&info_path, &b);
    }
    Ok(Some(info))
}

/// The image of a layer already requested with [`layer`] (PNG), from the cache if it is there.
pub fn layer_image(state: &AppState, fingerprint: &str, width: u32) -> AppResult<Vec<u8>> {
    let path = layer_path(state, fingerprint, width);
    if let Ok(b) = std::fs::read(&path) {
        return Ok(b);
    }
    let (e, face, lang) = state
        .views
        .lock()
        .map_err(|_| AppError::new(ErrorCode::Internal))?
        .get(fingerprint)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("design", fingerprint))?;
    let c = paint_layer(state, &e, face, lang, width)?
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("design", fingerprint))?;
    let bytes = tapete_core::imaging::encode::png(&c.image)?;
    let _ = crate::store::blobs::write_atomic(&path, &bytes);
    Ok(bytes)
}

/// An image from the store reduced to `side` px (the longest side), for moving it in the preview.
/// JPEG, or PNG if it has transparency. Returns the bytes and the type.
pub fn reduced_art(state: &AppState, blob: &str, side: u32) -> AppResult<(Vec<u8>, &'static str)> {
    use tapete_core::design::render::ImageSource;
    let dir = state.renders_dir().join("b");
    let (jpg, png) = (
        dir.join(format!("{blob}-{side}.jpg")),
        dir.join(format!("{blob}-{side}.png")),
    );
    if let Ok(b) = std::fs::read(&jpg) {
        return Ok((b, "image/jpeg"));
    }
    if let Ok(b) = std::fs::read(&png) {
        return Ok((b, "image/png"));
    }
    let images = super::resources::StoreImages {
        db: &state.db,
        blobs: &state.blobs,
        cache: &state.images,
    };
    let img = images
        .image(blob)
        .ok_or_else(|| AppError::new(ErrorCode::NotFound).with("blob", blob))?;
    let r = tapete_core::design::render::shrunk(&img, side);
    let (bytes, kind, path) = if r.pixels().any(|p| p[3] < 255) {
        (tapete_core::imaging::encode::png(&r)?, "image/png", png)
    } else {
        (
            tapete_core::imaging::encode::jpeg(&r, 88)?,
            "image/jpeg",
            jpg,
        )
    };
    let _ = crate::store::blobs::write_atomic(&path, &bytes);
    Ok((bytes, kind))
}

/// The notices of a design (text that does not fit, missing symbols…), without saving anything.
pub fn notices(
    state: &AppState,
    d: &CardDesign,
    lang: DesignLang,
) -> AppResult<Vec<DesignWarning>> {
    let cols = collections_by_id(state)?;
    let e = effective_of(d, &cols);
    let mut v = Vec::new();
    if e.collection_lost {
        v.push(DesignWarning::CollectionLost);
    }
    for face in 0..d.faces.len().max(1) as u32 {
        for a in paint(
            state,
            &e,
            face,
            lang,
            CardSize::MTG,
            300,
            RenderTarget::Print,
        )?
        .warnings
        {
            if !v.contains(&a) {
                v.push(a);
            }
        }
    }
    Ok(v)
}

fn save_thumbnail(state: &AppState, img: &RgbaImage) -> AppResult<tapete_core::model::FaceImage> {
    let bytes = tapete_core::imaging::encode::jpeg(img, 92)?;
    state
        .blobs
        .put_bytes(&state.db, &bytes, ImageOrigin::Designed)
}

/// Applies a design to a card: paints the 1000 px thumbnail (and that of the other face for DFCs),
/// saves it in the store and returns the new card. It does not write the deck: the frontend applies
/// it (undo keeps working).
pub fn apply(
    state: &AppState,
    card: &DeckCard,
    d: &CardDesign,
    lang: DesignLang,
) -> AppResult<DeckCard> {
    let cols = collections_by_id(state)?;
    let e = effective_of(d, &cols);
    let key = fingerprint_of(state, &e, 0, lang)?;
    let front_side = paint(
        state,
        &e,
        0,
        lang,
        CardSize::MTG,
        THUMBNAIL_WIDTH,
        RenderTarget::Print,
    )?;
    let front = save_thumbnail(state, &front_side.image)?;
    let two_faced = d.faces.len() >= 2 && card_layout(&d.card).0.printed_faces() == 2;
    let back = if two_faced {
        let back_render = paint(
            state,
            &e,
            1,
            lang,
            CardSize::MTG,
            THUMBNAIL_WIDTH,
            RenderTarget::Print,
        )?;
        BackSpec::Dfc {
            image: save_thumbnail(state, &back_render.image)?,
        }
    } else {
        // If it was a Scryfall DFC before and the design is single-faced, the back goes back to
        // that of the deck.
        match &d.before.back {
            BackSpec::Dfc { .. } => BackSpec::DeckDefault,
            other => other.clone(),
        }
    };
    let mut fresh = card.clone();
    // A token from another source stays linked to it (without a Scryfall id).
    let own = d.card.is_own();
    fresh.source = match &d.card.external {
        // One written by hand goes on being linked to nothing.
        _ if own => CardSource::Custom {
            scryfall_id: None,
            external: None,
        },
        Some(r) if d.card.scryfall_id.is_empty() => CardSource::Custom {
            scryfall_id: None,
            external: Some(r.clone()),
        },
        _ => CardSource::Custom {
            scryfall_id: Some(d.card.scryfall_id.clone()),
            external: None,
        },
    };
    fresh.front = Some(front);
    fresh.back = back;
    fresh.edits = CardEdits::default();
    fresh.meta.is_dfc = two_faced;
    // What it is said to be goes apart from the design: it stays if the design is removed.
    fresh.own_data = own.then(|| d.card.clone());
    let mut d = d.clone();
    d.thumb_key = Some(key);
    fresh.design = Some(d);
    Ok(fresh)
}

/// Redoes the outdated thumbnails of a deck (a collection, a font, the pack or the symbols changed)
/// and returns only the cards that change.
pub fn rerender(
    state: &AppState,
    cards: &[DeckCard],
    lang: DesignLang,
) -> AppResult<Vec<DeckCard>> {
    let cols = collections_by_id(state)?;
    let mut changed = Vec::new();
    for c in cards {
        let Some(d) = &c.design else { continue };
        // A design saved with the type in English ("Land") is fixed.
        let mut repaired = d.clone();
        let types = tapete_core::design::draft::fix_spanish_types(&mut repaired.card)
            | tapete_core::design::draft::fix_types(&mut repaired.card, lang);
        let e = effective_of(&repaired, &cols);
        if !types && d.thumb_key.as_deref() == Some(fingerprint_of(state, &e, 0, lang)?.as_str()) {
            continue;
        }
        changed.push(apply(state, c, &repaired, lang)?);
    }
    Ok(changed)
}

/// Renumbers the designs by the deck order (`0001…`; tokens, `T001…`). The copies of a card share
/// the number and the hand-written ones do not change. Returns only the cards that change, already
/// with their thumbnail.
pub fn renumber(
    state: &AppState,
    cards: &[DeckCard],
    lang: DesignLang,
) -> AppResult<Vec<DeckCard>> {
    use tapete_core::design::draft::number;
    let mut assigned: HashMap<String, String> = HashMap::new();
    let (mut n, mut f) = (0u32, 0u32);
    let mut changed = Vec::new();
    for c in cards {
        let Some(d) = &c.design else { continue };
        if d.footer.number_manual {
            continue;
        }
        let key = d.card.key();
        let num = match assigned.get(&key) {
            Some(x) => x.clone(),
            None => {
                let x = if d.card.is_token() {
                    f += 1;
                    number(f, true)
                } else {
                    n += 1;
                    number(n, false)
                };
                assigned.insert(key, x.clone());
                x
            }
        };
        if d.footer.number != num {
            let mut fresh = d.clone();
            fresh.footer.number = num;
            changed.push(apply(state, c, &fresh, lang)?);
        }
    }
    Ok(changed)
}

/// Removes the design and leaves the card as it was before.
pub fn remove(card: &DeckCard) -> DeckCard {
    let mut c = card.clone();
    if let Some(d) = c.design.take() {
        c.source = d.before.source;
        c.front = d.before.front;
        c.back = d.before.back;
        c.edits = d.before.edits;
    }
    c
}

/// Marks the design as ready or draft.
pub fn with_status(mut d: CardDesign, ready: bool) -> CardDesign {
    d.status = if ready {
        DesignStatus::Ready
    } else {
        DesignStatus::Draft
    };
    d
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{AppState, Paths};
    use tapete_core::design::model::{ByLang, CardData, FaceData};
    use tapete_core::model::{CardMeta, FaceImage};

    fn test_state() -> (tempfile::TempDir, AppState) {
        let dir = tempfile::tempdir().unwrap();
        let s = AppState::open(Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        (dir, s)
    }

    fn card(s: &AppState) -> (DeckCard, CardDesign) {
        let img: FaceImage = s
            .blobs
            .put_bytes(
                &s.db,
                &crate::store::blobs::tests::png(63, 88, 4),
                ImageOrigin::Upload,
            )
            .unwrap();
        let c = DeckCard {
            id: "c".into(),
            source: CardSource::Scryfall {
                scryfall_id: "x".into(),
            },
            front: Some(img),
            back: BackSpec::DeckDefault,
            edits: CardEdits::default(),
            locked: false,
            meta: CardMeta::default(),
            design: None,
            mark: None,
            own_data: None,
        };
        let data = CardData {
            scryfall_id: "x".into(),
            layout: "normal".into(),
            rarity: "common".into(),
            set: "tst".into(),
            collector_number: "1".into(),
            faces: vec![FaceData {
                name: "Sol Ring".into(),
                mana_cost: "{1}".into(),
                type_line: ByLang {
                    es: "Artefacto".into(),
                    en: "Artifact".into(),
                    others: Default::default(),
                },
                rules: ByLang {
                    es: "{T}: Agrega {C}{C}.".into(),
                    en: "{T}: Add {C}{C}.".into(),
                    others: Default::default(),
                },
                ..FaceData::default()
            }],
            ..CardData::default()
        };
        let d = crate::design::draft::assemble_draft(&c, data, None, &[]).design;
        (c, d)
    }

    #[test]
    fn preview_save_and_remove() {
        let (_dir, s) = test_state();
        let (c, d) = card(&s);
        let h = register(&s, &d, 0, DesignLang::Es).unwrap();
        let png = image(&s, &h, 488).unwrap();
        let i = image::load_from_memory(&png).unwrap();
        assert_eq!(i.width(), 488);
        // From the cache, the same.
        assert_eq!(image(&s, &h, 488).unwrap(), png);
        // An unregistered fingerprint does not exist.
        assert_eq!(
            image(&s, &"f".repeat(64), 488).unwrap_err().code,
            ErrorCode::NotFound
        );
        // Without Scryfall symbols downloaded, it warns.
        let found_notices = notices(&s, &d, DesignLang::Es).unwrap();
        assert!(found_notices
            .iter()
            .any(|a| matches!(a, DesignWarning::MissingSymbols { .. })));

        let fresh = apply(&s, &c, &d, DesignLang::Es).unwrap();
        let f = fresh.front.clone().unwrap();
        assert_eq!(f.origin, ImageOrigin::Designed);
        assert_eq!(f.width, THUMBNAIL_WIDTH);
        assert!(matches!(
            fresh.source,
            CardSource::Custom {
                scryfall_id: Some(_),
                ..
            }
        ));
        let restored = remove(&fresh);
        assert_eq!(restored, c);

        // Up to date: nothing to redo. With another collection (another fingerprint), there is.
        assert!(rerender(&s, std::slice::from_ref(&fresh), DesignLang::Es)
            .unwrap()
            .is_empty());
        let col = crate::store::collections::save(
            &s.db,
            &crate::store::collections::tests::new_collection("Tensura 2"),
        )
        .unwrap();
        let mut another = fresh.clone();
        if let Some(d) = another.design.as_mut() {
            d.collection = Some(col.id.clone());
        }
        let r = rerender(&s, &[another], DesignLang::Es).unwrap();
        assert_eq!(r.len(), 1);
        assert_ne!(
            r[0].design.as_ref().unwrap().thumb_key,
            fresh.design.as_ref().unwrap().thumb_key
        );
    }

    #[test]
    fn layer_for_moving_the_art() {
        use tapete_core::design::model::{ArtRef, ArtSource};
        let (_dir, s) = test_state();
        let (c, mut d) = card(&s);
        // Without art there is no layer.
        assert!(layer(&s, &d, 0, DesignLang::Es, 488).unwrap().is_none());
        let img = s
            .blobs
            .put_bytes(
                &s.db,
                &crate::store::blobs::tests::png(1500, 900, 7),
                ImageOrigin::Upload,
            )
            .unwrap();
        d.faces[0].art = Some(ArtRef {
            image: img.clone(),
            source: ArtSource::Upload,
            framing: ArtFraming::default(),
        });
        let a = layer(&s, &d, 0, DesignLang::Es, 488).unwrap().unwrap();
        assert_eq!(a.face, 0);
        assert!(a.art[2] > 0.5 && a.art[3] > 0.2);
        // Another framing: the same layer (and from the cache).
        if let Some(x) = d.faces[0].art.as_mut() {
            x.framing.zoom = 2.0;
            x.framing.offset_x = 0.5;
        }
        assert_eq!(layer(&s, &d, 0, DesignLang::Es, 488).unwrap().unwrap(), a);
        let png = layer_image(&s, &a.fingerprint, 488).unwrap();
        assert_eq!(image::load_from_memory(&png).unwrap().width(), 488);
        // At another width it is painted when requested.
        let png = layer_image(&s, &a.fingerprint, 745).unwrap();
        assert_eq!(image::load_from_memory(&png).unwrap().width(), 745);
        // The reduced art: the long side, at most the requested one.
        let (b, kind) = reduced_art(&s, &img.blob, 1000).unwrap();
        assert_eq!(kind, "image/jpeg");
        let r = image::load_from_memory(&b).unwrap();
        assert_eq!((r.width(), r.height()), (1000, 600));
        assert_eq!(reduced_art(&s, &img.blob, 1000).unwrap().0, b);
        assert_eq!(
            reduced_art(&s, &"f".repeat(64), 1000).unwrap_err().code,
            ErrorCode::NotFound
        );
        // An Aftermath card: the layer of part 2 has the art of part 1 painted with its framing (it
        // changes with it) and does not depend on that of part 2.
        d.card.layout = "split".into();
        d.card.keywords = vec!["Aftermath".into()];
        d.card.faces.push(d.card.faces[0].clone());
        d.faces.push(d.faces[0].clone());
        let p2 = layer(&s, &d, 1, DesignLang::Es, 488).unwrap().unwrap();
        assert_eq!((p2.face, p2.rotation), (1, 90.0));
        if let Some(x) = d.faces[1].art.as_mut() {
            x.framing.zoom = 1.7;
        }
        assert_eq!(layer(&s, &d, 1, DesignLang::Es, 488).unwrap().unwrap(), p2);
        if let Some(x) = d.faces[0].art.as_mut() {
            x.framing.offset_y = -0.9;
        }
        let another = layer(&s, &d, 1, DesignLang::Es, 488).unwrap().unwrap();
        assert_ne!(another.fingerprint, p2.fingerprint);
        let _ = c;
    }

    /// Step 6.1: 3 cards and 2 tokens numbered as in "Design the deck"; moving changes nothing
    /// until "Renumber"; a number set by hand survives.
    #[test]
    fn deck_numbers_and_renumbering() {
        let (_dir, s) = test_state();
        let (base, _) = card(&s);
        let make = |id: &str, token: bool, used: &[String]| {
            let mut c = base.clone();
            c.id = id.into();
            let data = CardData {
                scryfall_id: format!("s-{id}"),
                layout: if token { "token" } else { "normal" }.into(),
                rarity: "common".into(),
                set: "tst".into(),
                collector_number: "1".into(),
                faces: vec![FaceData {
                    name: id.into(),
                    type_line: ByLang {
                        es: if token { "Criatura ficha" } else { "Artefacto" }.into(),
                        en: if token { "Token Creature" } else { "Artifact" }.into(),
                        others: Default::default(),
                    },
                    ..FaceData::default()
                }],
                ..CardData::default()
            };
            let d = crate::design::draft::assemble_draft(&c, data, None, used).design;
            apply(&s, &c, &d, DesignLang::Es).unwrap()
        };
        let mut used = Vec::new();
        let mut deck = Vec::new();
        for (id, token) in [
            ("a", false),
            ("t1", true),
            ("b", false),
            ("t2", true),
            ("c", false),
        ] {
            let c = make(id, token, &used);
            used.push(c.design.as_ref().unwrap().footer.number.clone());
            deck.push(c);
        }
        let nums = |d: &[DeckCard]| -> Vec<String> {
            d.iter()
                .map(|c| c.design.as_ref().unwrap().footer.number.clone())
                .collect()
        };
        assert_eq!(nums(&deck), ["0001", "T001", "0002", "T002", "0003"]);
        // Moving the last one to the beginning does not change any number...
        let last = deck.pop().unwrap();
        deck.insert(0, last);
        assert_eq!(nums(&deck), ["0003", "0001", "T001", "0002", "T002"]);
        // ...until renumbering. With a number set by hand on "b", which stays.
        if let Some(d) = deck[3].design.as_mut() {
            d.footer.number = "0099".into();
            d.footer.number_manual = true;
        }
        let changed = renumber(&s, &deck, DesignLang::Es).unwrap();
        for c in changed {
            let i = deck.iter().position(|x| x.id == c.id).unwrap();
            deck[i] = c;
        }
        assert_eq!(nums(&deck), ["0001", "0002", "T001", "0099", "T002"]);
    }
}
