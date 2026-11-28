//! Comandos de sistema: comprobar que el puente con la pantalla funciona.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};

/// En qué sistema corre la app (`app_plataforma`; la pantalla, en `lib/plataforma.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum Platform {
    #[serde(rename = "escritorio")]
    Desktop,
    Android,
    Ios,
}

impl Platform {
    pub const fn current() -> Self {
        if cfg!(target_os = "android") {
            Self::Android
        } else if cfg!(target_os = "ios") {
            Self::Ios
        } else {
            Self::Desktop
        }
    }
}

/// Contesta `"pong"`. Sirve para comprobar el puente IPC de punta a punta.
#[tauri::command]
pub fn ping() -> String {
    "pong".to_string()
}

/// Devuelve siempre un error `InvalidInput`: prueba de que los errores llegan
/// a la pantalla con su código y se traducen.
#[tauri::command]
pub fn ping_error() -> AppResult<()> {
    Err(AppError::new(ErrorCode::InvalidInput).with("detalle", "prueba"))
}

/// En qué sistema corre la app (la pantalla decide con ello si se toca con el
/// dedo y qué enseñar: sin «Mostrar en la carpeta» en móvil, por ejemplo).
#[tauri::command]
pub fn app_platform() -> Platform {
    Platform::current()
}

/// Sale de la app (el botón «atrás» de Android en la biblioteca: no hay «cerrar»).
/// La pantalla guarda antes lo suyo.
#[tauri::command]
pub fn app_exit(app: tauri::AppHandle) {
    app.exit(0);
}

/// Esconde o enseña las barras del sistema de Android (la pantalla completa de
/// la mesa). En escritorio no hace nada: la pantalla usa la ventana.
#[tauri::command]
pub fn app_fullscreen(app: tauri::AppHandle, enabled: bool) -> AppResult<()> {
    without_bars_is_ok(crate::android::fullscreen(&app, enabled))
}

/// Sin Android no hay barras del sistema que esconder: `Unsupported` es un
/// «nada que hacer», no un fallo. Cualquier otro error sí se devuelve.
fn without_bars_is_ok(r: AppResult<()>) -> AppResult<()> {
    match r {
        Err(e) if e.code == ErrorCode::Unsupported => Ok(()),
        other => other,
    }
}

/// Comparte un texto (el código o el enlace de invitación de una partida) con
/// otra app del móvil. El plugin de Android solo comparte ficheros, así que el
/// texto va en uno temporal de la caché (`invitacion.txt`, borrado por el
/// barrido). Fuera de Android da `Unsupported`: la pantalla solo lo ofrece allí.
#[tauri::command]
pub async fn app_share_text(app: tauri::AppHandle, text: String) -> AppResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        let copy = crate::file_access::temporary(&app, "invitacion.txt")?;
        std::fs::write(copy.path(), text.as_bytes())?;
        let path = copy.keep();
        crate::android::share(&app, &path, "text/plain")
    })
    .await
    .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fullscreen_without_android_is_not_an_error() {
        assert!(without_bars_is_ok(Err(AppError::new(ErrorCode::Unsupported))).is_ok());
        assert!(without_bars_is_ok(Ok(())).is_ok());
        let failure = without_bars_is_ok(Err(AppError::new(ErrorCode::Internal)));
        assert_eq!(failure.map_err(|e| e.code), Err(ErrorCode::Internal));
    }
}

/// El icono de la app con los colores del tema (`icono.rs`): lo manda la
/// pantalla cada vez que cambia el tema (`lib/icono-vivo.ts`).
#[tauri::command]
pub async fn app_icon(
    app: tauri::AppHandle,
    colors: crate::app_icon::IconColorsHex,
) -> AppResult<()> {
    tauri::async_runtime::spawn_blocking(move || {
        use tauri::Manager;
        crate::app_icon::apply(&app, &app.state::<crate::state::AppState>(), &colors)
    })
    .await
    .map_err(|e| AppError::new(ErrorCode::Internal).with("detalle", e))?
}
