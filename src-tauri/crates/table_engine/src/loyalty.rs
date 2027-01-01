//! **The loyalty abilities of a planeswalker** (`Action::Loyalty`): what its text says it can do,
//! read when the table is set up (`CardInfo::loyalty_text`), and what using one does.
//!
//! 🛑 The engine does not decide what an ability does: whoever uses it sends the steps the table
//! knows how to do, as ordinary actions (`may_do`), and they are one event and one undo together
//! with the change of loyalty. What the text says and nobody has understood is done by hand.
//!
//! One ability per planeswalker and turn, in its controller's turn (`Card::loyalty_used`). Some
//! cards break that (The Chain Veil, Teferi's emblem): `anyway` says that the player knows.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::action::Action;
use crate::error::Rejection;
use crate::ids::{CardId, PlayerId};
use crate::model::{Card, CardInfo, CardOrigin, Game, ImageRef};

/// The kind of the loyalty counters.
pub const LOYALTY: &str = "loyalty";
/// The most steps of one ability (the longest real one has four).
pub const MAX_STEPS: usize = 8;

/// The loyalty abilities a card has and gives.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LoyaltyText {
    /// Its own ones, of all its faces (`LoyaltyAbility::face`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub own: Vec<LoyaltyAbility>,
    /// "Planeswalkers you control have "[+2]: …"".
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub given: Vec<LoyaltyAbility>,
    /// "Planeswalkers you control aren't put into their owners' graveyards for having 0 loyalty."
    #[serde(default)]
    pub survive_at_zero: bool,
}

impl LoyaltyText {
    pub fn is_empty(&self) -> bool {
        *self == LoyaltyText::default()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LoyaltyAbility {
    pub face: u8,
    /// What it adds to the loyalty (or takes off it); `None` = −X, which is asked.
    pub cost: Option<i32>,
    /// The English text of the ability, without its cost.
    pub text: String,
    /// What the table does by itself, in order.
    pub does: Vec<LoyaltyStep>,
    /// What is left for the player, in English: from the first thing that was not understood.
    pub by_hand: Option<String>,
}

/// One thing an ability does. `n: None` = the X of its cost.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum LoyaltyStep {
    Token {
        n: Option<u32>,
        token: TokenSpec,
    },
    Draw {
        n: Option<u32>,
    },
    Mill {
        n: Option<u32>,
    },
    GainLife {
        n: Option<u32>,
    },
    LoseLife {
        n: Option<u32>,
    },
    /// Each opponent loses life or is dealt damage.
    OpponentsLose {
        n: Option<u32>,
    },
    /// +1/+1 counters on each creature you control.
    CountersOnMine {
        n: Option<u32>,
    },
    ExtraTurn,
    /// One of `CardInfo::offers` of the same card ("Creatures you control get +1/+1…").
    Offer {
        offer: u32,
    },
    /// Looking at the library is a dialog, after the event: always the last step.
    Scry {
        n: Option<u32>,
    },
    Surveil {
        n: Option<u32>,
    },
    /// «Empower Jace 2», like `OfferDoes::Empower`. Here `None` is not the X of the cost but one that
    /// the player counts ("where X is the number of Islands you control"). Catalogue v20.
    Empower {
        n: Option<u32>,
    },
}

/// The token an ability creates, as its text describes it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct TokenSpec {
    pub name: String,
    /// The type line ("Token Creature — Kor Soldier").
    pub kind: String,
    pub power: Option<String>,
    pub toughness: Option<String>,
    pub colors: Vec<char>,
    pub keywords: Vec<String>,
    /// Its card, if the planeswalker's says which one it is (`all_parts`).
    pub scryfall_id: Option<String>,
}

/// The type line of the token of «empower Jace».
const JACE: &str = "Token Planeswalker — Jace";

/// What that token can do, for when there is no card of it at hand.
fn of_jace() -> LoyaltyText {
    let ability = |cost: i32, text: &str, step: LoyaltyStep| LoyaltyAbility {
        face: 0,
        cost: Some(cost),
        text: text.to_string(),
        does: vec![step],
        by_hand: None,
    };
    LoyaltyText {
        own: vec![
            ability(-1, "Surveil 1", LoyaltyStep::Surveil { n: Some(1) }),
            ability(-3, "Draw a card", LoyaltyStep::Draw { n: Some(1) }),
        ],
        ..LoyaltyText::default()
    }
}

impl TokenSpec {
    /// The token of «empower Jace»: a blue Jace planeswalker with "[−1]: Surveil 1" and "[−3]: Draw
    /// a card".
    pub fn jace() -> TokenSpec {
        TokenSpec {
            name: "Jace".to_string(),
            kind: JACE.to_string(),
            colors: vec!['U'],
            ..TokenSpec::default()
        }
    }

    /// That token with `n` loyalty, which it enters with. From a card of it that says nothing (one
    /// drawn by the player) it still has its abilities.
    pub fn with_loyalty(mut origin: CardOrigin, n: u32) -> CardOrigin {
        origin.info.loyalty = Some(n.to_string());
        origin.info.loyalty_text.get_or_insert_with(of_jace);
        origin
    }

    /// The token without an image, when there is no card of it at hand.
    pub fn plain(&self) -> CardOrigin {
        let mut colors = self.colors.clone();
        colors.truncate(6);
        CardOrigin {
            deck_card: String::new(),
            name: self.name.clone(),
            faces: vec![ImageRef::Generic],
            back: ImageRef::Generic,
            scryfall_id: None,
            info: CardInfo {
                kind: Some(self.kind.clone()),
                colors,
                is_creature: self.power.is_some(),
                is_legendary: self.kind.contains("Legendary"),
                power: self.power.clone(),
                toughness: self.toughness.clone(),
                keywords: self.keywords.clone(),
                loyalty_text: (self.kind == JACE).then(of_jace),
                combat_traits: if self.keywords.is_empty() {
                    Vec::new()
                } else {
                    vec![self.keywords.clone()]
                },
                ..CardInfo::default()
            },
        }
    }

    /// Whether this card is that token: the same figures, colours and subtypes. The name may be a
    /// printed one in another language, so it only counts when there is nothing else to tell by.
    pub fn is(&self, o: &CardOrigin) -> bool {
        if self.scryfall_id.is_some() && self.scryfall_id == o.scryfall_id {
            return true;
        }
        let sorted = |c: &[char]| {
            let mut v: Vec<char> = c.iter().copied().filter(|c| *c != 'C').collect();
            v.sort_unstable();
            v
        };
        let kind = o.info.kind.as_deref().unwrap_or_default();
        let front = kind.split(" // ").next().unwrap_or_default();
        let (mine, theirs) = (subtypes(&self.kind), subtypes(front));
        if kind.contains("Emblem") || self.kind.contains("Emblem") {
            return false;
        }
        self.power == o.info.power
            && self.toughness == o.info.toughness
            && sorted(&self.colors) == sorted(&o.info.colors)
            && mine == theirs
            && (!mine.is_empty() || self.name == o.name)
            && self
                .keywords
                .iter()
                .all(|k| o.info.keywords.iter().any(|x| x.eq_ignore_ascii_case(k)))
            && (self.power.is_none() || o.info.keywords.len() == self.keywords.len())
    }
}

/// The subtypes of a type line, in order.
fn subtypes(kind: &str) -> Vec<&str> {
    let mut v: Vec<&str> = kind
        .split_once('—')
        .map(|(_, s)| s.split_whitespace().collect())
        .unwrap_or_default();
    v.sort_unstable();
    v
}

/// The actions an ability may be made of. None of them chooses at random nor looks at anything:
/// that is asked for apart.
pub fn may_do(a: &Action) -> bool {
    matches!(
        a,
        Action::CreateToken { .. }
            | Action::Draw { .. }
            | Action::Mill { .. }
            | Action::Life { .. }
            | Action::LifeToAll { .. }
            | Action::Counter { .. }
            | Action::ExtraTurn { .. }
            | Action::Link { .. }
    )
}

/// Whether this planeswalker can use an ability that changes its loyalty by `change` now.
pub fn can_use(p: &Game, c: &Card, change: i32, anyway: bool) -> Result<(), Rejection> {
    if c.face_down || c.phased_out {
        return Err(Rejection::NotAllowed);
    }
    // Its cost has to be paid whole, whatever else is allowed.
    if change < 0 && loyalty_of(c).saturating_add(change) < 0 {
        return Err(Rejection::NotAllowed);
    }
    if !anyway && c.loyalty_used {
        return Err(Rejection::LoyaltyUsed);
    }
    if !anyway && c.controller != p.turn.active {
        return Err(Rejection::OutOfTurn);
    }
    Ok(())
}

pub fn loyalty_of(c: &Card) -> i32 {
    c.counters.get(LOYALTY).copied().unwrap_or(0)
}

/// Whether the planeswalkers of this player stay at 0 loyalty (Sanctum Lurker).
pub fn survive_at_zero(p: &Game, player: PlayerId) -> bool {
    p.cards.values().any(|c| {
        c.controller == player
            && !c.face_down
            && !c.phased_out
            && c.origin
                .info
                .loyalty_text
                .as_ref()
                .is_some_and(|l| l.survive_at_zero)
            && in_play(p, c.id)
    })
}

fn in_play(p: &Game, id: CardId) -> bool {
    p.location(id).is_some_and(|(z, _)| z.is_battlefield())
}
