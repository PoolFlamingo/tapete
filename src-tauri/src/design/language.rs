//! **Completar un idioma de diseño** en las cartas ya diseñadas de un deck:
//! al elegir, por ejemplo, el francés, cada diseño al que le falta se baja
//! su impresión francesa (nombre, tipo y reglas oficiales) y se le ponen los
//! textos en francés; luego se rehace su miniatura. En japonés, coreano y
//! chino, antes se bajan sus letras (`letras_cjk`). Sin red, las cartas se
//! quedan con el inglés de respaldo y el aviso; se puede volver a lanzar.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use proxy_core::design::model::{CardDesign, DesignLang};
use proxy_core::model::DeckCard;
use tauri::{AppHandle, Emitter, Manager};

use super::batch::DesignProgressEvent;
use super::{cjk_fonts, draft, preview};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;

/// Si al diseño le falta algo de `lang` (los datos de Scryfall o sus textos).
pub fn lacks_language(d: &CardDesign, lang: DesignLang) -> bool {
    !d.card.has_language(lang) || d.faces.iter().any(|f| !f.texts.has(lang))
}

/// El diseño con `lang` completo.
async fn complete(st: &AppState, d: &CardDesign, lang: DesignLang) -> AppResult<CardDesign> {
    let mut d = d.clone();
    if !d.card.has_language(lang) && d.card.external.is_some() {
        // Una ficha que Scryfall no tiene: no hay impresión que bajar; el
        // idioma queda sin texto oficial (y el tipo, de las tablas).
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

/// Completa `lang` carta a carta y avisa de cada una por
/// `designlang://progress` (la carta ya con su miniatura en ese idioma).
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
    // Las copias de una carta comparten diseño: se completa una vez.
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
                .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?
                .map(Some)
            }
            Err(e) => Err(e),
        };
        let (card, failed) = match outcome {
            Ok(c) => (c, false),
            // Sin red, o con Scryfall pidiendo calma, no se sigue.
            Err(e) if matches!(e.code, ErrorCode::Network | ErrorCode::RateLimited) => {
                return Err(e)
            }
            Err(e) => {
                tracing::warn!(codigo = ?e.code, "no se pudo completar el idioma");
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
            "../../crates/proxy-core/tests/compatibilidad/diseno-2.5.9.json"
        ))
        .unwrap();
        assert!(!lacks_language(&d, DesignLang::Es));
        assert!(lacks_language(&d, DesignLang::Fr));
        // Sin impresión en rumano: con saberlo basta para los datos.
        d.card.set_textless(DesignLang::Ro, true);
        assert!(lacks_language(&d, DesignLang::Ro));
        draft::fill_texts(&mut d, DesignLang::Ro);
        assert!(!lacks_language(&d, DesignLang::Ro));
        // El nombre temático español pasa al rumano.
        assert_eq!(
            d.faces[0].texts.get(DesignLang::Ro).name,
            "Crepúsculo de Veldora"
        );
    }
}
