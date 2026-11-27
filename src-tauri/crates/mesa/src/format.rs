//! Formatos, variantes y opciones de una partida, con sus valores de fábrica.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::ids::PlayerId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum Format {
    Commander,
    /// 60 cartas.
    Constructed,
    Limited,
    #[serde(rename = "libre")]
    Free,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Variants {
    #[serde(rename = "equipos")]
    pub teams: TeamMode,
    pub archenemy: Option<PlayerId>,
    pub planechase: bool,
    /// Con equipos, cada uno ve la mano de sus compañeros salvo que esto esté
    /// encendido (la mano de un compañero es tan privada como la de un
    /// rival). Apagado de fábrica: al ser un campo nuevo, las partidas
    /// guardadas antes siguen como eran para los equipos (que se ven).
    #[serde(default)]
    #[serde(rename = "manoPrivadaEnEquipo")]
    pub private_hands_in_team: bool,
}

impl Variants {
    /// «A todos los oponentes» cuenta a los compañeros.
    pub fn friendly_fire(&self) -> bool {
        match self.teams {
            TeamMode::None => true,
            TeamMode::Teams {
                friendly_fire: fuego_amigo,
            } => fuego_amigo,
            TeamMode::TwoHeadedGiant => false,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "tipo", rename_all = "camelCase")]
#[ts(export)]
pub enum TeamMode {
    #[default]
    #[serde(rename = "ninguno")]
    None,
    #[serde(rename_all = "camelCase")]
    #[serde(rename = "equipos")]
    Teams {
        #[serde(rename = "fuegoAmigo")]
        friendly_fire: bool,
    },
    /// Two-Headed Giant: equipos de dos con la vida compartida.
    #[serde(rename = "dosCabezas")]
    TwoHeadedGiant,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum MulliganMode {
    #[serde(rename = "londres")]
    London,
    #[serde(rename = "londresPrimeroGratis")]
    LondonFirstFree,
    /// Quedarse sin poner nada al fondo, sin límite de mulligans.
    #[serde(rename = "amistoso")]
    Friendly,
    /// Al fondo las que uno quiera.
    #[serde(rename = "libre")]
    Free,
}

/// Las ayudas que hace la mesa sola (se pueden apagar: no son reglas).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct Assists {
    #[serde(rename = "robarAlEmpezar")]
    pub draw_at_start: bool,
    #[serde(rename = "enderezarAlEmpezar")]
    pub untap_at_start: bool,
    #[serde(rename = "impuestoAutomatico")]
    pub automatic_tax: bool,
    #[serde(rename = "contadoresAlEntrar")]
    pub counters_on_enter: bool,
    #[serde(rename = "avisarVidaCero")]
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
    #[serde(rename = "vidaInicial")]
    pub starting_life: i32,
    #[serde(rename = "manoInicial")]
    pub starting_hand: u8,
    pub mulligan: MulliganMode,
    /// El primero en jugar no roba en su primer turno.
    #[serde(rename = "primeroNoRoba")]
    pub first_player_skips_draw: bool,
    #[serde(rename = "ayudas")]
    pub assists: Assists,
    #[serde(rename = "limiteVeneno")]
    pub poison_limit: i32,
    #[serde(rename = "limiteComandante")]
    pub commander_damage_limit: i32,
    /// Cualquiera mueve las cartas de cualquiera (como en una mesa de
    /// verdad). De fábrica, cada uno lo suyo (Q-A1).
    #[serde(rename = "todosTocanTodo")]
    pub everyone_touches_everything: bool,
    /// En el campo solo se toca lo que uno controla: lo de otro, con
    /// «Tomar el control» (queda en el registro) y, una vez suyo, es suyo
    /// (también para su dueño). Cementerio, exilio y pila siguen abiertos.
    /// Es lo que se usa en red; de fábrica, apagado (mesa local y solitario).
    /// Las partidas guardadas de antes no lo traen: apagado.
    #[serde(default)]
    #[serde(rename = "campoAjenoProtegido")]
    pub others_battlefield_protected: bool,
}

impl Options {
    /// Los valores de fábrica de un formato para `jugadores` jugadores.
    pub fn factory_default(formato: Format, variantes: &Variants, jugadores: usize) -> Self {
        let starting_life = match (formato, variantes.teams) {
            (_, TeamMode::TwoHeadedGiant) => 30,
            (Format::Commander, _) => 40,
            _ => 20,
        };
        Options {
            starting_life,
            starting_hand: 7,
            mulligan: if formato == Format::Commander {
                MulliganMode::LondonFirstFree
            } else {
                MulliganMode::London
            },
            // Como Playgroup: sí en duelos y solitario, no con 3 o más.
            first_player_skips_draw: jugadores <= 2,
            assists: Assists::default(),
            poison_limit: 10,
            commander_damage_limit: 21,
            everyone_touches_everything: false,
            others_battlefield_protected: false,
        }
    }
}

/// La vida del archienemigo (Archenemy).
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
        let dos = Variants {
            teams: TeamMode::TwoHeadedGiant,
            ..Default::default()
        };
        assert_eq!(
            Options::factory_default(Format::Constructed, &dos, 4).starting_life,
            30
        );
        assert!(!dos.friendly_fire());
        assert!(Variants::default().friendly_fire());
    }
}
