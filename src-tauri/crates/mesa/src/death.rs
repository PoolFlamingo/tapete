//! **Who is out of the game** (G8). There is no Magic judge here: the table only
//! *warns* that someone reached 0 life, the poison limit or the damage limit of a
//! single commander, and it is the person (or whoever stands in for them) who confirms
//! it with `Action::Eliminate`. This is the computation behind that warning, pure; the
//! screen recalculates nothing.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::{CardId, PlayerId};
use crate::model::Game;

/// Why they are out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(remote = "Self", tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum Cause {
    /// 0 life or less (the team's shared life, if there is one).
    #[serde(alias = "vida")]
    Life,
    /// The poison counter limit (10, by default).
    #[serde(alias = "veneno")]
    Poison,
    /// The damage limit of a single commander (21), which belongs to `from`.
    #[serde(alias = "comandante")]
    Commander {
        #[serde(alias = "de")]
        from: PlayerId,
        #[serde(alias = "carta")]
        card: CardId,
    },
}
crate::legacy_tags!(Cause, [("tipo", "type")]);

/// Whether `j` has reached a limit and is not yet eliminated. Several causes at once:
/// life rules, then poison and then commander.
pub fn out_of_game(p: &Game, j: PlayerId) -> Option<Cause> {
    let x = p.player(j)?;
    if x.eliminated.is_some() {
        return None;
    }
    let life = x
        .team
        .and_then(|e| p.teams.iter().find(|q| q.id == e))
        .and_then(|e| e.shared_life)
        .unwrap_or(x.life);
    if life <= 0 {
        return Some(Cause::Life);
    }
    if x.poison >= p.options.poison_limit {
        return Some(Cause::Poison);
    }
    x.commander_damage
        .iter()
        .filter(|(_, d)| **d >= p.options.commander_damage_limit)
        .max_by_key(|(_, d)| **d)
        .map(|(card, _)| Cause::Commander {
            from: p.cards.get(card).map_or(j, |c| c.owner),
            card: *card,
        })
}
