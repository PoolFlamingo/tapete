//! Matches (G6): the score and swapping cards with the sideboard.

mod common;

use common::*;
use table_engine::matches::{swap, Match, MatchError};
use table_engine::model::{Game, Zone, ZoneRef};
use table_engine::setup::{initialize, TableSection};
use table_engine::PlayerId;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

fn in_library(p: &Game, j: PlayerId) -> Vec<String> {
    p.zone(&ZoneRef::from(j, Zone::Library))
        .iter()
        .map(|c| p.cards[c].origin.deck_card.clone())
        .collect()
}

fn count(p: &Game, j: PlayerId) -> usize {
    p.zone(&ZoneRef::from(j, Zone::Library)).len() + p.zone(&ZoneRef::from(j, Zone::Hand)).len()
}

fn in_game(p: &Game, j: PlayerId) -> Vec<String> {
    let mut v = in_library(p, j);
    v.extend(
        p.zone(&ZoneRef::from(j, Zone::Hand))
            .iter()
            .map(|c| p.cards[c].origin.deck_card.clone()),
    );
    v
}

#[test]
fn only_1_3_and_5_are_offered() {
    for ok in [1u8, 3, 5] {
        assert!(Match::new_card(ok).is_ok());
    }
    for bad in [0u8, 2, 4, 7] {
        assert_eq!(Match::new_card(bad), Err(MatchError::Duration));
    }
}

#[test]
fn best_of_three_is_won_at_two() {
    let mut e = Match::new_card(3).unwrap();
    assert_eq!(e.needed(), 2);
    // First game in progress: not finished yet.
    let s = e.state(2, None);
    assert_eq!(
        (s.score.clone(), s.plays, s.finished),
        (vec![0, 0], 0, false)
    );
    // It ends: the count already includes the current one, without closing it.
    let s = e.state(2, Some(&[A]));
    assert_eq!((s.score, s.plays, s.finished), (vec![1, 0], 1, false));
    e.close(vec![A]);
    e.close(vec![B]);
    let s = e.state(2, None);
    assert_eq!(s.score, vec![1, 1]);
    assert!(!s.finished);
    // The third, for B: 1–2.
    let s = e.state(2, Some(&[B]));
    assert_eq!(s.score, vec![1, 2]);
    assert!(s.finished);
    assert_eq!(s.winners, vec![B]);
}

#[test]
fn single_game_match_ends_after_the_first() {
    let e = Match::new_card(1).unwrap();
    assert!(!e.state(2, None).finished);
    assert!(e.state(2, Some(&[A])).finished);
}

#[test]
fn drawn_match_ends_when_games_run_out() {
    let mut e = Match::new_card(3).unwrap();
    e.close(vec![]);
    e.close(vec![]);
    let s = e.state(2, Some(&[]));
    assert_eq!(s.score, vec![0, 0]);
    assert!(s.finished);
    assert!(s.winners.is_empty());
}

#[test]
fn a_team_wins_together() {
    let mut e = Match::new_card(3).unwrap();
    e.close(vec![PlayerId(0), PlayerId(1)]);
    let s = e.state(4, Some(&[PlayerId(0), PlayerId(1)]));
    assert_eq!(s.score, vec![2, 2, 0, 0]);
    assert_eq!(s.winners, vec![PlayerId(0), PlayerId(1)]);
}

#[test]
fn loser_starts_the_next_one() {
    assert_eq!(Match::next_first(2, &[A]), Some(B));
    assert_eq!(Match::next_first(2, &[B]), Some(A));
    // A winning team lets the first of those who lost start.
    assert_eq!(
        Match::next_first(4, &[PlayerId(0), PlayerId(1)]),
        Some(PlayerId(2))
    );
    // Draw: at random.
    assert_eq!(Match::next_first(2, &[]), None);
}

#[test]
fn swapping_two_cards_leaves_them_in_next_game_library() {
    let mut d = deck("D0");
    let before: usize = d
        .cards
        .iter()
        .filter(|c| c.section == TableSection::Deck)
        .count();
    // Two come in from the sideboard (one added to the usual one) and two lands go out.
    let mut extra = d
        .cards
        .iter()
        .find(|c| c.section == TableSection::Sideboard)
        .unwrap()
        .clone();
    extra.deck_card = "deck-Pyroblast 2".into();
    extra.origin.deck_card = "deck-Pyroblast 2".into();
    d.cards.push(extra);
    let leaves = vec!["deck-Forest 0".to_string(), "deck-Forest 1".to_string()];
    let enters = vec!["deck-Pyroblast".to_string(), "deck-Pyroblast 2".to_string()];
    swap(&mut d, &leaves, &enters).unwrap();

    let mut cfg = config(2);
    cfg.format = table_engine::format::Format::Constructed;
    cfg.players[0].library_zone = d;
    let p = initialize("p".into(), cfg, 7, 0).unwrap();
    let cards = in_game(&p, A);
    for id in &enters {
        assert!(cards.contains(id), "{id} should be in the deck");
    }
    for id in &leaves {
        assert!(!cards.contains(id), "{id} should be out");
    }
    // The rest stays where it was and the size is the same.
    assert!(cards.contains(&"deck-Forest 2".to_string()));
    assert_eq!(count(&p, A), before);
}

#[test]
fn swap_validates_before_changing_anything() {
    let mut d = deck("D0");
    let original = d.clone();
    let one_item = |s: &str| vec![s.to_string()];
    assert_eq!(
        swap(&mut d, &one_item("deck-Forest 0"), &[]),
        Err(MatchError::Size)
    );
    assert_eq!(
        swap(
            &mut d,
            &one_item("deck-Pyroblast"),
            &one_item("deck-Pyroblast")
        ),
        Err(MatchError::Duplicate("deck-Pyroblast".into()))
    );
    // What goes out has to be in the deck (not in the sideboard, nor be the commander).
    assert!(matches!(
        swap(
            &mut d,
            &one_item("deck-Pyroblast"),
            &one_item("deck-Forest 0")
        ),
        Err(MatchError::NotInDeck(_))
    ));
    assert!(matches!(
        swap(&mut d, &one_item("deck-Yusri"), &one_item("deck-Pyroblast")),
        Err(MatchError::NotInDeck(_))
    ));
    // What comes in has to be in the sideboard.
    assert!(matches!(
        swap(
            &mut d,
            &one_item("deck-Forest 0"),
            &one_item("deck-Forest 1")
        ),
        Err(MatchError::NotInSideboard(_))
    ));
    assert!(matches!(
        swap(&mut d, &one_item("deck-Forest 0"), &one_item("no-existe")),
        Err(MatchError::NotInSideboard(_))
    ));
    // And if one of two fails, none has moved.
    assert!(swap(
        &mut d,
        &["deck-Forest 0".to_string(), "deck-Forest 1".to_string()],
        &["deck-Pyroblast".to_string(), "no-existe".to_string()],
    )
    .is_err());
    assert_eq!(d, original);
}
