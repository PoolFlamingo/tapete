//! **El encuentro en la sesión**: el marcador de «al mejor de 1, 3 o 5», el
//! cambio de cartas con el banquillo entre partidas y el paso a la
//! siguiente. Las cuentas son puras y viven en `mesa::encuentro` (el motor);
//! aquí solo se unen a la sesión. No cambian la `Partida` (así `Accion` y
//! `Cambio` siguen igual): la siguiente se abre con el mismo reemplazo que
//! «Otra partida», pero con los mazos ya cambiados y el marcador al día.

use mesa::matches::{swap, Match, MatchState};
use mesa::setup::TableSection;
use mesa::PlayerId;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::session::{game, now_ms, seed, NetSession, Session};
use crate::error::{AppError, AppResult, ErrorCode};

/// Una carta del mazo o del banquillo, para el diálogo de cambios.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SideboardCard {
    /// El id de la carta en el deck (lo que se manda para cambiarla).
    pub id: String,
    #[serde(rename = "nombre")]
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SideboardView {
    #[serde(rename = "mazo")]
    pub deck: Vec<SideboardCard>,
    #[serde(rename = "banquillo")]
    pub sideboard: Vec<SideboardCard>,
}

/// Por qué empieza quien empieza la partida de ahora.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum StartReason {
    /// Se eligió al preparar la partida.
    #[serde(rename = "elegido")]
    Chosen,
    /// Perdió la partida anterior del encuentro.
    #[serde(rename = "perdio")]
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Starter {
    #[serde(rename = "jugador")]
    pub player: PlayerId,
    #[serde(rename = "porque")]
    pub reason: StartReason,
}

/// Lo que la pantalla necesita saber de cómo empieza y va la partida.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MatchView {
    /// El marcador; `None` si se juega una partida suelta.
    #[ts(optional)]
    #[serde(rename = "estado")]
    pub state: Option<MatchState>,
    /// Quién empieza la siguiente (el que perdió), si se sabe.
    #[ts(optional)]
    #[serde(rename = "primero")]
    pub first: Option<PlayerId>,
    /// Quién empieza la partida de ahora y por qué (`None`: se sorteó).
    #[ts(optional)]
    #[serde(rename = "empieza")]
    pub starter: Option<Starter>,
}

fn rejection(reason: &str) -> AppError {
    AppError::new(ErrorCode::Rejected).with("motivo", reason)
}

impl Session {
    /// Quién ganó la partida de ahora, si ya terminó (vacío = tablas).
    fn current_winners(&self) -> Option<Vec<PlayerId>> {
        self.game().end.as_ref().map(|f| f.winners.clone())
    }

    /// Cómo va la partida: el marcador del encuentro (si lo hay) y quién empieza.
    pub fn match_view(&self) -> MatchView {
        let n = self.game().players.len();
        let current = self.current_winners();
        MatchView {
            state: self
                .current_match
                .as_ref()
                .map(|e| e.state(n, current.as_deref())),
            first: self
                .current_match
                .as_ref()
                .and_then(|_| current.as_deref().and_then(|g| Match::next_first(n, g))),
            starter: self.starter(),
        }
    }

    /// Quién empieza la partida que se abre ahora y por qué: en la primera,
    /// el que se eligió al empezar (si se eligió); en las siguientes de un
    /// encuentro, el que perdió la anterior. `None`: lo sortea el motor.
    fn starter(&self) -> Option<Starter> {
        let n = self.game().players.len();
        match self.current_match.as_ref().and_then(|e| e.closed.last()) {
            Some(last) => Match::next_first(n, last).map(|player| Starter {
                player,
                reason: StartReason::Lost,
            }),
            None => self.config.first.map(|player| Starter {
                player,
                reason: StartReason::Chosen,
            }),
        }
    }

    /// El jugador que se fuerza a empezar la partida que se abre ahora.
    pub(super) fn first(&self) -> Option<PlayerId> {
        self.starter().map(|e| e.player)
    }

    /// Lo que hay que cumplir para tocar el banquillo o seguir: ser quien
    /// lleva la partida, que haya encuentro y que la partida ya haya
    /// terminado. Devuelve quién ganó.
    fn between_games(&self) -> AppResult<Vec<PlayerId>> {
        // En red, quien lleva los mazos de todos es el anfitrión; el
        // invitado cambia el suyo por el anfitrión (`banquillo_de`).
        if matches!(self.net, Some(NetSession::Guest(_))) {
            return Err(rejection("invitado"));
        }
        if self.current_match.is_none() {
            return Err(rejection("sin_encuentro"));
        }
        // Un anfitrión que heredó la partida no tiene los mazos de los demás
        // (cada uno guarda el suyo): no puede abrir la siguiente.
        if self.decks.len() != self.game().players.len() {
            return Err(rejection("sin_mazos"));
        }
        self.current_winners()
            .ok_or_else(|| rejection("sin_terminar"))
    }

    /// En red, quien juega desde esta pantalla solo toca su propio mazo.
    fn require_mine(&self, player: PlayerId) -> AppResult<()> {
        if self.net.is_some() && player != self.me {
            return Err(rejection("ajeno"));
        }
        Ok(())
    }

    /// El mazo y el banquillo de un jugador, para elegir qué cambiar.
    pub fn sideboard(&self, player: PlayerId) -> AppResult<SideboardView> {
        self.require_mine(player)?;
        self.sideboard_of(player)
    }

    /// Lo mismo, sin mirar de quién es esta pantalla: el anfitrión lo usa
    /// para el invitado que se lo pide.
    pub fn sideboard_of(&self, player: PlayerId) -> AppResult<SideboardView> {
        self.between_games()?;
        let deck = self
            .decks
            .get(usize::from(player.0))
            .ok_or_else(|| rejection("no_existe"))?;
        let from = |s: TableSection| {
            let mut v: Vec<SideboardCard> = deck
                .cards
                .iter()
                .filter(|c| c.section == s)
                .map(|c| SideboardCard {
                    id: c.deck_card.clone(),
                    name: c.origin.name.clone(),
                })
                .collect();
            v.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.id.cmp(&b.id)));
            v
        };
        Ok(SideboardView {
            deck: from(TableSection::Deck),
            sideboard: from(TableSection::Sideboard),
        })
    }

    /// Cambia cartas entre el mazo y el banquillo de un jugador para la
    /// partida siguiente (el tamaño del mazo no cambia).
    pub fn swap_sideboard(
        &mut self,
        player: PlayerId,
        leaves: Vec<String>,
        enters: Vec<String>,
    ) -> AppResult<()> {
        self.require_mine(player)?;
        self.swap_sideboard_of(player, leaves, enters)
    }

    /// Lo mismo, sin mirar de quién es esta pantalla (ver `banquillo_de`).
    pub fn swap_sideboard_of(
        &mut self,
        player: PlayerId,
        leaves: Vec<String>,
        enters: Vec<String>,
    ) -> AppResult<()> {
        self.between_games()?;
        let deck = self
            .decks
            .get_mut(usize::from(player.0))
            .ok_or_else(|| rejection("no_existe"))?;
        swap(deck, &leaves, &enters).map_err(|e| rejection("cambio").with("detalle", e.to_string()))
    }

    /// Cierra la partida de ahora, suma su resultado al marcador y abre la
    /// siguiente con los mazos como estén. Empieza el que perdió.
    pub fn next_game(&mut self) -> AppResult<()> {
        let winners = self.between_games()?;
        let n = self.game().players.len();
        let finished = self
            .current_match
            .as_ref()
            .is_some_and(|e| e.state(n, Some(&winners)).finished);
        if finished {
            return Err(rejection("encuentro_terminado"));
        }
        let first = Match::next_first(n, &winners);
        let p = game(&self.config, &self.decks, seed(), first)?;
        let done = self.log.replace(self.me, p, now_ms())?;
        // Hasta aquí nada ha cambiado si algo falló: ahora sí, el marcador.
        if let Some(e) = &mut self.current_match {
            e.close(winners);
        }
        // Los invitados llevan el marcador por su cuenta: se les manda antes
        // de la partida nueva, para que al llegar esta ya lo tengan al día.
        if let Some(NetSession::Host(a)) = &self.net {
            a.broadcast_match(self.current_match.clone(), self.config.first);
        }
        self.publish(done, None);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::table::session::tests::{config, test_deck};
    use crate::table::session::TablePlayer;
    use mesa::action::Action;
    use mesa::model::{Outcome, WinMethod, Zone, ZoneRef};
    use mesa::setup::TableCard;

    /// Dos jugadores al mejor de tres, con 60 cartas y 3 de banquillo cada uno.
    fn two_player_match() -> Session {
        let mut c = config();
        c.best_of = Some(3);
        c.players.push(TablePlayer {
            deck_id: "d2".into(),
            name: "Rival".into(),
            color: "#2563eb".into(),
            list: None,
            team: None,
        });
        let with_sideboard = || {
            let mut m = test_deck();
            for i in 0..3 {
                let mut extra: TableCard = m.cards[i].clone();
                extra.deck_card = format!("banq{i}");
                extra.origin.deck_card = format!("banq{i}");
                extra.origin.name = format!("Del banquillo {i}");
                extra.section = TableSection::Sideboard;
                m.cards.push(extra);
            }
            m
        };
        let mut s = Session::create(c, vec![with_sideboard(), with_sideboard()]).unwrap();
        for j in 0..2 {
            s.action(Action::KeepHand { to_bottom: vec![] }, Some(PlayerId(j)))
                .unwrap();
        }
        s
    }

    fn wins(s: &mut Session, who: u8) {
        s.action(
            Action::Finish {
                outcome: Outcome {
                    winners: vec![PlayerId(who)],
                    how: WinMethod::Combat,
                    note: String::new(),
                },
            },
            None,
        )
        .unwrap();
    }

    fn in_play(s: &Session, j: u8) -> Vec<String> {
        let p = s.game();
        [Zone::Library, Zone::Hand]
            .into_iter()
            .flat_map(|z| p.zone(&ZoneRef::from(PlayerId(j), z)).to_vec())
            .map(|c| p.cards[&c].origin.deck_card.clone())
            .collect()
    }

    #[test]
    fn unfinished_game_blocks_sideboard_and_next() {
        let mut s = two_player_match();
        assert_eq!(
            s.sideboard(PlayerId(0)).unwrap_err().params["motivo"],
            "sin_terminar"
        );
        assert_eq!(s.next_game().unwrap_err().params["motivo"], "sin_terminar");
    }

    #[test]
    fn a_single_game_has_no_match() {
        let mut s = Session::create(config(), vec![test_deck()]).unwrap();
        assert!(s.match_view().state.is_none());
        assert_eq!(s.next_game().unwrap_err().params["motivo"], "sin_encuentro");
    }

    #[test]
    fn best_of_three_ends_2_1_with_swaps_in_second() {
        let mut s = two_player_match();
        assert_eq!(s.match_view().state.unwrap().score, vec![0, 0]);

        // Partida 1: gana el 0. Ya cuenta aunque no se haya cerrado.
        wins(&mut s, 0);
        let v = s.match_view();
        let e = v.state.clone().unwrap();
        assert_eq!(e.score, vec![1, 0]);
        assert!(!e.finished);
        // Empieza el que perdió.
        assert_eq!(v.first, Some(PlayerId(1)));

        // El 0 cambia dos cartas del mazo por dos del banquillo.
        let b = s.sideboard(PlayerId(0)).unwrap();
        assert_eq!((b.deck.len(), b.sideboard.len()), (60, 3));
        let leaves: Vec<String> = b.deck.iter().take(2).map(|c| c.id.clone()).collect();
        let enters: Vec<String> = b.sideboard.iter().take(2).map(|c| c.id.clone()).collect();
        s.swap_sideboard(PlayerId(0), leaves.clone(), enters.clone())
            .unwrap();

        s.next_game().unwrap();
        // La partida 2 empieza con el marcador, mano nueva y el que perdió primero.
        assert_eq!(s.match_view().state.unwrap().score, vec![1, 0]);
        assert!(s.game().end.is_none());
        assert_eq!(s.game().turn.active, PlayerId(1));
        assert_eq!(
            s.match_view().starter,
            Some(Starter {
                player: PlayerId(1),
                reason: StartReason::Lost
            })
        );
        let en = in_play(&s, 0);
        assert_eq!(en.len(), 60);
        for id in &enters {
            assert!(en.contains(id), "{id} debería estar en la biblioteca");
        }
        for id in &leaves {
            assert!(!en.contains(id), "{id} debería haber salido");
        }
        // El otro no tocó nada.
        assert!(!in_play(&s, 1).iter().any(|c| c.starts_with("banq")));

        // Partida 2: gana el 1 (1–1) y partida 3: gana el 0 → 2–1.
        for j in 0..2 {
            s.action(Action::KeepHand { to_bottom: vec![] }, Some(PlayerId(j)))
                .unwrap();
        }
        wins(&mut s, 1);
        assert_eq!(s.match_view().state.unwrap().score, vec![1, 1]);
        s.next_game().unwrap();
        for j in 0..2 {
            s.action(Action::KeepHand { to_bottom: vec![] }, Some(PlayerId(j)))
                .unwrap();
        }
        wins(&mut s, 0);
        let end = s.match_view().state.unwrap();
        assert_eq!(end.score, vec![2, 1]);
        assert!(end.finished);
        assert_eq!(end.winners, vec![PlayerId(0)]);
        // Y ya no hay otra.
        assert_eq!(
            s.next_game().unwrap_err().params["motivo"],
            "encuentro_terminado"
        );
    }

    #[test]
    fn undoing_finish_leaves_no_points() {
        let mut s = two_player_match();
        wins(&mut s, 0);
        assert_eq!(s.match_view().state.unwrap().score, vec![1, 0]);
        s.action(Action::Undo { until: None }, None).unwrap();
        assert!(s.game().end.is_none());
        assert_eq!(s.match_view().state.unwrap().score, vec![0, 0]);
    }

    #[test]
    fn a_mismatched_swap_changes_nothing() {
        let mut s = two_player_match();
        wins(&mut s, 0);
        let before = s.sideboard(PlayerId(0)).unwrap();
        let e = s
            .swap_sideboard(
                PlayerId(0),
                vec![before.deck[0].id.clone()],
                vec![before.deck[1].id.clone()],
            )
            .unwrap_err();
        assert_eq!(e.params["motivo"], "cambio");
        assert_eq!(s.sideboard(PlayerId(0)).unwrap(), before);
    }

    #[test]
    fn score_is_saved_with_the_game() {
        let dir = tempfile::tempdir().unwrap();
        let mut s = two_player_match();
        wins(&mut s, 0);
        s.next_game().unwrap();
        crate::table::saved_game::save(dir.path(), &s).unwrap();
        let g = crate::table::saved_game::read(dir.path()).unwrap().unwrap();
        let another = crate::table::saved_game::session(g).unwrap();
        assert_eq!(another.current_match, s.current_match);
        assert_eq!(another.match_view().state.unwrap().score, vec![1, 0]);
    }
}
