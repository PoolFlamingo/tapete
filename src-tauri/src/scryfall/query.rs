//! **The pieces every Scryfall query is made of.**
//!
//! 🛑 Scryfall leaves tokens, emblems and helper cards out of any search that does not say
//! `include:extras`, and answers 404 as if they did not exist: the variants of a Food came out
//! empty. So a query by name never goes without `EXTRAS`.

use super::models::ScryCard;
use tapete_core::model::is_game_piece;

/// Tokens and the like too, but not the art cards (art series) or the Jumpstart pack covers.
pub const EXTRAS: &str = "include:extras -layout:art_series -layout:front_card";

/// The cards with exactly this name (that of one face is enough). Without quotes inside: they
/// would close the query too early.
pub fn exact_name(name: &str) -> String {
    format!("!\"{}\"", name.replace('"', ""))
}

/// What a person typed, ready to add filters after it. With an `or`, in parentheses: otherwise
/// the filters would only go with its last part ("goblin or elf lang:es" is any goblin). Scryfall
/// does not admit display options inside parentheses: with one, as is.
pub fn typed(q: &str) -> String {
    const DISPLAY: [&str; 7] = [
        "order:",
        "direction:",
        "dir:",
        "unique:",
        "prefer:",
        "display:",
        "include:",
    ];
    let q = q.trim();
    let lower = q.to_lowercase();
    let has_or = lower.split_whitespace().any(|w| w == "or");
    if has_or && !DISPLAY.iter().any(|o| lower.contains(o)) {
        format!("({q})")
    } else {
        q.to_string()
    }
}

/// The printings of this very card. A token by its oracle id: there are many different ones with
/// the same name (a 1/1 Spirit with flying and a 4/5 one).
pub fn printings_of(c: &ScryCard) -> String {
    if !is_game_piece(Some(&c.layout), c.type_line.as_deref()) {
        return exact_name(&c.name);
    }
    match &c.oracle_id {
        Some(o) => format!("oracleid:{o} {EXTRAS}"),
        None => format!("{} {EXTRAS}", exact_name(&c.name)),
    }
}

/// First those of the same card (`oracle_id`), then those called exactly that and at the end those
/// that only have a face with that name ("Dinosaur // Treasure" for "Treasure"). Within each
/// group, Scryfall's order.
pub fn sort_exact(cards: &mut [ScryCard], name: &str, oracle_id: Option<&str>) {
    cards.sort_by_key(|c| {
        if oracle_id.is_some() && c.oracle_id.as_deref() == oracle_id {
            0
        } else if c.name.eq_ignore_ascii_case(name) {
            1
        } else {
            2
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn card(v: serde_json::Value) -> ScryCard {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn typed_groups_only_what_needs_it() {
        assert_eq!(typed(" t:goblin c:r "), "t:goblin c:r");
        assert_eq!(typed("goblin or elf"), "(goblin or elf)");
        assert_eq!(typed("goblin OR elf"), "(goblin OR elf)");
        // Scryfall rejects a display option inside parentheses.
        assert_eq!(typed("goblin or elf order:cmc"), "goblin or elf order:cmc");
        // A name with those letters is not an operator.
        assert_eq!(typed("Orcish Lumberjack"), "Orcish Lumberjack");
    }

    #[test]
    fn a_token_is_looked_up_by_what_it_is_and_a_card_by_name() {
        let spirit = card(json!({"id":"s","oracle_id":"o-1","name":"Spirit","layout":"token"}));
        assert_eq!(printings_of(&spirit), format!("oracleid:o-1 {EXTRAS}"));
        let sol = card(json!({"id":"r","oracle_id":"o-2","name":"Sol Ring","layout":"normal"}));
        assert_eq!(printings_of(&sol), "!\"Sol Ring\"");
    }

    #[test]
    fn the_same_token_goes_first() {
        let mut v = vec![
            card(json!({"id":"dfc","oracle_id":"x","name":"Dinosaur // Treasure"})),
            card(json!({"id":"other","oracle_id":"y","name":"Treasure"})),
            card(json!({"id":"same","oracle_id":"z","name":"Treasure"})),
        ];
        sort_exact(&mut v, "treasure", Some("z"));
        let ids: Vec<&str> = v.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["same", "other", "dfc"]);
    }
}
