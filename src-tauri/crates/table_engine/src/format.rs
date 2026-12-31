//! Formats, variants and options of a game, with their default values.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ghosts::GhostRules;
use crate::ids::PlayerId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Format {
    Commander,
    /// 60 cards.
    Constructed,
    Limited,
    #[serde(alias = "libre")]
    Free,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Variants {
    #[serde(alias = "equipos")]
    pub teams: TeamMode,
    pub archenemy: Option<PlayerId>,
    pub planechase: bool,
    /// With teams, each one sees their teammates' hand unless this is on (a teammate's
    /// hand is as private as an opponent's). Off by default: being a new field, games saved
    /// before stay as they were for teams (they see each other).
    #[serde(default)]
    #[serde(alias = "manoPrivadaEnEquipo")]
    pub private_hands_in_team: bool,
    /// The table shows a step indicator (`Turn.step`) that the active player moves. Chosen
    /// when the game is created and fixed for the whole game; it blocks nothing. Catalogue v10:
    /// `skip_serializing_if` so that the games saved before keep their fingerprint.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub steps: bool,
    /// The combat assistance (`combat`): who can block whom, the damage, life, poison and
    /// counters of each combat, computed by the engine and confirmed by the defender. Chosen
    /// when the game is created and fixed for the whole game; off by default (without it each
    /// one counts their life by hand). Catalogue 12: `skip_serializing_if`, so earlier games
    /// keep their fingerprint.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub combat: bool,
    /// Commander: whoever plays several commanders shares their tax (a house rule). Losing one
    /// (it goes back to the command zone) raises it for all of them, instead of each one paying for
    /// its own casts (`Game::shares_tax`). Chosen when the game is created and fixed for the
    /// whole game; off by default. `skip_serializing_if`, so earlier games keep their fingerprint.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub shared_tax: bool,
    /// Solo: every ghost has a battlefield that grows with the turns and blocks (`ghosts`),
    /// apart from the sparring. It turns on `combat`, whose account it uses. Chosen when the
    /// game is created and fixed for the whole game; `None`, they are life counters as always.
    /// Catalogue 18: `skip_serializing_if`, so earlier games keep their fingerprint.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ghosts: Option<GhostRules>,
}

impl Variants {
    /// "To all opponents" counts teammates.
    pub fn friendly_fire(&self) -> bool {
        match self.teams {
            TeamMode::None => true,
            TeamMode::Teams { friendly_fire } => friendly_fire,
            TeamMode::TwoHeadedGiant => false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(remote = "Self", tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum TeamMode {
    #[default]
    #[serde(alias = "ninguno")]
    None,
    #[serde(rename_all = "camelCase")]
    #[serde(alias = "equipos")]
    Teams {
        #[serde(alias = "fuegoAmigo")]
        friendly_fire: bool,
    },
    /// Two-Headed Giant: teams of two with shared life.
    #[serde(alias = "dosCabezas")]
    TwoHeadedGiant,
}
crate::legacy_tags!(TeamMode, [("tipo", "type")]);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MulliganMode {
    #[serde(alias = "londres")]
    London,
    #[serde(alias = "londresPrimeroGratis")]
    LondonFirstFree,
    /// Keeping without putting anything on the bottom, with no mulligan limit.
    #[serde(alias = "amistoso")]
    Friendly,
    /// Put on the bottom whichever you want.
    #[serde(alias = "libre")]
    Free,
}

/// The helpers the table does on its own (they can be turned off: they are not rules).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Assists {
    #[serde(alias = "robarAlEmpezar")]
    pub draw_at_start: bool,
    #[serde(alias = "enderezarAlEmpezar")]
    pub untap_at_start: bool,
    #[serde(alias = "impuestoAutomatico")]
    pub automatic_tax: bool,
    #[serde(alias = "contadoresAlEntrar")]
    pub counters_on_enter: bool,
    #[serde(alias = "avisarVidaCero")]
    pub warn_zero_life: bool,
}

impl Default for Assists {
    fn default() -> Self {
        Assists {
            draw_at_start: true,
            untap_at_start: true,
            automatic_tax: true,
            counters_on_enter: true,
            warn_zero_life: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Options {
    #[serde(alias = "vidaInicial")]
    pub starting_life: i32,
    #[serde(alias = "manoInicial")]
    pub starting_hand: u8,
    pub mulligan: MulliganMode,
    /// The first to play does not draw on their first turn.
    #[serde(alias = "primeroNoRoba")]
    pub first_player_skips_draw: bool,
    #[serde(alias = "ayudas")]
    pub assists: Assists,
    #[serde(alias = "limiteVeneno")]
    pub poison_limit: i32,
    #[serde(alias = "limiteComandante")]
    pub commander_damage_limit: i32,
    /// Anyone moves anyone's cards (like at a real table). By default, each their own
    /// (Q-A1).
    #[serde(alias = "todosTocanTodo")]
    pub everyone_touches_everything: bool,
    /// On the battlefield you only touch what you control: someone else's, with "Take
    /// control" (it goes into the log) and, once yours, it is yours (for its owner too).
    /// Graveyard, exile and stack remain open.
    /// It is what is used over the network; by default, off (local table and solo play).
    /// Games saved before do not carry it: off.
    #[serde(default)]
    #[serde(alias = "campoAjenoProtegido")]
    pub others_battlefield_protected: bool,
}

impl Options {
    /// The default values of a format for `players` players.
    pub fn factory_default(format: Format, variants: &Variants, players: usize) -> Self {
        let starting_life = match (format, variants.teams) {
            (_, TeamMode::TwoHeadedGiant) => 30,
            (Format::Commander, _) => 40,
            _ => 20,
        };
        Options {
            starting_life,
            starting_hand: 7,
            mulligan: if format == Format::Commander {
                MulliganMode::LondonFirstFree
            } else {
                MulliganMode::London
            },
            // Like Playgroup: yes in duels and solo play, not with 3 or more.
            first_player_skips_draw: players <= 2,
            assists: Assists::default(),
            poison_limit: 10,
            commander_damage_limit: 21,
            everyone_touches_everything: false,
            others_battlefield_protected: false,
        }
    }
}

/// The archenemy's life (Archenemy).
pub const ARCHENEMY_LIFE: i32 = 40;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn factory_values() {
        let v = Variants::default();
        let c = Options::factory_default(Format::Commander, &v, 4);
        assert_eq!(c.starting_life, 40);
        assert_eq!(c.mulligan, MulliganMode::LondonFirstFree);
        assert!(!c.first_player_skips_draw);
        let d = Options::factory_default(Format::Constructed, &v, 2);
        assert_eq!(d.starting_life, 20);
        assert!(d.first_player_skips_draw);
        assert_eq!(d.starting_hand, 7);
        let s = Options::factory_default(Format::Limited, &v, 1);
        assert!(s.first_player_skips_draw);
        let two = Variants {
            teams: TeamMode::TwoHeadedGiant,
            ..Default::default()
        };
        assert_eq!(
            Options::factory_default(Format::Constructed, &two, 4).starting_life,
            30
        );
        assert!(!two.friendly_fire());
        assert!(Variants::default().friendly_fire());
    }
}
