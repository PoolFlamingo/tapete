//! **Completing a design language** on the already designed cards of a deck: when picking, say,
//! French, every design that lacks it gets its French printing downloaded (official name, type and
//! rules) and the French texts set; then its thumbnail is redone. In Japanese, Korean and Chinese,
//! their fonts are downloaded first (`cjk_fonts`). Without network, the cards keep the English
//! fallback and the notice; it can be run again.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use tapete_core::design::model::{CardDesign, DesignLang};
use tapete_core::design::own_card;
use tapete_core::model::DeckCard;
use tauri::{AppHandle, Emitter, Manager};

use super::batch::DesignProgressEvent;
use super::{cjk_fonts, draft, preview};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;

/// Whether the design lacks something of `lang` (the Scryfall data or its texts).
pub fn lacks_language(d: &CardDesign, lang: DesignLang) -> bool {
    !d.card.has_language(lang) || d.faces.iter().any(|f| !f.texts.has(lang))
}

/// The design with `lang` complete.
async fn complete(st: &AppState, d: &CardDesign, lang: DesignLang) -> AppResult<CardDesign> {
    let mut d = d.clone();
    if d.card.is_own() {
        // Written by hand: there is no printing to look for, its text is the one it has.
        own_card::add_language(&mut d.card, lang);
    } else if !d.card.has_language(lang) && d.card.external.is_some() {
        // A token Scryfall does not have: there is no printing to download; the language is left
        // without official text (and the type, from the tables).
        let lone = crate::scryfall::models::ScryCard {
            layout: d.card.layout.clone(),
            ..Default::default()
        };
        draft::add_language(&mut d.card, &lone, lang, None);
    } else if !d.card.has_language(lang) {
        let api = st.scryfall.clone();
        let en = draft::full_card(&st.db, api.as_ref(), &d.card.scryfall_id).await?;
        let p = draft::printing(&st.db, api.as_ref(), &en, lang).await?;
        draft::add_language(&mut d.card, &en, lang, p.as_ref());
    }
    draft::fill_texts(&mut d, lang);
    Ok(d)
}

/// Completes `lang` card by card and reports each one through `designlang://progress` (the card
/// already with its thumbnail in that language).
pub async fn complete_deck(
    app: &AppHandle,
    job_id: u32,
    cards: Vec<DeckCard>,
    lang: DesignLang,
    cancelled: &AtomicBool,
) -> AppResult<()> {
    let st = app.state::<AppState>();
    if cjk_fonts::needs(lang) {
        cjk_fonts::download(&st, lang).await?;
    }
    if matches!(lang, DesignLang::Es | DesignLang::En) {
        return Ok(());
    }
    let pending: Vec<DeckCard> = cards
        .into_iter()
        .filter(|c| c.design.as_ref().is_some_and(|d| lacks_language(d, lang)))
        .collect();
    let total = pending.len() as u32;
    // The copies of a card share the design: it is completed once.
    let mut finished: HashMap<String, CardDesign> = HashMap::new();
    for (i, card) in pending.into_iter().enumerate() {
        if cancelled.load(Ordering::SeqCst) {
            return Err(AppError::new(ErrorCode::Cancelled));
        }
        let Some(d) = card.design.clone() else {
            continue;
        };
        let key = serde_json::to_string(&d).unwrap_or_default();
        let fresh = match finished.get(&key) {
            Some(n) => Ok(n.clone()),
            None => complete(&st, &d, lang).await,
        };
        let outcome = match fresh {
            Ok(n) => {
                finished.insert(key, n.clone());
                let app2 = app.clone();
                tauri::async_runtime::spawn_blocking(move || {
                    preview::apply(&app2.state::<AppState>(), &card, &n, lang)
                })
                .await
                .map_err(|e| AppError::new(ErrorCode::Internal).with("detail", e))?
                .map(Some)
            }
            Err(e) => Err(e),
        };
        let (card, failed) = match outcome {
            Ok(c) => (c, false),
            // Without network, or with Scryfall asking to slow down, it does not go on.
            Err(e) if matches!(e.code, ErrorCode::Network | ErrorCode::RateLimited) => {
                return Err(e)
            }
            Err(e) => {
                tracing::warn!(code = ?e.code, "could not complete the language");
                (None, true)
            }
        };
        let _ = app.emit(
            "designlang://progress",
            DesignProgressEvent {
                job_id,
                done: i as u32 + 1,
                total,
                card,
                failed,
            },
        );
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_until_it_has_language_data_and_texts() {
        let mut d: CardDesign = serde_json::from_str(include_str!(
            "../../crates/tapete-core/tests/compatibility/design-2.5.9.json"
        ))
        .unwrap();
        assert!(!lacks_language(&d, DesignLang::Es));
        assert!(lacks_language(&d, DesignLang::Fr));
        // No printing in Romanian: knowing that is enough for the data.
        d.card.set_textless(DesignLang::Ro, true);
        assert!(lacks_language(&d, DesignLang::Ro));
        draft::fill_texts(&mut d, DesignLang::Ro);
        assert!(!lacks_language(&d, DesignLang::Ro));
        // The Spanish thematic name carries over to Romanian.
        assert_eq!(
            d.faces[0].texts.get(DesignLang::Ro).name,
            "Crepúsculo de Veldora"
        );
    }
}
