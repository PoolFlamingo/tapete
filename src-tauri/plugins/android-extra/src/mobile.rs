//! La parte de Rust del plugin de Android: cada función llama a su
//! `@Command` de `AndroidExtraPlugin.kt`.

use std::path::Path;

use serde::{Deserialize, Serialize};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::plugin::PluginHandle;
use tauri::Runtime;

/// El paquete Kotlin del plugin.
pub const IDENTIFIER: &str = "com.estigio.proxybuilder.extra";

pub type OpResult<T> = Result<T, tauri::plugin::mobile::PluginInvokeError>;

pub struct AndroidExtra<R: Runtime>(PluginHandle<R>);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShareArgs<'to> {
    #[serde(rename = "ruta")]
    path: &'to str,
    #[serde(rename = "tipo")]
    kind: &'to str,
}

#[derive(Serialize)]
struct ToggleArgs {
    #[serde(rename = "si")]
    on: bool,
}

#[derive(Serialize)]
struct TextArgs<'to> {
    #[serde(rename = "texto")]
    text: &'to str,
}

#[derive(Serialize)]
struct PathArgs<'to> {
    #[serde(rename = "ruta")]
    path: &'to str,
}

#[derive(Serialize)]
struct Uri<'to> {
    uri: &'to str,
}

#[derive(Serialize)]
struct ListenArgs {
    handler: Channel,
}

#[derive(Serialize, Deserialize)]
struct DataArgs {
    #[serde(rename = "datos")]
    data: String,
}

/// La carpeta de datos de la app, o `None` para cancelar.
#[derive(Serialize)]
struct FriendChecksArgs<'to> {
    #[serde(rename = "datos")]
    data: Option<&'to str>,
}

#[derive(Serialize)]
struct FriendNoticeArgs<'to> {
    #[serde(rename = "amigo")]
    friend: &'to str,
    #[serde(rename = "titulo")]
    title: &'to str,
    #[serde(rename = "cuerpo")]
    body: &'to str,
}

#[derive(Deserialize)]
struct TorchReply {
    /// `false`: la cámara no tiene flash.
    #[serde(rename = "encendida")]
    torch_on: bool,
}

#[derive(Deserialize)]
struct NameReply {
    #[serde(rename = "nombre")]
    name: Option<String>,
}

#[derive(Deserialize)]
struct InstallReply {
    /// `false`: Android no deja instalar desde esta app (todavía); se ha
    /// abierto su ajuste.
    #[serde(rename = "lanzado")]
    launched: bool,
}

#[derive(Deserialize)]
struct OpenedFile {
    uri: Option<String>,
}

impl<R: Runtime> AndroidExtra<R> {
    pub(crate) fn create(h: PluginHandle<R>) -> Self {
        Self(h)
    }

    /// Comparte un fichero (en la caché de la app) con otra app.
    pub fn share(&self, path: &Path, kind: &str) -> OpResult<()> {
        let path = path.to_string_lossy();
        self.0
            .run_mobile_plugin("compartir", ShareArgs { path: &path, kind })
    }

    /// Comparte un texto con otra app.
    pub fn share_text(&self, text: &str) -> OpResult<()> {
        self.0
            .run_mobile_plugin("compartirTexto", TextArgs { text })
    }

    /// Sella estos datos (en base64) con la clave del Android Keystore.
    pub fn vault_seal(&self, data: &str) -> OpResult<String> {
        let r: DataArgs = self.0.run_mobile_plugin(
            "cofreSellar",
            DataArgs {
                data: data.to_string(),
            },
        )?;
        Ok(r.data)
    }

    /// Abre lo que selló `cofre_sellar`.
    pub fn vault_open(&self, data: &str) -> OpResult<String> {
        let r: DataArgs = self.0.run_mobile_plugin(
            "cofreAbrir",
            DataArgs {
                data: data.to_string(),
            },
        )?;
        Ok(r.data)
    }

    pub fn keep_screen_on(&self, on: bool) -> OpResult<()> {
        self.0
            .run_mobile_plugin("pantallaEncendida", ToggleArgs { on })
    }

    pub fn fullscreen(&self, on: bool) -> OpResult<()> {
        self.0
            .run_mobile_plugin("pantallaCompleta", ToggleArgs { on })
    }

    pub fn multicast(&self, on: bool) -> OpResult<()> {
        self.0.run_mobile_plugin("multicast", ToggleArgs { on })
    }

    /// Abre el instalador con este APK. `Ok(false)`: falta el permiso de
    /// «instalar apps desconocidas» y se ha abierto el ajuste.
    pub fn install_apk(&self, path: &Path) -> OpResult<bool> {
        let path = path.to_string_lossy();
        let r: InstallReply = self
            .0
            .run_mobile_plugin("instalarApk", PathArgs { path: &path })?;
        Ok(r.launched)
    }

    /// El nombre que da Android a un `content://` (`DISPLAY_NAME`).
    pub fn uri_name(&self, uri: &str) -> OpResult<Option<String>> {
        let r: NameReply = self.0.run_mobile_plugin("nombreDeUri", Uri { uri })?;
        Ok(r.name.filter(|n| !n.is_empty()))
    }

    /// El nombre del dispositivo: el que le puso la persona o su marca y modelo.
    pub fn device_name(&self) -> OpResult<Option<String>> {
        let r: NameReply = self.0.run_mobile_plugin("nombreEquipo", ())?;
        Ok(r.name.filter(|n| !n.is_empty()))
    }

    /// Programa (con la carpeta de datos de la app) o cancela (`None`) la comprobación de
    /// mensajes con la app cerrada (`AvisosAmigos.kt`, WorkManager cada ~15 min).
    pub fn friend_checks(&self, data: Option<&Path>) -> OpResult<()> {
        let data = data.map(|d| d.to_string_lossy());
        self.0.run_mobile_plugin(
            "avisosAmigos",
            FriendChecksArgs {
                data: data.as_deref(),
            },
        )
    }

    /// Un aviso de amigos (icono de Tapete, texto entero; uno por amigo).
    pub fn friend_notification(&self, friend: &str, title: &str, body: &str) -> OpResult<()> {
        self.0.run_mobile_plugin(
            "avisoAmigo",
            FriendNoticeArgs {
                friend,
                title,
                body,
            },
        )
    }

    /// Abre la cámara detrás de la vista web (que se vuelve transparente) y
    /// empieza a mandar fotogramas a Rust por JNI (`Nativo.fotograma`). Pide
    /// el permiso si hace falta: sin él, falla con «sin-permiso».
    pub fn scanner_open(&self) -> OpResult<()> {
        self.0.run_mobile_plugin("escanerAbrir", ())
    }

    /// Cierra la cámara y devuelve el fondo a la vista web.
    pub fn scanner_close(&self) -> OpResult<()> {
        self.0.run_mobile_plugin("escanerCerrar", ())
    }

    /// Enciende o apaga la linterna; `false` si no se pudo (sin flash).
    pub fn scanner_torch(&self, on: bool) -> OpResult<bool> {
        let r: TorchReply = self
            .0
            .run_mobile_plugin("escanerLinterna", ToggleArgs { on })?;
        Ok(r.torch_on)
    }

    /// Avisa de cada fichero que otra app abre con esta (`ACTION_VIEW`),
    /// también del que arrancó la app.
    pub fn on_open(&self, f: impl Fn(String) + Send + Sync + 'static) -> OpResult<()> {
        let handler = Channel::new(move |body| {
            if let InvokeResponseBody::Json(json) = body {
                if let Ok(OpenedFile { uri: Some(u) }) = serde_json::from_str(&json) {
                    f(u);
                }
            }
            Ok(())
        });
        self.0
            .run_mobile_plugin("escucharAbiertos", ListenArgs { handler })
    }
}
