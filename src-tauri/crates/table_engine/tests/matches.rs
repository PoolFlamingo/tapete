//! Matches (G6): the score. There is no sideboard between games.

use table_engine::matches::{Match, MatchError};
use table_engine::PlayerId;

const A: PlayerId = PlayerId(0);
const B: PlayerId = PlayerId(1);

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
