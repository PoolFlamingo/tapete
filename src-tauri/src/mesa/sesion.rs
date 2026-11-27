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
pub struct JugadorMesa {
    pub deck_id: String,
    pub nombre: String,
    /// Color CSS.
    pub color: String,
    /// La lista para jugar del deck (su id), si se juega solo una parte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub lista: Option<String>,
    /// Su equipo (de los de `ConfigMesa.equipos`), si se juega por equipos.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub equipo: Option<TeamId>,
}

/// Lo que elige la pantalla al empezar.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ConfigMesa {
    pub jugadores: Vec<JugadorMesa>,
    pub formato: Format,
    pub variantes: Variants,
    /// `None`: las de fábrica del formato.
    pub opciones: Option<Options>,
    pub intensidad: Intensity,
    /// Los equipos de la partida (Fase G); los de 2HG los monta el motor solo.
    #[serde(default)]
    pub equipos: Vec<Team>,
    /// «Al mejor de» 1, 3 o 5 partidas, con banquillo entre ellas (Fase G);
    /// `None`, una partida suelta.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub al_mejor_de: Option<u8>,
    /// Quién empieza la primera partida (por asiento); `None`, se sortea.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub primero: Option<PlayerId>,
    /// Los rivales imaginados de más en solitario, aparte del primero.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fantasmas_extra: Option<u8>,
}

/// Lo que llega a la pantalla por el canal de la mesa.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(tag = "tipo", rename_all = "camelCase")]
#[ts(export)]
pub enum MensajeMesa {
    /// La vista entera (al suscribirse, al deshacer, al reiniciar), con el
    /// registro que sigue contando (los últimos `REGISTRO_EN_VISTA`): así la
    /// pantalla deja de enseñar lo deshecho y lo de la partida anterior.
    Vista {
        vista: Box<TableView>,
        registro: Vec<Event>,
        /// Viene de empezar otra partida («Otra partida», la siguiente de un
        /// encuentro) y no de deshacer: la pantalla enseña quién empieza.
        nueva: bool,
    },
    /// Lo que cambió con un evento, y el evento (para el registro).
    Parche {
        parche: Box<ViewPatch>,
        evento: Box<Event>,
    },
    /// La partida se ha cerrado.
    Cerrada,
    /// En red: el anfitrión no hizo una intención de esta pantalla (llega
    /// después, no como respuesta de `mesa_accion`).
    Rechazo { motivo: String },
}

/// El papel de la sesión en una partida en red.
pub enum RedSesion {
    /// Esta app hace de anfitrión: reparte cada evento a los demás.
    Anfitrion(std::sync::Arc<crate::red::anfitrion::Anfitrion>),
    /// Esta app es un invitado: manda sus intenciones al anfitrión y aplica
    /// los eventos que le llegan.
    Invitado(crate::red::invitado::Invitado),
}

/// Lo que pasó con un evento que llega del anfitrión.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recibido {
    Aplicado,
    /// Ya lo tenía (repetido) o es de una época vieja: se tira.
    Tirado,
    /// Falta alguno antes: hay que pedirlos desde este `seq`.
    Hueco(u64),
    /// No encaja con la copia (o la huella no coincide): hay que pedir la
    /// partida entera.
    Desfase,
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
const REGISTRO_EN_VISTA: usize = 500;

/// Una semilla de la entropía del sistema.
pub fn semilla() -> u64 {
    let mut b = [0u8; 8];
    if getrandom::fill(&mut b).is_err() {
        // Sin entropía (no pasa en la práctica): el reloj.
        return crate::store::ahora_ms() as u64;
    }
    u64::from_le_bytes(b)
}

pub fn ahora_ms() -> u64 {
    crate::store::ahora_ms().max(0) as u64
}

pub struct Sesion {
    pub config: ConfigMesa,
    /// Los decks preparados, para reiniciar con la misma lista.
    pub mazos: Vec<TableDeck>,
    pub registro: Log,
    azar: Rng,
    canal: Option<Channel<MensajeMesa>>,
    /// Quién mira en esta pantalla.
    pub yo: PlayerId,
    /// Eventos desde la última vez que se guardó.
    pub sin_guardar: u32,
    /// Cuándo se guardó por última vez (ms de reloj), para no dejar
    /// jugadas sin guardar mucho rato aunque sean pocas.
    pub guardada_ms: u64,
    /// En red, el papel de esta app; `None`, solitario.
    pub red: Option<RedSesion>,
    /// El marcador si se juega al mejor de varias (`mesa/encuentro.rs`).
    pub encuentro: Option<Match>,
    /// Si se está viendo la repetición de una partida (`mesa/repeticion.rs`).
    pub repeticion: Option<super::repeticion::Repeticion>,
}

/// La partida del motor para esta configuración.
pub(super) fn partida(
    config: &ConfigMesa,
    mazos: &[TableDeck],
    semilla: u64,
    primero: Option<PlayerId>,
) -> AppResult<Game> {
    if config.jugadores.len() != mazos.len() {
        return Err(AppError::new(ErrorCode::InvalidInput));
    }
    let opciones = config.opciones.clone().unwrap_or_else(|| {
        Options::factory_default(config.formato, &config.variantes, config.jugadores.len())
    });
    let cfg = Config {
        extra_ghosts: config.fantasmas_extra,
        format: config.formato,
        variants: config.variantes.clone(),
        options: opciones,
        players: config
            .jugadores
            .iter()
            .zip(mazos)
            .map(|(j, m)| NewPlayer {
                name: j.nombre.clone(),
                color: j.color.clone(),
                team: j.equipo,
                library_zone: m.clone(),
            })
            .collect(),
        teams: config.equipos.clone(),
        first: primero,
    };
    let id = format!("{semilla:016x}");
    let mut p = initialize(id, cfg, semilla, ahora_ms())?;
    p.sparring.intensity = config.intensidad;
    Ok(p)
}

impl Sesion {
    pub fn nueva(config: ConfigMesa, mazos: Vec<TableDeck>) -> AppResult<Sesion> {
        let s = semilla();
        let p = partida(&config, &mazos, s, config.primero)?;
        Ok(Sesion::con_registro(
            config,
            mazos,
            Log::new_card(p, UndoMode::Unlimited),
        ))
    }

    /// Una sesión con un registro ya hecho (la partida guardada).
    pub fn con_registro(config: ConfigMesa, mazos: Vec<TableDeck>, registro: Log) -> Sesion {
        let encuentro = config.al_mejor_de.and_then(|n| Match::new_card(n).ok());
        Sesion {
            encuentro,
            config,
            mazos,
            registro,
            azar: Rng::new(semilla()),
            canal: None,
            yo: PlayerId(0),
            sin_guardar: 0,
            guardada_ms: ahora_ms(),
            red: None,
            repeticion: None,
        }
    }

    /// La partida en red que empieza el anfitrión (esta app es el jugador 0).
    /// Deshacer, solo la última acción propia y si nadie ha hecho nada después.
    pub fn en_red(
        config: ConfigMesa,
        mazos: Vec<TableDeck>,
        anfitrion: std::sync::Arc<crate::red::anfitrion::Anfitrion>,
    ) -> AppResult<Sesion> {
        let p = partida(&config, &mazos, semilla(), config.primero)?;
        let mut s = Sesion::con_registro(config, mazos, Log::new_card(p, UndoMode::OwnLast));
        s.red = Some(RedSesion::Anfitrion(anfitrion));
        Ok(s)
    }

    /// La partida que recibe un invitado (o el anfitrión nuevo, tras migrar).
    pub fn invitada(partida: Game, yo: PlayerId, inv: crate::red::invitado::Invitado) -> Sesion {
        let config = ConfigMesa {
            fantasmas_extra: None,
            // De los demás no se sabe el deck; del propio, el que se eligió
            // (para guardarla en su historial).
            jugadores: partida
                .players
                .iter()
                .map(|j| {
                    let mio = (j.id == yo).then(crate::red::mi_deck).flatten();
                    JugadorMesa {
                        deck_id: mio.as_ref().map(|d| d.deck_id.clone()).unwrap_or_default(),
                        nombre: j.name.clone(),
                        color: j.color.clone(),
                        lista: mio.and_then(|d| d.lista),
                        equipo: j.team,
                    }
                })
                .collect(),
            formato: partida.format,
            variantes: partida.variants.clone(),
            opciones: Some(partida.options.clone()),
            intensidad: Intensity::Off,
            equipos: partida.teams.clone(),
            al_mejor_de: None,
            primero: None,
        };
        let mut s = Sesion::con_registro(
            config,
            Vec::new(),
            Log::new_card(partida, UndoMode::OwnLast),
        );
        s.yo = yo;
        s.red = Some(RedSesion::Invitado(inv));
        s
    }

    /// Si la partida se guarda en disco (la del invitado la tiene el anfitrión).
    pub fn guardable(&self) -> bool {
        self.repeticion.is_none() && !matches!(self.red, Some(RedSesion::Invitado(_)))
    }

    pub fn anfitrion(&self) -> Option<&std::sync::Arc<crate::red::anfitrion::Anfitrion>> {
        match &self.red {
            Some(RedSesion::Anfitrion(a)) => Some(a),
            _ => None,
        }
    }

    /// La partida de verdad, la de ahora, aunque se esté mirando la
    /// repetición en su sitio. Es la que va a la red, se guarda y decide.
    pub fn partida(&self) -> &Game {
        self.registro.game()
    }

    /// La partida que se ve: la de ahora o, en una repetición, la del punto
    /// que se está mirando. 🛑 Solo para la pantalla: nada de la red ni de lo
    /// que se guarda sale de aquí (un invitado que vuelve recibiría el pasado).
    pub fn en_pantalla(&self) -> &Game {
        match &self.repeticion {
            Some(r) => &r.punto,
            None => self.registro.game(),
        }
    }

    pub fn mirador(&self) -> Viewer {
        match &self.repeticion {
            Some(r) => r.como.map_or(Viewer::Everything, Viewer::Player),
            None => Viewer::Player(self.yo),
        }
    }

    pub fn vista(&self) -> TableView {
        view(self.en_pantalla(), self.mirador())
    }

    pub(super) fn mandar(&self, m: MensajeMesa) {
        if let Some(c) = &self.canal {
            if let Err(e) = c.send(m) {
                tracing::warn!(error = %e, "no se pudo mandar a la mesa");
            }
        }
    }

    /// La pantalla se suscribe: recibe la vista entera y, desde ahí, los
    /// parches.
    /// La vista entera con el registro vigente.
    pub(super) fn mensaje_vista(&self) -> MensajeMesa {
        let mut vigentes = self.registro.in_effect();
        if let Some(r) = &self.repeticion {
            vigentes.truncate(r.pos as usize);
        }
        let desde = vigentes.len().saturating_sub(REGISTRO_EN_VISTA);
        MensajeMesa::Vista {
            vista: Box::new(self.vista()),
            registro: vigentes[desde..].iter().map(|e| (*e).clone()).collect(),
            nueva: false,
        }
    }

    /// La vista entera tras un `Cambio::Restaurar`: sin nada deshecho, es otra partida.
    fn mensaje_tras_restaurar(&self, deshecho: Option<u64>) -> MensajeMesa {
        match self.mensaje_vista() {
            MensajeMesa::Vista {
                vista, registro, ..
            } => MensajeMesa::Vista {
                vista,
                registro,
                nueva: deshecho.is_none(),
            },
            otro => otro,
        }
    }

    /// Se queda con el canal de la pantalla (para pasarlo a otra sesión de
    /// la misma partida: el anfitrión de antes que sigue de invitado, Fase K).
    pub fn tomar_canal(&mut self) -> Option<Channel<MensajeMesa>> {
        self.canal.take()
    }

    pub fn suscribir(&mut self, canal: Channel<MensajeMesa>) {
        self.canal = Some(canal);
        self.mandar(self.mensaje_vista());
    }

    pub fn cerrar(&mut self) {
        self.mandar(MensajeMesa::Cerrada);
        self.canal = None;
    }

    /// Una acción de la pantalla. `como`: a nombre de otro jugador de esta
    /// sesión local (partida local de varios, Fase G).
    pub fn accion(&mut self, accion: Action, como: Option<PlayerId>) -> AppResult<()> {
        // Mirando la repetición en su sitio, la pantalla solo habla (el chat).
        if self.repeticion.is_some() && !accion.is_communication() {
            return Err(AppError::new(ErrorCode::Rejected).with("motivo", "repeticion"));
        }
        // El invitado no aplica nada: se lo pide al anfitrión (sin predecir,
        // decisión D-E2 del plan) y espera el evento.
        if let Some(RedSesion::Invitado(inv)) = &mut self.red {
            return inv.enviar(accion);
        }
        // Actuar a nombre de otro solo tiene sentido en una partida local
        // (quien manda el portátil); en red cada uno es quien es.
        if self.red.is_some() && como.is_some_and(|c| c != self.yo) {
            return Err(AppError::new(ErrorCode::Rejected).with("motivo", "como"));
        }
        let actor = como.unwrap_or(self.yo);
        self.hacer(actor, accion, None)
    }

    /// Pasa a mirar (y a jugar) como otro jugador de la partida local: la
    /// vista se vuelve a calcular con lo que ese jugador puede ver, su mano
    /// incluida, y se manda entera. En red no se puede.
    pub fn cambiar_yo(&mut self, jugador: PlayerId) -> AppResult<()> {
        if self.red.is_some() {
            return Err(AppError::new(ErrorCode::Rejected).with("motivo", "red"));
        }
        if self.partida().player(jugador).is_none() {
            return Err(AppError::new(ErrorCode::Rejected).with("motivo", "no_existe"));
        }
        if jugador != self.yo {
            self.yo = jugador;
            self.mandar(self.mensaje_vista());
        }
        Ok(())
    }

    /// Una intención de un jugador remoto (en el anfitrión). `id` es el suyo,
    /// para confirmársela con el evento.
    pub fn accion_remota(&mut self, jugador: PlayerId, id: u64, accion: Action) -> AppResult<()> {
        self.hacer(jugador, accion, Some((jugador, id)))
    }

    /// El anfitrión hace algo en nombre de otro jugador: darlo por eliminado
    /// al expulsarlo o quedarse con su mano si se fue durante el mulligan
    /// (G8). Solo vale en el anfitrión de una partida en red.
    pub fn suplir(&mut self, actor: PlayerId, accion: Action) -> AppResult<()> {
        if !matches!(self.red, Some(RedSesion::Anfitrion(_))) {
            return Err(AppError::new(ErrorCode::Rejected).with("motivo", "no_anfitrion"));
        }
        self.hacer(actor, accion, None)
    }

    fn hacer(
        &mut self,
        actor: PlayerId,
        accion: Action,
        origen: Option<(PlayerId, u64)>,
    ) -> AppResult<()> {
        // Lo que piden los demás sigue aunque el anfitrión esté mirando la
        // repetición (un «deshacer» de un `Terminar` por error, el chat…): solo
        // su pantalla se queda en el pasado (`accion`).
        // Un anfitrión sin la mayoría de los jugadores no juega (Fase K): los
        // que faltan podrían estar siguiendo la partida con otro.
        if let Some(RedSesion::Anfitrion(a)) = &self.red {
            if !a.activo() {
                return Err(AppError::new(ErrorCode::Rejected).with("motivo", "sin_mayoria"));
            }
        }
        // Empezar otra o terminar la de todos lo decide el anfitrión (la barra
        // solo se lo ofrece a él); lo de un invitado no se hace.
        if origen.is_some() && matches!(accion, Action::Restart | Action::Finish { .. }) {
            return Err(AppError::new(ErrorCode::Rejected).with("motivo", "SinPermiso"));
        }
        let ahora = ahora_ms();
        // El fantasma mira la partida de antes y la de después (solo si está
        // encendido: la copia no sale gratis).
        let antes =
            (self.partida().sparring.intensity != Intensity::Off).then(|| self.partida().clone());
        let tapete_nuevo = match &accion {
            Action::ChangePlaymat { playmat: tapete } => Some(tapete.clone()),
            _ => None,
        };
        let hecho = if accion == Action::Restart {
            let primero = self.primero();
            let p = partida(&self.config, &self.mazos, semilla(), primero)?;
            self.registro.replace(actor, p, ahora)?
        } else {
            self.registro.process(
                &Intent {
                    actor,
                    action: accion,
                },
                &mut self.azar,
                ahora,
            )?
        };
        let reaccion = antes.and_then(|a| {
            mesa::sparring::react(&a, self.registro.game(), &hecho.event, &mut self.azar)
        });
        // El tapete nuevo sigue en «Otra partida» y en la siguiente del
        // encuentro: la partida nueva sale de los mazos.
        if let Some(tapete) = tapete_nuevo {
            if let Some(i) = self.partida().players.iter().position(|j| j.id == actor) {
                if let Some(m) = self.mazos.get_mut(i) {
                    m.playmat = tapete;
                }
            }
        }
        self.publicar(hecho, origen);
        // La reacción, como un evento más de la mesa justo detrás.
        if let Some(reaccion) = reaccion {
            let h = self
                .registro
                .from_table(Change::Sparring { reaction: reaccion }, ahora)?;
            self.publicar(h, None);
        }
        Ok(())
    }

    /// El tapete que tiene ahora en la partida quien juega aquí.
    pub fn mi_tapete(&self) -> Option<&ImageRef> {
        self.partida()
            .player(self.yo)
            .and_then(|j| j.playmat.as_ref())
    }

    /// En el invitado: un evento del anfitrión, en orden de `seq`.
    pub fn recibir(&mut self, ev: Event, huella: Option<&str>) -> Recibido {
        let ultimo = self.partida().seq;
        if ev.seq <= ultimo {
            return Recibido::Tirado;
        }
        if ev.seq > ultimo + 1 {
            return Recibido::Hueco(ultimo + 1);
        }
        let Ok(tocado) = self.registro.receive(ev.clone()) else {
            return Recibido::Desfase;
        };
        if huella.is_some_and(|h| h != mesa::fingerprint(self.partida())) {
            tracing::warn!(seq = ev.seq, "la partida no coincide con la del anfitrión");
            return Recibido::Desfase;
        }
        self.publicar(
            mesa::log::Done {
                event: ev,
                touched: tocado,
            },
            None,
        );
        Recibido::Aplicado
    }

    /// En el invitado: la partida entera (al volver o si se desfasó).
    pub fn recibir_partida(&mut self, partida: Game, yo: PlayerId) {
        self.registro = Log::new_card(partida, UndoMode::OwnLast);
        self.yo = yo;
        // Una repetición abierta apuntaba al registro de antes: se rehace sobre
        // el nuevo, en su último punto.
        if let Some(r) = self.repeticion.take() {
            if self.entrar_repeticion(r.desde_historial).is_ok() {
                return;
            }
        }
        self.mandar(self.mensaje_vista());
    }

    /// En el invitado: el anfitrión no hizo la intención `id`.
    pub fn rechazada(&mut self, id: Option<u64>, motivo: String) {
        if let (Some(RedSesion::Invitado(inv)), Some(id)) = (&mut self.red, id) {
            inv.confirmada(id);
        }
        self.mandar(MensajeMesa::Rechazo { motivo });
    }

    /// En el invitado: el evento que confirma la intención `id`.
    pub fn confirmada(&mut self, id: u64) {
        if let Some(RedSesion::Invitado(inv)) = &mut self.red {
            inv.confirmada(id);
        }
    }

    /// Apunta un evento hecho, se lo manda a la pantalla y, en el anfitrión,
    /// a los demás (`origen`: de qué intención remota viene).
    pub(super) fn publicar(&mut self, hecho: mesa::log::Done, origen: Option<(PlayerId, u64)>) {
        if let Some(RedSesion::Anfitrion(a)) = &self.red {
            a.difundir(self.registro.game(), &hecho, origen);
        }
        self.sin_guardar += 1;
        // Al terminar la partida, al historial (H2).
        if matches!(
            &hecho.event.change,
            Change::Action {
                action: Action::Finish { .. },
                ..
            }
        ) {
            if let Some(n) = super::historial::de_sesion(self) {
                super::historial::avisar(n);
            }
        }
        // Mientras se repite, la pantalla ve otro momento: lo nuevo espera, pero
        // la línea de tiempo crece con lo que llega.
        if self.repeticion.is_some() {
            self.repeticion_al_dia();
            return;
        }
        if let Change::Restore {
            undone: deshecho, ..
        } = &hecho.event.change
        {
            self.mandar(self.mensaje_tras_restaurar(*deshecho));
        } else {
            let pa = patch(self.partida(), &hecho.touched, self.mirador());
            self.mandar(MensajeMesa::Parche {
                parche: Box::new(pa),
                evento: Box::new(hecho.event),
            });
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use mesa::model::{CardInfo, CardOrigin, ImageRef};
    use mesa::setup::{TableCard, TableSection};

    pub fn mazo() -> TableDeck {
        let carta = |i: usize, tipo: &str| TableCard {
            deck_card: format!("c{i}"),
            section: TableSection::Deck,
            origin: CardOrigin {
                deck_card: format!("c{i}"),
                name: format!("Carta {i}"),
                faces: vec![ImageRef::Generic],
                back: ImageRef::Generic,
                scryfall_id: None,
                info: CardInfo {
                    kind: Some(tipo.into()),
                    is_land: tipo.contains("Land"),
                    ..CardInfo::default()
                },
            },
        };
        TableDeck {
            name: "Prueba".into(),
            cards: (0..60)
                .map(|i| carta(i, if i % 3 == 0 { "Land" } else { "Creature" }))
                .collect(),
            playmat: None,
            back: ImageRef::Generic,
        }
    }

    pub fn config() -> ConfigMesa {
        ConfigMesa {
            fantasmas_extra: None,
            jugadores: vec![JugadorMesa {
                deck_id: "d".into(),
                nombre: "Yo".into(),
                color: "#e11d48".into(),
                lista: None,
                equipo: None,
            }],
            formato: Format::Constructed,
            variantes: Variants::default(),
            opciones: None,
            intensidad: Intensity::Off,
            equipos: Vec::new(),
            al_mejor_de: None,
            primero: None,
        }
    }

    #[test]
    fn cincuenta_acciones_dan_la_misma_vista_por_parches() {
        let mut s = Sesion::nueva(config(), vec![mazo()]).unwrap();
        s.accion(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        // La vista de la pantalla al suscribirse, y los parches que le irían
        // llegando por el canal.
        let mut v = s.vista();
        let mut azar = Rng::new(5);
        let mut hechas = 0;
        while hechas < 50 {
            let accion = match azar.below(4) {
                0 => Action::Draw { n: 1 },
                1 => Action::Mill { n: 1 },
                2 => Action::PassTurn,
                _ => Action::Life {
                    player: PlayerId(0),
                    delta: -1,
                },
            };
            let antes = s.registro.events.len();
            if s.accion(accion, None).is_ok() {
                hechas += 1;
                let ev = s.registro.events[antes].clone();
                let mut p = s.registro.within(ev.seq - 1).unwrap();
                let t = mesa::apply(&mut p, &ev).unwrap();
                mesa::view::apply_patch(&mut v, &patch(s.partida(), &t, s.mirador()));
            }
        }
        assert_eq!(v, s.vista());
    }

    /// Con una partida abierta la app está ocupada: la actualización
    /// (`update_install`) devuelve `Busy` y no reinicia a media partida.
    #[test]
    fn con_partida_la_app_esta_ocupada() {
        let dir = tempfile::tempdir().unwrap();
        let st = crate::state::AppState::open(crate::state::Paths {
            data: dir.path().join("data"),
            cache: dir.path().join("cache"),
        })
        .unwrap();
        assert!(!st.ocupado());
        *st.mesa.lock().unwrap() = Some(Sesion::nueva(config(), vec![mazo()]).unwrap());
        assert!(st.ocupado());
    }

    #[test]
    fn un_rechazo_llega_como_error_con_su_motivo() {
        let mut s = Sesion::nueva(config(), vec![mazo()]).unwrap();
        let e = s.accion(Action::PassTurn, None).unwrap_err();
        assert_eq!(e.code, ErrorCode::Rejected);
        assert_eq!(e.params["motivo"], "NoSePuede");
    }

    /// Con «Despiadado», jugar criaturas en la ronda 6 acaba trayendo una
    /// reacción; «Resolverla» quita la carta y deshacer la devuelve.
    #[test]
    fn el_fantasma_reacciona_y_deshacer_lo_devuelve_todo() {
        use mesa::action::{Destination, DestinationZone, Position};
        use mesa::model::{Pos, Zone, ZoneRef};
        use mesa::sparring::{Decision, ReactionKind};
        let mut c = config();
        c.intensidad = Intensity::Ruthless;
        let mut s = Sesion::nueva(c, vec![mazo()]).unwrap();
        s.azar = Rng::new(42);
        s.accion(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        for _ in 0..5 {
            s.accion(Action::PassTurn, None).unwrap();
        }
        assert_eq!(s.partida().turn.round, 6);
        let yo = s.yo;
        let campo = ZoneRef::from(yo, Zone::Battlefield);
        let biblioteca = ZoneRef::from(yo, Zone::Library);
        for _ in 0..30 {
            // Una criatura de la biblioteca, directa al campo.
            let Some(id) = s
                .partida()
                .zone(&biblioteca)
                .iter()
                .copied()
                .find(|c| s.partida().cards[c].origin.info.kind.as_deref() == Some("Creature"))
            else {
                break;
            };
            s.accion(
                Action::Move {
                    cards: vec![id],
                    to: Destination {
                        zone: DestinationZone::Owned(Zone::Battlefield),
                        player: Some(yo),
                        position: Position::OnBattlefield(Pos::is_new(5_000, 5_000)),
                    },
                    how: None,
                },
                None,
            )
            .unwrap();
            let Some(r) = s.partida().sparring.reactions.last().cloned() else {
                continue;
            };
            // Llegó como evento de la mesa, justo detrás.
            let ultimo = s.registro.events.last().unwrap();
            assert_eq!(ultimo.actor, mesa::action::Actor::Table);
            assert_eq!(ultimo.seq, r.reaction.id);
            let antes = s.partida().clone();
            let eleccion = (r.reaction.kind == ReactionKind::Sacrifice).then_some(id);
            s.accion(
                Action::DecideSparring {
                    reaction: r.reaction.id,
                    decision: Decision::Accept,
                    choice: eleccion,
                },
                None,
            )
            .unwrap();
            let quitada = r.reaction.target.first().copied().unwrap_or(id);
            if r.reaction.kind != ReactionKind::Wipe {
                assert!(!s.partida().zone(&campo).contains(&quitada));
            }
            // Deshacer la decisión lo devuelve todo.
            s.accion(Action::Undo { until: None }, None).unwrap();
            assert_eq!(s.partida().cards, antes.cards);
            assert_eq!(s.partida().zones, antes.zones);
            return;
        }
        panic!("el fantasma no reaccionó");
    }

    /// Dos jugadores en el mismo equipo (partida local de la Fase G).
    fn local_de_dos() -> Sesion {
        let mut c = config();
        c.jugadores.push(JugadorMesa {
            deck_id: "d2".into(),
            nombre: "Rival".into(),
            color: "#2563eb".into(),
            lista: None,
            equipo: None,
        });
        Sesion::nueva(c, vec![mazo(), mazo()]).unwrap()
    }

    fn mano_visible(s: &Sesion, de: u8) -> Option<Vec<mesa::CardId>> {
        let z = mesa::model::ZoneRef::from(PlayerId(de), mesa::model::Zone::Hand);
        s.vista()
            .zones
            .into_iter()
            .find(|v| v.zone == z)
            .and_then(|v| v.cards)
    }

    #[test]
    fn en_local_mirar_como_otro_enseña_su_mano_y_oculta_la_del_anterior() {
        let mut s = local_de_dos();
        assert!(mano_visible(&s, 0).is_some_and(|m| m.len() == 7));
        assert!(mano_visible(&s, 1).is_none());
        s.cambiar_yo(PlayerId(1)).unwrap();
        assert_eq!(s.vista().me, Some(PlayerId(1)));
        assert!(mano_visible(&s, 1).is_some_and(|m| m.len() == 7));
        assert!(mano_visible(&s, 0).is_none());
        // Un jugador que no existe no cambia nada.
        assert!(s.cambiar_yo(PlayerId(7)).is_err());
        assert_eq!(s.yo, PlayerId(1));
        // Y las acciones salen a nombre del que mira.
        s.accion(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        assert!(s
            .partida()
            .mulligan
            .as_ref()
            .is_some_and(|m| m.decided == vec![PlayerId(1)]));
    }

    #[test]
    fn en_red_no_se_puede_mirar_ni_actuar_como_otro() {
        let mut s = local_de_dos();
        s.red = Some(RedSesion::Anfitrion(
            crate::red::anfitrion::Anfitrion::nuevo("A".into(), "s".into()),
        ));
        let e = s.cambiar_yo(PlayerId(1)).unwrap_err();
        assert_eq!(e.code, ErrorCode::Rejected);
        let e = s
            .accion(Action::KeepHand { to_bottom: vec![] }, Some(PlayerId(1)))
            .unwrap_err();
        assert_eq!(e.code, ErrorCode::Rejected);
    }

    #[test]
    fn reiniciar_empieza_otra_con_la_misma_lista() {
        let mut s = Sesion::nueva(config(), vec![mazo()]).unwrap();
        s.accion(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        s.accion(Action::Restart, None).unwrap();
        assert!(s.partida().mulligan.is_some());
        assert_eq!(s.partida().cards.len(), 60);
    }

    #[test]
    fn la_pantalla_distingue_otra_partida_de_deshacer() {
        use std::sync::{Arc, Mutex};
        use tauri::ipc::{Channel, InvokeResponseBody};
        let nuevas: Arc<Mutex<Vec<bool>>> = Arc::default();
        let apuntar = nuevas.clone();
        let canal = Channel::new(move |cuerpo| {
            if let InvokeResponseBody::Json(texto) = cuerpo {
                let m: serde_json::Value = serde_json::from_str(&texto).unwrap();
                if m["tipo"] == "vista" {
                    apuntar.lock().unwrap().push(m["nueva"].as_bool().unwrap());
                }
            }
            Ok(())
        });
        let mut s = local_de_dos();
        s.suscribir(canal);
        s.accion(Action::Mulligan, None).unwrap();
        s.accion(Action::Undo { until: None }, None).unwrap();
        s.accion(Action::Restart, None).unwrap();
        // Suscribirse, deshacer (aunque vuelva a dejarla sin empezar) y otra partida.
        assert_eq!(*nuevas.lock().unwrap(), vec![false, false, true]);
    }

    #[test]
    fn empieza_quien_se_eligio_y_reiniciar_lo_respeta() {
        let mut s = local_de_dos();
        s.config.primero = Some(PlayerId(1));
        s.accion(Action::Restart, None).unwrap();
        assert_eq!(s.partida().turn.first, PlayerId(1));
        assert_eq!(s.partida().turn.active, PlayerId(1));
        // Una sesión nueva con la elección hecha empieza igual.
        let mut c = config();
        c.jugadores.push(s.config.jugadores[1].clone());
        c.primero = Some(PlayerId(1));
        let n = Sesion::nueva(c, vec![mazo(), mazo()]).unwrap();
        assert_eq!(n.partida().turn.first, PlayerId(1));
    }
}
