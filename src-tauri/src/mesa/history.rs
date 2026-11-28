//! **El historial al terminar una partida** (H2): cuando llega `Terminar`,
//! la sesión arma lo que hay que guardar y se lo da a quien lo guarde (la
//! base de datos, que la sesión no conoce). El gancho se instala una vez al
//! arrancar; sin él (en los tests) no pasa nada.

use std::sync::OnceLock;

use mesa::summarize;

use super::saved_game;
use super::session::{now_ms, NetSession, Session};
use crate::store::partidas::{JugadorHistorial, ModoPartida, NuevaPartida};

type Hook = Box<dyn Fn(NuevaPartida) + Send + Sync>;

static HOOK: OnceLock<Hook> = OnceLock::new();

/// Quién recibe las partidas terminadas.
pub fn install(f: impl Fn(NuevaPartida) + Send + Sync + 'static) {
    let _ = HOOK.set(Box::new(f));
}

/// Da una partida terminada a quien la guarda.
pub fn notify(p: NuevaPartida) {
    if let Some(g) = HOOK.get() {
        g(p);
    }
}

/// Lo que se guarda de la partida de esta sesión, si ya terminó. El invitado
/// recibe todos los eventos: si su copia empieza antes del primer turno (la
/// recibió en el mulligan, no al volver de un corte a media partida), guarda
/// la repetición entera como el anfitrión; si no, solo el resultado.
pub fn from_session(s: &Session) -> Option<NuevaPartida> {
    let p = s.game();
    let end = p.end.as_ref()?;
    let r = summarize(&s.log);
    let guest = matches!(s.net, Some(NetSession::Guest(_)));
    let from_the_start = s.log.initial.turn.number == 0;
    let log = if guest && !from_the_start {
        None
    } else {
        match saved_game::encode(&saved_game::from_session(s)) {
            Ok(b) => Some(b),
            Err(e) => {
                tracing::warn!(codigo = ?e.code, "no se pudo comprimir la partida para el historial");
                None
            }
        }
    };
    let mode = if s.net.is_some() {
        ModoPartida::EnLinea
    } else if p.players.len() > 1 {
        ModoPartida::Local
    } else {
        ModoPartida::Solitario
    };
    let now = i64::try_from(now_ms()).unwrap_or(i64::MAX);
    let ended_at = if r.finished_ms == 0 {
        now
    } else {
        i64::try_from(r.finished_ms).unwrap_or(now)
    };
    Some(NuevaPartida {
        id: p.id.clone(),
        empezada: i64::try_from(r.started_ms).unwrap_or(ended_at),
        terminada: ended_at,
        formato: p.format,
        modo: mode,
        jugadores: p
            .players
            .iter()
            .enumerate()
            .map(|(i, j)| JugadorHistorial {
                jugador: j.id,
                nombre: j.name.clone(),
                color: j.color.clone(),
                deck_id: s
                    .config
                    .players
                    .get(i)
                    .map(|c| c.deck_id.clone())
                    .unwrap_or_default(),
                deck: s
                    .decks
                    .get(i)
                    .map(|m| m.name.clone())
                    // Un invitado no tiene los mazos: el suyo, el que eligió.
                    .or_else(|| {
                        (j.id == s.me && guest)
                            .then(crate::red::my_deck)
                            .flatten()
                            .map(|d| d.name)
                    })
                    .unwrap_or_default(),
                // Su nombre y su tamaño los apunta el historial al guardar.
                lista_id: s
                    .config
                    .players
                    .get(i)
                    .and_then(|c| c.list.clone())
                    .unwrap_or_default(),
                lista: String::new(),
                cartas_lista: 0,
                puesto: r
                    .placings
                    .iter()
                    .find(|x| x.player == j.id)
                    .map_or(0, |x| x.placing),
            })
            .collect(),
        ganadores: end.winners.clone(),
        como: end.how,
        nota: end.note.clone(),
        rondas: r.rounds,
        duracion_ms: r.duration_ms,
        // Lo que pinta la repetición: lo del principio y lo de ahora (las
        // fichas que se crearon y se fueron no se pintan con imagen propia).
        imagenes: if log.is_some() {
            let mut v = crate::red::images::custom_images_of(&s.log.initial);
            v.extend(crate::red::images::custom_images_of(p));
            let mut shas: Vec<String> = v.into_iter().map(|(sha, _)| sha).collect();
            shas.sort();
            shas.dedup();
            shas
        } else {
            Vec::new()
        },
        registro: log,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mesa::session::tests::{config, test_deck};
    use mesa::model::{Outcome, WinMethod};
    use mesa::Action;

    #[test]
    fn unfinished_games_are_skipped_and_finished_ones_keep_log() {
        let mut s = Session::create(config(), vec![test_deck()]).unwrap();
        s.action(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        assert!(from_session(&s).is_none());
        s.action(
            Action::Finish {
                outcome: Outcome {
                    winners: vec![],
                    how: WinMethod::Combat,
                    note: "uf".into(),
                },
            },
            None,
        )
        .unwrap();
        let n = from_session(&s).unwrap();
        assert_eq!(n.modo, ModoPartida::Solitario);
        assert_eq!(n.como, WinMethod::Combat);
        assert_eq!(n.nota, "uf");
        assert_eq!(n.jugadores.len(), 1);
        assert_eq!(n.jugadores[0].puesto, 2, "perdió contra el rival");
        // El registro se puede volver a abrir y llega al mismo punto.
        let g = saved_game::decode(&n.registro.unwrap()).unwrap();
        let s2 = saved_game::session(g).unwrap();
        assert_eq!(mesa::fingerprint(s2.game()), mesa::fingerprint(s.game()));
    }

    #[test]
    fn guest_following_from_mulligan_saves_full_replay() {
        let mut cfg = config();
        let mut other = cfg.players[0].clone();
        other.name = "Otro".into();
        cfg.players.push(other);
        let mut host = Session::create(cfg, vec![test_deck(), test_deck()]).unwrap();
        let initial = host.log.initial.clone();
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        let inv = crate::red::guest::Guest::create(1, 1, tx);
        let mut guest = Session::as_guest(initial, mesa::PlayerId(1), inv);
        host.action(Action::KeepHand { to_bottom: vec![] }, None)
            .unwrap();
        host.action(
            Action::KeepHand { to_bottom: vec![] },
            Some(mesa::PlayerId(1)),
        )
        .unwrap();
        host.action(Action::Draw { n: 1 }, None).unwrap();
        host.action(
            Action::Finish {
                outcome: Outcome {
                    winners: vec![mesa::PlayerId(0)],
                    how: WinMethod::Combo,
                    note: String::new(),
                },
            },
            None,
        )
        .unwrap();
        for ev in host.log.events.clone() {
            guest.receive(ev, None);
        }
        let n = from_session(&guest).unwrap();
        assert_eq!(n.modo, ModoPartida::EnLinea);
        let g = saved_game::decode(&n.registro.expect("con registro")).unwrap();
        let s2 = saved_game::session(g).unwrap();
        assert_eq!(mesa::fingerprint(s2.game()), mesa::fingerprint(host.game()));
    }
}
