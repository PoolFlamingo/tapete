//! **«Diseñar el deck»**: borradores en bloque (Fase 6, paso 6.1 del plan de
//! la 2.0). Para cada carta de Scryfall o propia vinculada **sin diseño**, un
//! borrador con la colección elegida, el arte de Scryfall de provisional y
//! su número por el orden del deck. Las copias de una carta comparten diseño.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use proxy_core::design::model::{CardDesign, Collection, DesignLang};
use proxy_core::model::DeckCard;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use ts_rs::TS;

use super::{art, draft, preview};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DesignProgressEvent {
    pub job_id: u32,
    pub done: u32,
    pub total: u32,
    /// La carta ya con su borrador; `None` si se saltó o falló.
    pub card: Option<DeckCard>,
    /// Esta carta no se pudo preparar (se sigue con las demás).
    pub failed: bool,
}

#[derive(Debug, Clone, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DesignDoneEvent {
    pub job_id: u32,
    pub error: Option<AppError>,
}

/// El borrador de una carta, con el arte de Scryfall en cada cara impresa.
async fn draft_for(
    st: &AppState,
    card: &DeckCard,
    id: &str,
    collection_data: Option<&Collection>,
    used: &[String],
    lang: DesignLang,
) -> AppResult<CardDesign> {
    let api = st.scryfall.clone();
    let en = draft::full_card(&st.db, api.as_ref(), id).await?;
    let data = draft::full_data(&st.db, api.as_ref(), &en, lang).await?;
    let mut d = draft::assemble_draft(card, data, collection_data, used).design;
    draft::fill_texts(&mut d, lang);
    for i in 0..d.faces.len() {
        // La aventura y el flip comparten la ilustración de la carta; las
        // partidas, Fusionar, Habitaciones y Secuelas se quedan cada una con
        // su trozo (`desde_scryfall`); la carta fundida de un meld no tiene
        // la suya aquí.
        if d.card.meld_top.is_some() && i == 1 {
            continue;
        }
        match art::from_scryfall(st, id, i).await {
            Ok(a) => {
                if let Some(f) = d.faces.get_mut(i) {
                    f.art = Some(a);
                }
            }
            Err(e) if matches!(e.code, ErrorCode::Network | ErrorCode::RateLimited) => {
                return Err(e)
            }
            Err(_) => {}
        }
    }
    Ok(d)
}

/// Hace los borradores en orden y avisa de cada carta.
pub async fn make_drafts(
    app: &AppHandle,
    job_id: u32,
    cards: Vec<DeckCard>,
    mut used: Vec<String>,
    collection_data: Option<Collection>,
    lang: DesignLang,
    cancelled: &AtomicBool,
) -> AppResult<()> {
    let st = app.state::<AppState>();
    let total = cards.len() as u32;
    let mut finished: HashMap<String, CardDesign> = HashMap::new();
    for (i, card) in cards.into_iter().enumerate() {
        if cancelled.load(Ordering::SeqCst) {
            return Err(AppError::new(ErrorCode::Cancelled));
        }
        let id = draft::linked_scryfall_id(&card).map(String::from);
        let outcome: AppResult<Option<DeckCard>> = match (&card.design, id) {
            (None, Some(id)) => {
                let d = match finished.get(&id) {
                    Some(d) => Ok(d.clone()),
                    None => draft_for(&st, &card, &id, collection_data.as_ref(), &used, lang).await,
                };
                match d {
                    Ok(d) => {
                        if let std::collections::hash_map::Entry::Vacant(v) = finished.entry(id) {
                            used.push(d.footer.number.clone());
                            v.insert(d.clone());
                        }
                        let app2 = app.clone();
                        tauri::async_runtime::spawn_blocking(move || {
                            preview::apply(&app2.state::<AppState>(), &card, &d, lang)
                        })
                        .await
                        .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?
                        .map(Some)
                    }
                    Err(e) => Err(e),
                }
            }
            // Ya diseñada, o propia sin vincular: no se toca.
            _ => Ok(None),
        };
        let (card, failed) = match outcome {
            Ok(c) => (c, false),
            // Sin red, o con Scryfall pidiendo calma, no tiene sentido seguir
            // carta a carta.
            Err(e) if matches!(e.code, ErrorCode::Network | ErrorCode::RateLimited) => {
                return Err(e)
            }
            Err(e) => {
                tracing::warn!(codigo = ?e.code, "no se pudo hacer el borrador");
                (None, true)
            }
        };
        let _ = app.emit(
            "design://progress",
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
