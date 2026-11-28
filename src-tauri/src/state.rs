//! El estado compartido de la app: base de datos, almacén de imágenes,
//! carpetas y trabajos en marcha.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::error::AppResult;
use crate::jobs::Jobs;
use crate::scryfall::client::Scryfall;
use crate::store::blobs::BlobStore;
use crate::store::db::Db;

/// Las carpetas de la app (las da Tauri según la plataforma).
#[derive(Debug, Clone)]
pub struct Paths {
    /// `app_data_dir`: la biblioteca y las imágenes de los decks.
    pub data: PathBuf,
    /// `app_cache_dir`: derivados que se pueden borrar (miniaturas).
    pub cache: PathBuf,
}

pub struct AppState {
    pub db: Db,
    pub blobs: BlobStore,
    pub paths: Paths,
    pub scryfall: Arc<Scryfall>,
    /// El cliente para las fuentes de fuera (Cockatrice…), con lista cerrada.
    pub external: Arc<crate::sources::ExternalFetcher>,
    pub jobs: Jobs,
    /// Miniaturas de resultados de búsqueda: huella de la URL → URL. Lo rellenan
    /// las búsquedas y lo lee el protocolo de imágenes (ruta `/t/`).
    pub thumbnails: Mutex<HashMap<String, String>>,
    /// Letras, packs y símbolos del editor de cartas.
    pub design: crate::design::resources::DesignResources,
    /// Diseños registrados para la vista previa (`/d/`).
    pub views: Mutex<crate::design::preview::PreviewRegistry>,
    /// Ilustraciones decodificadas para el render de diseños.
    pub images: crate::design::resources::ImageCache,
    /// Detalles de cada deck para la biblioteca, mientras no cambie.
    pub details: crate::library::DetailsCache,
    /// Cuántas miniaturas se procesan a la vez (una por núcleo).
    pub renders: tokio::sync::Semaphore,
    /// La partida de la mesa de juego, si hay una abierta.
    pub table: Mutex<Option<crate::table::session::Session>>,
    /// La identidad y el nodo de la partida en red.
    pub net: crate::net::Net,
    /// Lo que ve esta app si mira una partida en red como espectador.
    pub spectator: Mutex<Option<crate::net::spectator::SpectatorView>>,
    /// Pasar decks a otro equipo: lo que hay en marcha (`pasar/`).
    pub pasar: crate::transfer::Transfer,
    /// Amigos y mensajes con el servidor de Tapete (`amigos/`).
    pub amigos: crate::friends::Friends,
    /// Trabajos de resolución/exportación en marcha (la limpieza de imágenes
    /// no corre mientras haya alguno).
    running_jobs: AtomicUsize,
}

impl AppState {
    pub fn open(paths: Paths) -> AppResult<AppState> {
        Self::open_with(paths, None)
    }

    /// Con el `cofre` donde guardar la clave de la identidad (Android).
    pub fn open_with(
        paths: Paths,
        cofre: Option<&dyn crate::net::identity::Vault>,
    ) -> AppResult<AppState> {
        std::fs::create_dir_all(&paths.data)?;
        std::fs::create_dir_all(&paths.cache)?;
        let db = Db::open(&paths.data.join("library.db"))?;
        // Una vez: apuntar las imágenes de los diseños que ya hubiera.
        crate::store::decks::backfill_refs(&db)?;
        let blobs = BlobStore::new(paths.data.join("blobs"));
        let design = crate::design::resources::DesignResources::open(&paths.data);
        let net =
            crate::net::Net::create(crate::net::identity::load_or_create(&paths.data, cofre)?);
        Ok(AppState {
            db,
            blobs,
            paths,
            scryfall: Arc::new(Scryfall::new()?),
            external: Arc::new(crate::sources::ExternalFetcher::new()?),
            jobs: Jobs::default(),
            thumbnails: Mutex::new(HashMap::new()),
            design,
            views: Mutex::new(Default::default()),
            images: Default::default(),
            details: Default::default(),
            renders: tokio::sync::Semaphore::new(
                std::thread::available_parallelism()
                    .map(|n| n.get())
                    .unwrap_or(4),
            ),
            table: Mutex::new(None),
            spectator: Mutex::new(None),
            pasar: Default::default(),
            amigos: Default::default(),
            net,
            running_jobs: AtomicUsize::new(0),
        })
    }

    /// Hay un trabajo en marcha o una partida abierta: ni la limpieza de
    /// imágenes ni la actualización (que reinicia la app) deben correr.
    pub fn is_busy(&self) -> bool {
        self.running_jobs.load(Ordering::SeqCst) > 0 || self.has_game()
    }

    pub fn has_game(&self) -> bool {
        self.table.lock().map(|m| m.is_some()).unwrap_or(false)
    }

    /// Si esta app mira una partida en red como espectador.
    pub fn has_spectator(&self) -> bool {
        self.spectator.lock().map(|m| m.is_some()).unwrap_or(false)
    }

    /// Marca un trabajo en marcha hasta que se suelte el guardián.
    pub fn start_job(&self) -> RunningJob<'_> {
        self.running_jobs.fetch_add(1, Ordering::SeqCst);
        RunningJob { status: self }
    }
}

pub struct RunningJob<'a> {
    status: &'a AppState,
}

impl Drop for RunningJob<'_> {
    fn drop(&mut self) {
        self.status.running_jobs.fetch_sub(1, Ordering::SeqCst);
    }
}
