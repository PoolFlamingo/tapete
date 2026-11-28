//! **La sesión de partida**: la partida viva de la app, con su host local.
//!
//! La sesión guarda el registro del motor (`mesa::Registro`), el generador
//! sembrado con entropía del sistema y el canal por el que la pantalla
//! recibe la vista y sus parches (`tauri::ipc::Channel`, en orden). Cada
//! intención se resuelve, se aplica y se apunta en el acto (son
//! milisegundos); la Fase E pone delante el transporte de la red sin tocar
//! esto.

use mesa::action::{Action, Event, Intent};
use mesa::format::{Format, Options, Variants};
use mesa::matches::Match;
use mesa::model::{Game, ImageRef, Team};
use mesa::setup::{initialize, Config, NewPlayer, TableDeck};
use mesa::sparring::Intensity;
use mesa::view::{patch, view, TableView, ViewPatch};
use mesa::{Change, Log, PlayerId, Rejection, Rng, TeamId, UndoMode, Viewer};
use serde::{Deserialize, Serialize};
use tauri::ipc::Channel;
use ts_rs::TS;

use crate::error::{AppError, AppResult, ErrorCode};

/// Un jugador de la partida que se empieza.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TablePlayer {
    pub deck_id: String,
    #[serde(rename = "nombre")]
    pub name: String,
    /// Color CSS.
    pub color: String,
    /// La lista para jugar del deck (su id), si se juega solo una parte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(rename = "lista")]
    pub list: Option<String>,
    /// Su equipo (de los de `ConfigMesa.equipos`), si se juega por equipos.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(rename = "equipo")]
    pub team: Option<TeamId>,
}

/// Lo que elige la pantalla al empezar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TableConfig {
    #[serde(rename = "jugadores")]
    pub players: Vec<TablePlayer>,
    #[serde(rename = "formato")]
    pub format: Format,
    #[serde(rename = "variantes")]
    pub variants: Variants,
    /// `None`: las de fábrica del formato.
    #[serde(rename = "opciones")]
    pub options: Option<Options>,
    #[serde(rename = "intensidad")]
    pub intensity: Intensity,
    /// Los equipos de la partida (Fase G); los de 2HG los monta el motor solo.
    #[serde(default)]
    #[serde(rename = "equipos")]
    pub teams: Vec<Team>,
    /// «Al mejor de» 1, 3 o 5 partidas, con banquillo entre ellas (Fase G);
    /// `None`, una partida suelta.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(rename = "alMejorDe")]
    pub best_of: Option<u8>,
    /// Quién empieza la primera partida (por asiento); `None`, se sortea.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(rename = "primero")]
    pub first: Option<PlayerId>,
    /// Los rivales imaginados de más en solitario, aparte del primero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[serde(rename = "fantasmasExtra")]
    pub extra_ghosts: Option<u8>,
}

/// Lo que llega a la pantalla por el canal de la mesa.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "tipo", rename_all = "camelCase")]
#[ts(export)]
pub enum TableMessage {
    /// La vista entera (al suscribirse, al deshacer, al reiniciar), con el
    /// registro que sigue contando (los últimos `REGISTRO_EN_VISTA`): así la
    /// pantalla deja de enseñar lo deshecho y lo de la partida anterior.
    #[serde(rename = "vista")]
    View {
        #[serde(rename = "vista")]
        view: Box<TableView>,
        #[serde(rename = "registro")]
        log: Vec<Event>,
        /// Viene de empezar otra partida («Otra partida», la siguiente de un
        /// encuentro) y no de deshacer: la pantalla enseña quién empieza.
        #[serde(rename = "nueva")]
        is_new: bool,
    },
    /// Lo que cambió con un evento, y el evento (para el registro).
    #[serde(rename = "parche")]
    Patch {
        #[serde(rename = "parche")]
        patch: Box<ViewPatch>,
        #[serde(rename = "evento")]
        event: Box<Event>,
    },
    /// La partida se ha cerrado.
    #[serde(rename = "cerrada")]
    Closed,
    /// En red: el anfitrión no hizo una intención de esta pantalla (llega
    /// después, no como respuesta de `mesa_accion`).
    #[serde(rename = "rechazo")]
    Rejection {
        #[serde(rename = "motivo")]
        reason: String,
    },
}

/// El papel de la sesión en una partida en red.
pub enum NetSession {
    /// Esta app hace de anfitrión: reparte cada evento a los demás.
    Host(std::sync::Arc<crate::red::host::Host>),
    /// Esta app es un invitado: manda sus intenciones al anfitrión y aplica
    /// los eventos que le llegan.
    Guest(crate::red::guest::Guest),
}

/// Lo que pasó con un evento que llega del anfitrión.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Received {
    Applied,
    /// Ya lo tenía (repetido) o es de una época vieja: se tira.
    Discarded,
    /// Falta alguno antes: hay que pedirlos desde este `seq`.
    Gap(u64),
    /// No encaja con la copia (o la huella no coincide): hay que pedir la
    /// partida entera.
    OutOfSync,
}

impl From<Rejection> for AppError {
    fn from(r: Rejection) -> Self {
        // The screen translates the serialized name, not the Rust identifier.
        let reason = serde_json::to_value(r).ok();
        let reason = reason.as_ref().and_then(|v| v.as_str()).unwrap_or_default();
        AppError::new(ErrorCode::Rejected).with("motivo", reason)
    }
}

/// Cuántos eventos del registro van con la vista entera (los que guarda la
/// pantalla, `MAX_REGISTRO` en `mesa-store.ts`).
const LOG_IN_VIEW: usize = 500;

/// Una semilla de la entropía del sistema.
pub fn seed() -> u64 {
    let mut b = [0u8; 8];
    if getrandom::fill(&mut b).is_err() {
        // Sin entropía (no pasa en la práctica): el reloj.
        return crate::store::ahora_ms() as u64;
    }
    u64::from_le_bytes(b)
}

pub fn now_ms() -> u64 {
    crate::store::ahora_ms().max(0) as u64
}

pub struct Session {
    pub config: TableConfig,
    /// Los decks preparados, para reiniciar con la misma lista.
    pub decks: Vec<TableDeck>,
    pub log: Log,
    random: Rng,
    channel: Option<Channel<TableMessage>>,
    /// Quién mira en esta pantalla.
    pub me: PlayerId,
    /// Eventos desde la última vez que se guardó.
    pub unsaved: u32,
    /// Cuándo se guardó por última vez (ms de reloj), para no dejar
    /// jugadas sin guardar mucho rato aunque sean pocas.
    pub saved_ms: u64,
    /// En red, el papel de esta app; `None`, solitario.
    pub net: Option<NetSession>,
    /// El marcador si se juega al mejor de varias (`mesa/encuentro.rs`).
    pub current_match: Option<Match>,
    /// Si se está viendo la repetición de una partida (`mesa/repeticion.rs`).
    pub replay: Option<super::replay::Replay>,
}

/// La partida del motor para esta configuración.
pub(super) fn game(
    config: &TableConfig,
    decks: &[TableDeck],
    seed: u64,
    first: Option<PlayerId>,
) -> AppResult<Game> {
    if config.players.len() != decks.len() {
        return Err(AppError::new(ErrorCode::InvalidInput));
    }
    let options = config.options.clone().unwrap_or_else(|| {
        Options::factory_default(config.format, &config.variants, config.players.len())
    });
    let cfg = Config {
        extra_ghosts: config.extra_ghosts,
        format: config.format,
        variants: config.variants.clone(),
        options,
        players: config
            .players
            .iter()
            .zip(decks)
            .map(|(j, m)| NewPlayer {
                name: j.name.clone(),
                color: j.color.clone(),
                team: j.team,
                library_zone: m.clone(),
            })
            .collect(),
        teams: config.teams.clone(),
        first,
    };
    let id = format!("{seed:016x}");
    let mut p = initialize(id, cfg, seed, now_ms())?;
    p.sparring.intensity = config.intensity;
    Ok(p)
}

impl Session {
    pub fn create(config: TableConfig, decks: Vec<TableDeck>) -> AppResult<Session> {
        let s = seed();
        let p = game(&config, &decks, s, config.first)?;
        Ok(Session::with_log(
            config,
            decks,
            Log::new_card(p, UndoMode::Unlimited),
        ))
    }

    /// Una sesión con un registro ya hecho (la partida guardada).
    pub fn with_log(config: TableConfig, decks: Vec<TableDeck>, log: Log) -> Session {
        let current_match = config.best_of.and_then(|n| Match::new_card(n).ok());
        Session {
            current_match,
            config,
            decks,
            log,
            random: Rng::new(seed()),
            channel: None,
            me: PlayerId(0),
            unsaved: 0,
            saved_ms: now_ms(),
            net: None,
            replay: None,
        }
    }

    /// La partida en red que empieza el anfitrión (esta app es el jugador 0).
    /// Deshacer, solo la última acción propia y si nadie ha hecho nada después.
    pub fn online(
        config: TableConfig,
        decks: Vec<TableDeck>,
        host: std::sync::Arc<crate::red::host::Host>,
    ) -> AppResult<Session> {
        let p = game(&config, &decks, seed(), config.first)?;
        let mut s = Session::with_log(config, decks, Log::new_card(p, UndoMode::OwnLast));
        s.net = Some(NetSession::Host(host));
        Ok(s)
    }

    /// La partida que recibe un invitado (o el anfitrión nuevo, tras migrar).
    pub fn as_guest(game: Game, me: PlayerId, inv: crate::red::guest::Guest) -> Session {
        let config = TableConfig {
            extra_ghosts: None,
            // De los demás no se sabe el deck; del propio, el que se eligió
            // (para guardarla en su historial).
            players: game
                .players
                .iter()
                .map(|j| {
                    let mine = (j.id == me).then(crate::red::my_deck).flatten();
                    TablePlayer {
                        deck_id: mine.as_ref().map(|d| d.deck_id.clone()).unwrap_or_default(),
                        name: j.name.clone(),
                        color: j.color.clone(),
                        list: mine.and_then(|d| d.list),
                        team: j.team,
                    }
                })
                .collect(),
            format: game.format,
            variants: game.variants.clone(),
            options: Some(game.options.clone()),
            intensity: Intensity::Off,
            teams: game.teams.clone(),
            best_of: None,
            first: None,
        };
        let mut s = Session::with_log(config, Vec::new(), Log::new_card(game, UndoMode::OwnLast));
        s.me = me;
        s.net = Some(NetSession::Guest(inv));
        s
    }

    /// Si la partida se guarda en disco (la del invitado la tiene el anfitrión).
    pub fn savable(&self) -> bool {
        self.replay.is_none() && !matches!(self.net, Some(NetSession::Guest(_)))
    }

    pub fn host(&self) -> Option<&std::sync::Arc<crate::red::host::Host>> {
        match &self.net {
            Some(NetSession::Host(a)) => Some(a),
            _ => None,
        }
    }

    /// La partida de verdad, la de ahora, aunque se esté mirando la
    /// repetición en su sitio. Es la que va a la red, se guarda y decide.
    pub fn game(&self) -> &Game {
        self.log.game()
    }

    /// La partida que se ve: la de ahora o, en una repetición, la del punto
    /// que se está mirando. 🛑 Solo para la pantalla: nada de la red ni de lo
    /// que se guarda sale de aquí (un invitado que vuelve recibiría el pasado).
    pub fn on_screen(&self) -> &Game {
        match &self.replay {
            Some(r) => &r.point,
            None => self.log.game(),
        }
    }

    pub fn viewer(&self) -> Viewer {
        match &self.replay {
            Some(r) => r.as_player.map_or(Viewer::Everything, Viewer::Player),
            None => Viewer::Player(self.me),
        }
    }

    pub fn view(&self) -> TableView {
        view(self.on_screen(), self.viewer())
    }

    pub(super) fn send_message(&self, m: TableMessage) {
        if let Some(c) = &self.channel {
            if let Err(e) = c.send(m) {
                tracing::warn!(error = %e, "no se pudo mandar a la mesa");
            }
        }
    }

    /// La pantalla se suscribe: recibe la vista entera y, desde ahí, los
    /// parches.
    /// La vista entera con el registro vigente.
    pub(super) fn view_message(&self) -> TableMessage {
        let mut in_effect = self.log.in_effect();
        if let Some(r) = &self.replay {
            in_effect.truncate(r.pos as usize);
        }
        let from = in_effect.len().saturating_sub(LOG_IN_VIEW);
        TableMessage::View {
            view: Box::new(self.view()),
            log: in_effect[from..].iter().map(|e| (*e).clone()).collect(),
            is_new: false,
        }
    }

    /// La vista entera tras un `Cambio::Restaurar`: sin nada deshecho, es otra partida.
    fn message_after_restore(&self, undone: Option<u64>) -> TableMessage {
        match self.view_message() {
            TableMessage::View { view, log, .. } => TableMessage::View {
                view,
                log,
                is_new: undone.is_none(),
            },
            other => other,
        }
    }

    /// Se queda con el canal de la pantalla (para pasarlo a otra sesión de
    /// la misma partida: el anfitrión de antes que sigue de invitado, Fase K).
    pub fn take_channel(&mut self) -> Option<Channel<TableMessage>> {
        self.channel.take()
    }

    pub fn subscribe(&mut self, channel: Channel<TableMessage>) {
        self.channel = Some(channel);
        self.send_message(self.view_message());
    }

    pub fn close(&mut self) {
        self.send_message(TableMessage::Closed);
        self.channel = None;
    }

    /// Una acción de la pantalla. `como`: a nombre de otro jugador de esta
    /// sesión local (partida local de varios, Fase G).
    pub fn action(&mut self, action: Action, as_player: Option<PlayerId>) -> AppResult<()> {
        // Mirando la repetición en su sitio, la pantalla solo habla (el chat).
        if self.replay.is_some() && !action.is_communication() {
            return Err(AppError::new(ErrorCode::Rejected).with("motivo", "repeticion"));
        }
        // El invitado no aplica nada: se lo pide al anfitrión (sin predecir,
        // decisión D-E2 del plan) y espera el evento.
        if let Some(NetSession::Guest(inv)) = &mut self.net {
            return inv.send(action);
        }
        // Actuar a nombre de otro solo tiene sentido en una partida local
        // (quien manda el portátil); en red cada uno es quien es.
        if self.net.is_some() && as_player.is_some_and(|c| c != self.me) {
            return Err(AppError::new(ErrorCode::Rejected).with("motivo", "como"));
        }
        let actor = as_player.unwrap_or(self.me);
        self.perform(actor, action, None)
    }

    /// Pasa a mirar (y a jugar) como otro jugador de la partida local: la
    /// vista se vuelve a calcular con lo que ese jugador puede ver, su mano
    /// incluida, y se manda entera. En red no se puede.
    pub fn switch_me(&mut self, player: PlayerId) -> AppResult<()> {
        if self.net.is_some() {
            return Err(AppError::new(ErrorCode::Rejected).with("motivo", "red"));
        }
        if self.game().player(player).is_none() {
            return Err(AppError::new(ErrorCode::Rejected).with("motivo", "no_existe"));
        }
        if player != self.me {
            self.me = player;
            self.send_message(self.view_message());
        }
        Ok(())
    }

    /// Una intención de un jugador remoto (en el anfitrión). `id` es el suyo,
    /// para confirmársela con el evento.
    pub fn remote_action(&mut self, player: PlayerId, id: u64, action: Action) -> AppResult<()> {
        self.perform(player, action, Some((player, id)))
    }

    /// El anfitrión hace algo en nombre de otro jugador: darlo por eliminado
    /// al expulsarlo o quedarse con su mano si se fue durante el mulligan
    /// (G8). Solo vale en el anfitrión de una partida en red.
    pub fn act_for(&mut self, actor: PlayerId, action: Action) -> AppResult<()> {
        if !matches!(self.net, Some(NetSession::Host(_))) {
            return Err(AppError::new(ErrorCode::Rejected).with("motivo", "no_anfitrion"));
        }
        self.perform(actor, action, None)
    }

    fn perform(
        &mut self,
        actor: PlayerId,
        action: Action,
        origin: Option<(PlayerId, u64)>,
    ) -> AppResult<()> {
        // Lo que piden los demás sigue aunque el anfitrión esté mirando la
        // repetición (un «deshacer» de un `Terminar` por error, el chat…): solo
        // su pantalla se queda en el pasado (`accion`).
        // Un anfitrión sin la mayoría de los jugadores no juega (Fase K): los
        // que faltan podrían estar siguiendo la partida con otro.
        if let Some(NetSession::Host(a)) = &self.net {
            if !a.is_active() {
                return Err(AppError::new(ErrorCode::Rejected).with("motivo", "sin_mayoria"));
            }
        }
        // Empezar otra o terminar la de todos lo decide el anfitrión (la barra
        // solo se lo ofrece a él); lo de un invitado no se hace.
        if origin.is_some() && matches!(action, Action::Restart | Action::Finish { .. }) {
            return Err(AppError::new(ErrorCode::Rejected).with("motivo", "SinPermiso"));
        }
        let now = now_ms();
        // El fantasma mira la partida de antes y la de después (solo si está
        // encendido: la copia no sale gratis).
        let before =
            (self.game().sparring.intensity != Intensity::Off).then(|| self.game().clone());
        let new_playmat = match &action {
            Action::ChangePlaymat { playmat } => Some(playmat.clone()),
            _ => None,
        };
        let done = if action == Action::Restart {
            let first = self.first();
            let p = game(&self.config, &self.decks, seed(), first)?;
            self.log.replace(actor, p, now)?
        } else {
            self.log
                .process(&Intent { actor, action }, &mut self.random, now)?
        };
        let reaction = before.and_then(|a| {
            mesa::sparring::react(&a, self.log.game(), &done.event, &mut self.random)
        });
        // El tapete nuevo sigue en «Otra partida» y en la siguiente del
        // encuentro: la partida nueva sale de los mazos.
        if let Some(playmat) = new_playmat {
            if let Some(i) = self.game().players.iter().position(|j| j.id == actor) {
                if let Some(m) = self.decks.get_mut(i) {
                    m.playmat = playmat;
                }
            }
        }
        self.publish(done, origin);
        // La reacción, como un evento más de la mesa justo detrás.
        if let Some(reaction) = reaction {
            let h = self.log.from_table(Change::Sparring { reaction }, now)?;
            self.publish(h, None);
        }
        Ok(())
    }

    /// El tapete que tiene ahora en la partida quien juega aquí.
    pub fn my_playmat(&self) -> Option<&ImageRef> {
        self.game().player(self.me).and_then(|j| j.playmat.as_ref())
    }

    /// En el invitado: un evento del anfitrión, en orden de `seq`.
    pub fn receive(&mut self, ev: Event, fingerprint: Option<&str>) -> Received {
        let last = self.game().seq;
        if ev.seq <= last {
            return Received::Discarded;
        }
        if ev.seq > last + 1 {
            return Received::Gap(last + 1);
        }
        let Ok(touched) = self.log.receive(ev.clone()) else {
            return Received::OutOfSync;
        };
        if fingerprint.is_some_and(|h| h != mesa::fingerprint(self.game())) {
            tracing::warn!(seq = ev.seq, "la partida no coincide con la del anfitrión");
            return Received::OutOfSync;
        }
        self.publish(mesa::log::Done { event: ev, touched }, None);
        Received::Applied
    }

    /// En el invitado: la partida entera (al volver o si se desfasó).
    pub fn receive_game(&mut self, game: Game, me: PlayerId) {
        self.log = Log::new_card(game, UndoMode::OwnLast);
        self.me = me;
        // Una repetición abierta apuntaba al registro de antes: se rehace sobre
        // el nuevo, en su último punto.
        if let Some(r) = self.replay.take() {
            if self.enter_replay(r.from_history).is_ok() {
                return;
            }
        }
        self.send_message(self.view_message());
    }

    /// En el invitado: el anfitrión no hizo la intención `id`.
    pub fn refused(&mut self, id: Option<u64>, reason: String) {
        if let (Some(NetSession::Guest(inv)), Some(id)) = (&mut self.net, id) {
            inv.confirmed(id);
        }
        self.send_message(TableMessage::Rejection { reason });
    }

    /// En el invitado: el evento que confirma la intención `id`.
    pub fn confirmed(&mut self, id: u64) {
        if let Some(NetSession::Guest(inv)) = &mut self.net {
            inv.confirmed(id);
        }
    }

    /// Apunta un evento hecho, se lo manda a la pantalla y, en el anfitrión,
    /// a los demás (`origen`: de qué intención remota viene).
    pub(super) fn publish(&mut self, done: mesa::log::Done, origin: Option<(PlayerId, u64)>) {
        if let Some(NetSession::Host(a)) = &self.net {
            a.distribute(self.log.game(), &done, origin);
        }
        self.unsaved += 1;
        // Al terminar la partida, al historial (H2).
        if matches!(
            &done.event.change,
            Change::Action {
                action: Action::Finish { .. },
                ..
            }
        ) {
            if let Some(n) = super::history::from_session(self) {
                super::history::notify(n);
            }
        }
        // Mientras se repite, la pantalla ve otro momento: lo nuevo espera, pero
        // la línea de tiempo crece con lo que llega.
        if self.replay.is_some() {
            self.refresh_replay();
            return;
        }
        if let Change::Restore { undone, .. } = &done.event.change {
            self.send_message(self.message_after_restore(*undone));
        } else {
            let pa = patch(self.game(), &done.touched, self.viewer());
            self.send_message(TableMessage::Patch {
                patch: Box::new(pa),
                event: Box::new(done.event),
            });
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use mesa::model::{CardInfo, CardOrigin, ImageRef};
    use mesa::setup::{TableCard, TableSection};

    pub fn test_deck() -> TableDeck {
        let card = |i: usize, kind: &str| TableCard {
            deck_card: format!("c{i}"),
            section: TableSection::Deck,
            origin: CardOrigin {
                deck_card: format!("c{i}"),
                name: format!("Carta {i}"),
                faces: vec![ImageRef::Generic],
                back: ImageRef::Generic,
                scryfall_id: None,
                info: CardInfo {
                    kind: Some(kind.into()),
                    is_land: kind.contains("Land"),
                    ..CardInfo::default()
                },
            },
        };
        TableDeck {
            name: "Prueba".into(),
            cards: (0..60)
                .map(|i| card(i, if i % 3 == 0 { "Land" } else { "Creature" }))
                .collect(),
            playmat: None,
            back: ImageRef::Generic,
        }
    }

    pub fn config() -> TableConfig {
        TableConfig {
            extra_ghosts: None,
            players: vec![TablePlayer {
                deck_id: "d".into(),
                name: "Yo".into(),
                color: "#e11d48".into(),
                list: None,
                team: None,
            }],
            format: Format::Constructed,
            variants: Variants::default(),
            options: None,
            intensity: Intensity::Off,
            teams: Vec::new(),
            best_of: None,
            first: None,
        }
    }

    #[test]
    fn fifty_actions_give_same_view_through_patches() {
        let mut s = Session::create(config(), vec![test_deck()]).unwrap();
        s.action(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        // La vista de la pantalla al suscribirse, y los parches que le irían
        // llegando por el canal.
        let mut v = s.view();
        let mut random = Rng::new(5);
        let mut done_count = 0;
        while done_count < 50 {
            let action = match random.below(4) {
                0 => Action::Draw { n: 1 },
                1 => Action::Mill { n: 1 },
                2 => Action::PassTurn,
                _ => Action::Life {
                    player: PlayerId(0),
                    delta: -1,
                },
            };
            let before = s.log.events.len();
            if s.action(action, None).is_ok() {
                done_count += 1;
                let ev = s.log.events[before].clone();
                let mut p = s.log.within(ev.seq - 1).unwrap();
                let t = mesa::apply(&mut p, &ev).unwrap();
                mesa::view::apply_patch(&mut v, &patch(s.game(), &t, s.viewer()));
            }
        }
        assert_eq!(v, s.view());
    }

    /// Con una partida abierta la app está ocupada: la actualización
    /// (`update_install`) devuelve `Busy` y no reinicia a media partida.
    #[test]
    fn app_is_busy_with_a_game() {
        let dir = tempfile::tempdir().unwrap();
        let st = crate::state::AppState::open(crate::state::Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        assert!(!st.ocupado());
        *st.mesa.lock().unwrap() = Some(Session::create(config(), vec![test_deck()]).unwrap());
        assert!(st.ocupado());
    }

    #[test]
    fn a_rejection_arrives_as_error_with_reason() {
        let mut s = Session::create(config(), vec![test_deck()]).unwrap();
        let e = s.action(Action::PassTurn, None).unwrap_err();
        assert_eq!(e.code, ErrorCode::Rejected);
        assert_eq!(e.params["motivo"], "NoSePuede");
    }

    /// Con «Despiadado», jugar criaturas en la ronda 6 acaba trayendo una
    /// reacción; «Resolverla» quita la carta y deshacer la devuelve.
    #[test]
    fn ghost_reacts_and_undo_restores_everything() {
        use mesa::action::{Destination, DestinationZone, Position};
        use mesa::model::{Pos, Zone, ZoneRef};
        use mesa::sparring::{Decision, ReactionKind};
        let mut c = config();
        c.intensity = Intensity::Ruthless;
        let mut s = Session::create(c, vec![test_deck()]).unwrap();
        s.random = Rng::new(42);
        s.action(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        for _ in 0..5 {
            s.action(Action::PassTurn, None).unwrap();
        }
        assert_eq!(s.game().turn.round, 6);
        let me = s.me;
        let battlefield = ZoneRef::from(me, Zone::Battlefield);
        let library = ZoneRef::from(me, Zone::Library);
        for _ in 0..30 {
            // Una criatura de la biblioteca, directa al campo.
            let Some(id) = s
                .game()
                .zone(&library)
                .iter()
                .copied()
                .find(|c| s.game().cards[c].origin.info.kind.as_deref() == Some("Creature"))
            else {
                break;
            };
            s.action(
                Action::Move {
                    cards: vec![id],
                    to: Destination {
                        zone: DestinationZone::Owned(Zone::Battlefield),
                        player: Some(me),
                        position: Position::OnBattlefield(Pos::is_new(5_000, 5_000)),
                    },
                    how: None,
                },
                None,
            )
            .unwrap();
            let Some(r) = s.game().sparring.reactions.last().cloned() else {
                continue;
            };
            // Llegó como evento de la mesa, justo detrás.
            let last = s.log.events.last().unwrap();
            assert_eq!(last.actor, mesa::action::Actor::Table);
            assert_eq!(last.seq, r.reaction.id);
            let before = s.game().clone();
            let choice = (r.reaction.kind == ReactionKind::Sacrifice).then_some(id);
            s.action(
                Action::DecideSparring {
                    reaction: r.reaction.id,
                    decision: Decision::Accept,
                    choice,
                },
                None,
            )
            .unwrap();
            let removed = r.reaction.target.first().copied().unwrap_or(id);
            if r.reaction.kind != ReactionKind::Wipe {
                assert!(!s.game().zone(&battlefield).contains(&removed));
            }
            // Deshacer la decisión lo devuelve todo.
            s.action(Action::Undo { until: None }, None).unwrap();
            assert_eq!(s.game().cards, before.cards);
            assert_eq!(s.game().zones, before.zones);
            return;
        }
        panic!("el fantasma no reaccionó");
    }

    /// Dos jugadores en el mismo equipo (partida local de la Fase G).
    fn local_two_players() -> Session {
        let mut c = config();
        c.players.push(TablePlayer {
            deck_id: "d2".into(),
            name: "Rival".into(),
            color: "#2563eb".into(),
            list: None,
            team: None,
        });
        Session::create(c, vec![test_deck(), test_deck()]).unwrap()
    }

    fn visible_hand(s: &Session, from: u8) -> Option<Vec<mesa::CardId>> {
        let z = mesa::model::ZoneRef::from(PlayerId(from), mesa::model::Zone::Hand);
        s.view()
            .zones
            .into_iter()
            .find(|v| v.zone == z)
            .and_then(|v| v.cards)
    }

    #[test]
    fn local_view_as_other_shows_their_hand_only() {
        let mut s = local_two_players();
        assert!(visible_hand(&s, 0).is_some_and(|m| m.len() == 7));
        assert!(visible_hand(&s, 1).is_none());
        s.switch_me(PlayerId(1)).unwrap();
        assert_eq!(s.view().me, Some(PlayerId(1)));
        assert!(visible_hand(&s, 1).is_some_and(|m| m.len() == 7));
        assert!(visible_hand(&s, 0).is_none());
        // Un jugador que no existe no cambia nada.
        assert!(s.switch_me(PlayerId(7)).is_err());
        assert_eq!(s.me, PlayerId(1));
        // Y las acciones salen a nombre del que mira.
        s.action(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        assert!(s
            .game()
            .mulligan
            .as_ref()
            .is_some_and(|m| m.decided == vec![PlayerId(1)]));
    }

    #[test]
    fn online_cannot_view_or_act_as_another() {
        let mut s = local_two_players();
        s.net = Some(NetSession::Host(crate::red::host::Host::create(
            "A".into(),
            "s".into(),
        )));
        let e = s.switch_me(PlayerId(1)).unwrap_err();
        assert_eq!(e.code, ErrorCode::Rejected);
        let e = s
            .action(Action::KeepHand { to_bottom: vec![] }, Some(PlayerId(1)))
            .unwrap_err();
        assert_eq!(e.code, ErrorCode::Rejected);
    }

    #[test]
    fn restart_begins_again_with_same_list() {
        let mut s = Session::create(config(), vec![test_deck()]).unwrap();
        s.action(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        s.action(Action::Restart, None).unwrap();
        assert!(s.game().mulligan.is_some());
        assert_eq!(s.game().cards.len(), 60);
    }

    #[test]
    fn screen_tells_new_game_from_undo() {
        use std::sync::{Arc, Mutex};
        use tauri::ipc::{Channel, InvokeResponseBody};
        let new_flags: Arc<Mutex<Vec<bool>>> = Arc::default();
        let record = new_flags.clone();
        let channel = Channel::new(move |body| {
            if let InvokeResponseBody::Json(text) = body {
                let m: serde_json::Value = serde_json::from_str(&text).unwrap();
                if m["tipo"] == "vista" {
                    record.lock().unwrap().push(m["nueva"].as_bool().unwrap());
                }
            }
            Ok(())
        });
        let mut s = local_two_players();
        s.subscribe(channel);
        s.action(Action::Mulligan, None).unwrap();
        s.action(Action::Undo { until: None }, None).unwrap();
        s.action(Action::Restart, None).unwrap();
        // Suscribirse, deshacer (aunque vuelva a dejarla sin empezar) y otra partida.
        assert_eq!(*new_flags.lock().unwrap(), vec![false, false, true]);
    }

    #[test]
    fn chosen_player_starts_and_restart_keeps_it() {
        let mut s = local_two_players();
        s.config.first = Some(PlayerId(1));
        s.action(Action::Restart, None).unwrap();
        assert_eq!(s.game().turn.first, PlayerId(1));
        assert_eq!(s.game().turn.active, PlayerId(1));
        // Una sesión nueva con la elección hecha empieza igual.
        let mut c = config();
        c.players.push(s.config.players[1].clone());
        c.first = Some(PlayerId(1));
        let n = Session::create(c, vec![test_deck(), test_deck()]).unwrap();
        assert_eq!(n.game().turn.first, PlayerId(1));
    }
}
