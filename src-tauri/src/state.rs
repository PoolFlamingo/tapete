//! The shared state of the app: database, image store, folders and jobs in progress.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::error::AppResult;
use crate::jobs::Jobs;
use crate::scryfall::client::Scryfall;
use crate::store::blobs::BlobStore;
use crate::store::db::Db;

/// The app folders (Tauri gives them according to the platform).
#[derive(Debug, Clone)]
pub struct Paths {
    /// `app_data_dir`: the library and the deck images.
    pub data: PathBuf,
    /// `app_cache_dir`: derivatives that can be deleted (thumbnails).
    pub cache: PathBuf,
}

pub struct AppState {
    pub db: Db,
    pub blobs: BlobStore,
    pub paths: Paths,
    pub scryfall: Arc<Scryfall>,
    /// The client for outside sources (Cockatrice…), with a closed list.
    pub external: Arc<crate::sources::ExternalFetcher>,
    pub jobs: Jobs,
    /// Thumbnails of search results: hash of the URL → URL. The searches fill it and the image
    /// protocol reads it (route `/t/`).
    pub thumbnails: Mutex<HashMap<String, String>>,
    /// Fonts, packs and symbols of the card editor.
    pub design: crate::design::resources::DesignResources,
    /// Designs registered for the preview (`/d/`).
    pub views: Mutex<crate::design::preview::PreviewRegistry>,
    /// Decoded art for the design render.
    pub images: crate::design::resources::ImageCache,
    /// Details of each deck for the library, while it does not change.
    pub details: crate::library::DetailsCache,
    /// The prices on another printing asked for in the background (`scryfall::price_queue`).
    pub prices: crate::scryfall::price_queue::PriceQueue,
    /// The combos of the decks asked for in the background (`combos`).
    pub combos: crate::combos::queue::ComboQueue,
    pub usage: crate::usage::Usage,
    /// How many thumbnails are processed at once (one per core).
    pub renders: tokio::sync::Semaphore,
    /// The game of the game table, if one is open.
    pub table: Mutex<Option<crate::table::session::Session>>,
    /// The identity and the node of the online game.
    pub net: crate::net::Net,
    /// What this app sees if it watches an online game as a spectator.
    pub spectator: Mutex<Option<crate::net::spectator::SpectatorView>>,
    /// Transferring decks to another device: what is in progress (`transfer/`).
    pub transfer: crate::transfer::Transfer,
    /// Friends and messages with the Tapete server (`friends/`).
    pub friends: crate::friends::Friends,
    /// Resolution/export jobs in progress (the image cleanup does not run while there is any).
    running_jobs: AtomicUsize,
}

impl AppState {
    pub fn open(paths: Paths) -> AppResult<AppState> {
        Self::open_with(paths, None)
    }

    /// With the `vault` where the identity key is kept (Android).
    pub fn open_with(
        paths: Paths,
        vault: Option<&dyn crate::net::identity::Vault>,
    ) -> AppResult<AppState> {
        std::fs::create_dir_all(&paths.data)?;
        std::fs::create_dir_all(&paths.cache)?;
        // Before anything creates a folder under its new name.
        crate::data_folders::migrate(&paths.data);
        let db = Db::open(&paths.data.join("library.db"))?;
        // Once: record the images of the designs that already existed.
        crate::store::decks::backfill_refs(&db)?;
        let blobs = BlobStore::new(paths.data.join("blobs"));
        let design = crate::design::resources::DesignResources::open(&paths.data);
        let net =
            crate::net::Net::create(crate::net::identity::load_or_create(&paths.data, vault)?);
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
            prices: Default::default(),
            combos: Default::default(),
            usage: Default::default(),
            renders: tokio::sync::Semaphore::new(
                std::thread::available_parallelism()
                    .map(|n| n.get())
                    .unwrap_or(4),
            ),
            table: Mutex::new(None),
            spectator: Mutex::new(None),
            transfer: Default::default(),
            friends: Default::default(),
            net,
            running_jobs: AtomicUsize::new(0),
        })
    }

    /// There is a job in progress or an open game: neither the image cleanup nor the update (which
    /// restarts the app) must run.
    pub fn is_busy(&self) -> bool {
        self.running_jobs.load(Ordering::SeqCst) > 0 || self.has_game()
    }

    pub fn has_game(&self) -> bool {
        self.table.lock().map(|m| m.is_some()).unwrap_or(false)
    }

    /// Whether this app watches an online game as a spectator.
    pub fn has_spectator(&self) -> bool {
        self.spectator.lock().map(|m| m.is_some()).unwrap_or(false)
    }

    /// Marks a job in progress until the guard is dropped.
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
