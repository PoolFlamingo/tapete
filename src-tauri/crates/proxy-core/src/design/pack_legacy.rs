//! **What frame packs of versions 1 to 3 called things.** Their identifiers (slots, font roles,
//! layouts, label contents, template variables and gradients) were Spanish. Users have such packs
//! on disk (their own, third-party ones, the downloaded ones) and decks that name their styles, so
//! all of it keeps working:
//!
//! - the definition of an old pack is renamed as it is loaded ([`upgrade`]), so the engine only
//!   knows the version 4 names;
//! - its files are not touched: templates are filled with both variable names ([`VARIABLES`]) and
//!   an old SVG gets the gradients with the ids it knows ([`GRADIENTS`]);
//! - a style Tapete's own packs renamed answers to both ids ([`STYLES`]), whichever the deck and
//!   whichever the pack on disk.
//!
//! The field names of `pack.json` are handled apart, with serde aliases in `pack`.

use std::collections::BTreeMap;

use super::pack::{FrameSlot, LayoutDef, PackDef, StyleDef};

/// The first pack version with English identifiers.
pub(super) const ENGLISH_VERSION: u32 = 4;

/// `(old name, version 4 name)`.
pub(super) type Names = &'static [(&'static str, &'static str)];

/// Slots, and the font roles (which share their names).
pub(super) const SLOTS: Names = &[
    ("titulo", "title"),
    ("coste", "cost"),
    ("tipo", "type"),
    ("emblema", "emblem"),
    ("reglas", "rules"),
    ("fr", "pt"),
    ("pie", "footer"),
    ("cinta", "ribbon"),
    ("etiqueta", "label"),
    ("simbolo", "symbol"),
    ("mano", "hand"),
    ("vida", "life"),
];

/// The layouts the engine asks for (`saga`, `flip` and `vanguard` did not change).
pub(super) const LAYOUTS: Names = &[
    ("ficha", "token"),
    ("alto", "tall"),
    ("clase", "class"),
    ("mazmorra", "dungeon"),
    ("secuelaArriba", "aftermathTop"),
    ("secuelaAbajo", "aftermathBottom"),
    ("fusionar", "fuse"),
    ("pie", "footer"),
    ("batalla", "battle"),
    ("plano", "plane"),
    ("plan", "scheme"),
];

/// What a `label` slot holds.
const CONTENTS: Names = &[
    ("rareza", "rarity"),
    ("supertipo", "supertype"),
    ("subtipoTierra", "landSubtype"),
];

/// The variables of SVG templates, colour strings and expressions.
pub(super) const VARIABLES: Names = &[
    ("claro", "light"),
    ("medio", "mid"),
    ("oscuro", "dark"),
    ("tinte", "tint"),
    ("caja", "textBox"),
    ("fondoCaja", "boxFill"),
    ("tintaCaja", "boxInk"),
    ("tintaCrema", "creamInk"),
    ("tintaFr", "ptInk"),
    ("opacidadCaja", "boxOpacity"),
    ("refuerzoCaja", "boxBoost"),
    ("subeCaja", "boxRaise"),
    ("extensionArte", "artExtension"),
    ("yReglas", "yRules"),
    ("altoReglas", "rulesHeight"),
    ("yTipo", "yType"),
    ("yTipo04", "yType04"),
];

/// The ids of the gradients of `{{defs}}` (`panel` did not change).
pub(super) const GRADIENTS: Names = &[
    ("marco", "frame"),
    ("brillo", "shine"),
    ("panelfr", "panelPt"),
    ("crema", "cream"),
    ("lateral", "side"),
    ("vetas", "veins"),
    ("bisel", "bevel"),
    ("barra", "bar"),
];

/// `{{defs}}` with the gradient ids of versions 1 to 3.
pub(super) fn old_gradient_ids(defs: &str) -> String {
    GRADIENTS.iter().fold(defs.to_string(), |defs, (old, new)| {
        defs.replace(&format!("id=\"{new}\""), &format!("id=\"{old}\""))
    })
}

/// The styles Tapete's own packs renamed in version 4: `(pack id, old id, new id)`. Decks and
/// collections store the id they were given.
const STYLES: &[(&str, &str, &str)] = &[
    ("balatro", "tierra", "land"),
    ("balatro", "planeta", "planet"),
    ("balatro", "espectral", "spectral"),
    ("balatro", "vale", "voucher"),
    ("original", "ficha", "token"),
];

/// The other id of a renamed style of pack `pack` (the new one for the old one and the other way
/// round).
pub(super) fn other_style_id(pack: &str, id: &str) -> Option<&'static str> {
    STYLES
        .iter()
        .filter(|(p, _, _)| *p == pack)
        .find_map(|(_, old, new)| {
            if id == *old {
                Some(*new)
            } else if id == *new {
                Some(*old)
            } else {
                None
            }
        })
}

/// The house files the version 4 layouts name: `(4.1 path, new path)`. An older pack with its own
/// file at the old path keeps winning over the house one.
const HOUSE_FILES: Names = &[
    ("despejado/mascara.svg", "borderless/mask.svg"),
    ("despejado/corona.svg", "borderless/crown.svg"),
    ("despejado/titulo.svg", "borderless/title.svg"),
    ("despejado/cinta.svg", "borderless/ribbon.svg"),
    ("despejado/reglas.svg", "borderless/rules.svg"),
    ("despejado/fr.svg", "borderless/pt.svg"),
    ("extendido/marco.svg", "extended/frame.svg"),
    ("extendido/marco-alto.svg", "extended/frame-tall.svg"),
    ("extendido/cinta.svg", "extended/ribbon.svg"),
    ("extendido/corona.svg", "extended/crown.svg"),
    ("extendido/fr.svg", "extended/pt.svg"),
    ("clasico/marco.svg", "classic/frame.svg"),
    ("clasico/marco-alto.svg", "classic/frame-tall.svg"),
    ("clasico/cinta.svg", "classic/ribbon.svg"),
    ("clasico/corona.svg", "classic/crown.svg"),
    ("clasico/fr.svg", "classic/pt.svg"),
    ("paisaje/franja.svg", "landscape/band.svg"),
    ("layouts/mazmorra.svg", "layouts/dungeon.svg"),
    ("layouts/secuela-arriba.svg", "layouts/aftermath-top.svg"),
    ("layouts/secuela-abajo.svg", "layouts/aftermath-bottom.svg"),
    ("layouts/fusionar.svg", "layouts/fuse.svg"),
    ("layouts/batalla.svg", "layouts/battle.svg"),
    ("layouts/plano.svg", "layouts/plane.svg"),
    ("layouts/plan.svg", "layouts/scheme.svg"),
];

/// The path 4.1 had for a house file.
pub(super) fn old_file(path: &str) -> Option<&'static str> {
    HOUSE_FILES
        .iter()
        .find(|(_, new)| *new == path)
        .map(|(old, _)| *old)
}

/// The name 4.1 had for `new` (for error messages about a pack written with the old ones).
pub(super) fn old_name(names: Names, new: &str) -> &str {
    names
        .iter()
        .find(|(_, n)| *n == new)
        .map_or(new, |(old, _)| *old)
}

/// The version 4 name of `name` as an older pack wrote it. A name that only means something since
/// version 4 meant nothing in that pack (or was its own): it is moved out of the way, so it keeps
/// meaning that.
pub(super) fn upgraded(names: Names, name: &str) -> String {
    if let Some((_, new)) = names.iter().find(|(old, _)| *old == name) {
        (*new).to_string()
    } else if names.iter().any(|(_, new)| *new == name) {
        format!("{name}~")
    } else {
        name.to_string()
    }
}

fn rename_keys<V>(map: &mut BTreeMap<String, V>, names: Names) {
    *map = std::mem::take(map)
        .into_iter()
        .map(|(k, v)| (upgraded(names, &k), v))
        .collect();
}

fn slot(s: &mut FrameSlot) {
    if let Some(role) = &mut s.role {
        *role = upgraded(SLOTS, role);
    }
    if let Some(content) = &mut s.content {
        *content = upgraded(CONTENTS, content);
    }
}

fn slots(map: &mut BTreeMap<String, FrameSlot>) {
    map.values_mut().for_each(slot);
    rename_keys(map, SLOTS);
}

fn layout(l: &mut LayoutDef) {
    if let Some(art) = &mut l.art {
        slot(art);
    }
    slots(&mut l.slots);
}

fn style(s: &mut StyleDef) {
    slot(&mut s.art);
    slots(&mut s.slots);
    s.layouts.values_mut().for_each(layout);
    rename_keys(&mut s.layouts, LAYOUTS);
    for rule in &mut s.layout_rules {
        rule.layout = upgraded(LAYOUTS, &rule.layout);
    }
}

/// Renames the identifiers of a definition of version 1 to 3. Style and variant ids stay: decks
/// store them.
pub(super) fn upgrade(def: &mut PackDef) {
    rename_keys(&mut def.fonts, SLOTS);
    def.styles.values_mut().for_each(style);
    def.layouts.values_mut().for_each(style);
    rename_keys(&mut def.layouts, LAYOUTS);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_names_are_upgraded_and_new_ones_in_old_packs_lose_their_meaning() {
        assert_eq!(upgraded(SLOTS, "titulo"), "title");
        assert_eq!(upgraded(SLOTS, "title"), "title~");
        assert_eq!(upgraded(SLOTS, "other"), "other");
        assert_eq!(upgraded(LAYOUTS, "plan"), "scheme");
        assert_eq!(upgraded(LAYOUTS, "saga"), "saga");
        assert_eq!(upgraded(LAYOUTS, "noBasica"), "noBasica");
    }

    #[test]
    fn no_name_is_in_both_columns() {
        for names in [SLOTS, LAYOUTS, CONTENTS, VARIABLES, GRADIENTS, HOUSE_FILES] {
            for (old, _) in names {
                assert!(names.iter().all(|(_, new)| new != old), "{old}");
            }
        }
    }

    #[test]
    fn renamed_styles_answer_both_ways_and_only_in_their_pack() {
        assert_eq!(other_style_id("balatro", "tierra"), Some("land"));
        assert_eq!(other_style_id("balatro", "land"), Some("tierra"));
        assert_eq!(other_style_id("original", "token"), Some("ficha"));
        assert_eq!(other_style_id("balatro", "ficha"), None);
        assert_eq!(other_style_id("third-party", "tierra"), None);
    }
}
