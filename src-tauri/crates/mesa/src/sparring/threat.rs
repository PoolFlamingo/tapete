//! **Cuánto amenaza una carta**: el peso con el que el fantasma la quiere
//! quitar. Playgroup lo mide en partidas reales (cuántas veces se elimina
//! cada carta al llegar); aquí no hay esos datos y se estima con lo que la
//! app sabe de ella (`InfoCarta`): el coste, si es el comandante y sus
//! funciones (`proxy_core::stats::funciones`). Las rocas de maná y las
//! criaturas que dan maná pesan algo menos que las demás (Playgroup no las
//! quita; en las mesas de Pablo, sí). De las tierras, solo las muy fuertes:
//! las legendarias (Gaea's Cradle, Serra's Sanctum…) y unas pocas más
//! (`TIERRAS_FUERTES`); las básicas y las normales, nunca.

use crate::model::{Card, CardInfo};

/// Los tipos de la cara de delante de una carta.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Types {
    pub creature: bool,
    pub artifact: bool,
    pub enchantment: bool,
    pub planeswalker: bool,
    pub battle: bool,
    pub instant: bool,
    pub sorcery: bool,
    pub land: bool,
    pub basic: bool,
}

pub fn types(info: &CardInfo) -> Types {
    let t = info.kind.as_deref().unwrap_or_default().to_lowercase();
    let delante = t.split(" // ").next().unwrap_or_default();
    let tiene = |p: &str| delante.contains(p);
    Types {
        creature: info.is_creature || tiene("creature"),
        artifact: tiene("artifact"),
        enchantment: tiene("enchantment"),
        planeswalker: tiene("planeswalker"),
        battle: tiene("battle"),
        instant: tiene("instant"),
        sorcery: tiene("sorcery"),
        land: info.is_land || tiene("land"),
        basic: tiene("basic"),
    }
}

fn has_keyword(info: &CardInfo, carta: Option<&Card>, palabra: &str) -> bool {
    info.keywords
        .iter()
        .any(|k| k.eq_ignore_ascii_case(palabra))
        || carta.is_some_and(|c| c.keywords.iter().any(|k| k.eq_ignore_ascii_case(palabra)))
}

/// Antimaleficio o velo: no se le puede apuntar.
pub fn protected(info: &CardInfo, carta: Option<&Card>) -> bool {
    has_keyword(info, carta, "Hexproof") || has_keyword(info, carta, "Shroud")
}

pub fn indestructible(info: &CardInfo, carta: Option<&Card>) -> bool {
    has_keyword(info, carta, "Indestructible")
}

/// Tierras que no son legendarias pero se quitan igual (las que más pesan en
/// Commander), por su nombre en inglés.
const STRONG_LANDS: [&str; 14] = [
    "Cabal Coffers",
    "Cabal Stronghold",
    "Field of the Dead",
    "Maze of Ith",
    "Glacial Chasm",
    "Kor Haven",
    "Volrath's Stronghold",
    "Thespian's Stage",
    "Ancient Tomb",
    "Mishra's Workshop",
    "Gemstone Caverns",
    "Homeward Path",
    "Yavimaya, Cradle of Growth",
    "Dark Depths",
];

/// Si una tierra es de las que el fantasma quita.
pub fn strong_land(info: &CardInfo, nombre: &str) -> bool {
    let n = nombre.split(" // ").next().unwrap_or(nombre).trim();
    info.is_legendary
        || info
            .kind
            .as_deref()
            .is_some_and(|t| t.to_lowercase().contains("legendary"))
        || STRONG_LANDS.iter().any(|t| t.eq_ignore_ascii_case(n))
}

/// Una roca de maná o una criatura pequeña que da maná: pesa menos.
fn only_makes_mana(info: &CardInfo, t: &Types) -> bool {
    info.roles.iter().any(|f| f == "ramp") && (!t.creature || info.cmc() <= 2)
}

/// Cuánto multiplica cada función el peso de una carta.
const BY_ROLE: [(&str, f64); 9] = [
    ("extraTurn", 1.4),
    ("tutor", 1.3),
    ("draw", 1.2),
    ("wipe", 1.2),
    ("anthem", 1.15),
    ("protection", 1.15),
    ("removal", 1.1),
    ("tokens", 1.1),
    ("recursion", 1.1),
];

/// Lo que pesa una tierra fuerte.
const LAND_WEIGHT: f64 = 1.5;
/// Cuánto pesa lo que solo da maná respecto a otra carta igual.
const BY_MANA: f64 = 0.7;

/// El peso de una carta como amenaza: ~0,4 (una roca barata) a 2,5 (el
/// comandante caro que roba y busca). 0 = no se quita nunca (las tierras
/// que no son fuertes).
pub fn weight(info: &CardInfo, nombre: &str, es_ficha: bool) -> f64 {
    let t = types(info);
    if t.land && !t.creature && !t.artifact {
        return if !t.basic && strong_land(info, nombre) {
            LAND_WEIGHT
        } else {
            0.0
        };
    }
    let mv = f64::from(info.cmc().min(7));
    let mut p = 0.55 + 0.15 * mv;
    if info.is_commander {
        p *= 1.7;
    }
    if t.planeswalker {
        p *= 1.2;
    }
    for (f, k) in BY_ROLE {
        if info.roles.iter().any(|x| x == f) {
            p *= k;
        }
    }
    if only_makes_mana(info, &t) {
        p *= BY_MANA;
    }
    if es_ficha {
        p *= 0.6;
    }
    p.min(2.5)
}

/// La resistencia de una carta del campo ahora: la impresa (un número; `*`
/// o `1+*` no se saben), con los contadores `+X/+Y`/`-X/-Y` y los cambios
/// de F/R; la fija lo tapa todo. Boca abajo, 2/2. `None` si no se sabe.
pub fn toughness(c: &Card) -> Option<i32> {
    if let Some((_, r)) = c.pt.fixed {
        return Some(r);
    }
    let base = if c.face_down {
        2
    } else {
        c.origin
            .info
            .toughness
            .as_deref()?
            .trim()
            .parse::<i32>()
            .ok()?
    };
    let contadores: i32 = c
        .counters
        .iter()
        .filter_map(|(tipo, n)| {
            let t = tipo.strip_prefix('~').unwrap_or(tipo);
            let (_, r) = t.split_once('/')?;
            let signo = match r.chars().next()? {
                '+' => 1,
                '-' => -1,
                _ => return None,
            };
            let v: i32 = r.get(1..)?.parse().ok()?;
            t.starts_with(['+', '-']).then_some(signo * v * n)
        })
        .sum();
    Some(base + contadores + c.pt.others.1 + c.pt.until_end_of_turn.1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(tipo: &str, cmc: u16) -> CardInfo {
        CardInfo {
            kind: Some(tipo.into()),
            cmc_tenths: Some(cmc * 10),
            is_creature: tipo.contains("Creature"),
            is_land: tipo.contains("Land"),
            ..CardInfo::default()
        }
    }

    #[test]
    fn only_strong_lands_among_lands() {
        assert_eq!(
            weight(&info("Basic Land — Forest", 0), "Forest", false),
            0.0
        );
        assert_eq!(weight(&info("Land", 0), "Command Tower", false), 0.0);
        let cuna = CardInfo {
            is_legendary: true,
            ..info("Legendary Land", 0)
        };
        assert!(weight(&cuna, "Gaea's Cradle", false) > 1.0);
        assert!(weight(&info("Land", 0), "Cabal Coffers", false) > 1.0);
        // Una legendaria básica (Snow-Covered…) no: solo las fuertes.
        let basica = CardInfo {
            is_legendary: true,
            ..info("Legendary Basic Land — Forest", 0)
        };
        assert_eq!(weight(&basica, "Forest", false), 0.0);
    }

    #[test]
    fn mana_rocks_and_elves_weigh_less_but_get_removed() {
        let roca = CardInfo {
            roles: vec!["ramp".into()],
            ..info("Artifact", 2)
        };
        let elfo = CardInfo {
            roles: vec!["ramp".into()],
            ..info("Creature — Elf Druid", 1)
        };
        let artefacto = weight(&info("Artifact", 2), "Otro", false);
        assert!(weight(&roca, "Sol Ring", false) > 0.0);
        assert!(weight(&roca, "Sol Ring", false) < artefacto);
        assert!(weight(&elfo, "Llanowar Elves", false) > 0.0);
    }

    #[test]
    fn commander_and_roles_weigh_more() {
        let oso = weight(&info("Creature — Bear", 2), "Oso", false);
        let jefe = CardInfo {
            is_commander: true,
            roles: vec!["draw".into(), "tutor".into()],
            ..info("Legendary Creature — Human", 4)
        };
        assert!(weight(&jefe, "Jefe", false) > 2.0 * oso);
        assert!(weight(&info("Creature — Bear", 2), "Oso", true) < oso);
        assert!(weight(&jefe, "Jefe", false) <= 2.5);
    }

    #[test]
    fn types_come_from_the_front_face() {
        let mdfc = CardInfo {
            is_land: false,
            ..info("Creature — Human // Land", 2)
        };
        let t = types(&mdfc);
        assert!(t.creature && !t.land);
        assert!(types(&info("Artifact Creature — Golem", 3)).artifact);
    }
}
