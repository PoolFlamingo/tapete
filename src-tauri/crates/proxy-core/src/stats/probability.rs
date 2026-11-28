//! **Draw probabilities** (hypergeometric distribution): how many lands show up in the
//! opening hand, whether each turn's land drops are reached and with what probability a
//! card (or a role) has been seen by turn N.

/// Opening hand cards.
pub const HAND: u32 = 7;
/// Up to how many extra cards seen it is computed: the hand and 12 draws (turn 12 on the
/// draw, 13 on the play).
pub const DRAWS: u32 = 12;

/// `ln C(n, k)`, adding logarithms (decks have at most a few hundred cards: no gamma is
/// needed).
fn ln_comb(n: u32, k: u32) -> f64 {
    if k > n {
        return f64::NEG_INFINITY;
    }
    let k = k.min(n - k);
    (1..=k)
        .map(|i| f64::from(n - k + i).ln() - f64::from(i).ln())
        .sum()
}

/// P(X = k): `k` successes drawing `n` cards from a deck of `total` with `successes`.
pub fn exact_one(total: u32, successes: u32, n: u32, k: u32) -> f64 {
    let n = n.min(total);
    if k > successes || k > n || n - k > total - successes.min(total) {
        return 0.0;
    }
    (ln_comb(successes, k) + ln_comb(total - successes, n - k) - ln_comb(total, n)).exp()
}

/// P(X ≥ k).
pub fn at_least(total: u32, successes: u32, n: u32, k: u32) -> f64 {
    if k == 0 {
        return 1.0;
    }
    let minus: f64 = (0..k).map(|j| exact_one(total, successes, n, j)).sum();
    (1.0 - minus).clamp(0.0, 1.0)
}

/// P(at least one) with 7, 8, … 7 + `DRAWS` cards seen.
pub fn by_views(total: u32, copies: u32) -> Vec<f64> {
    (0..=DRAWS)
        .map(|i| round_off(at_least(total, copies, HAND + i, 1)))
        .collect()
}

/// Four decimals: what is shown is a percentage with one.
pub fn round_off(p: f64) -> f64 {
    (p * 10_000.0).round() / 10_000.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-4
    }

    #[test]
    fn the_hypergeometric() {
        // 60 cards, 24 lands, hand of 7: P(3 lands) ≈ 30.9 %.
        assert!(
            near(exact_one(60, 24, 7, 3), 0.3087),
            "{}",
            exact_one(60, 24, 7, 3)
        );
        // The probabilities from 0 to 7 add up to 1.
        let sum: f64 = (0..=7).map(|k| exact_one(60, 24, 7, k)).sum();
        assert!(near(sum, 1.0));
        // A 4-of in an opening hand from 60: ≈ 39.9 %.
        assert!(
            near(at_least(60, 4, 7, 1), 0.3995),
            "{}",
            at_least(60, 4, 7, 1)
        );
        // A single copy in 100: 7 %.
        assert!(near(at_least(100, 1, 7, 1), 0.07));
        // No copies, never; all of them, always.
        assert_eq!(at_least(60, 0, 7, 1), 0.0);
        assert!(near(at_least(60, 60, 7, 1), 1.0));
    }

    #[test]
    fn grows_with_views() {
        let v = by_views(99, 1);
        assert_eq!(v.len(), (DRAWS + 1) as usize);
        assert!(v.windows(2).all(|w| w[1] >= w[0]));
    }

    #[test]
    fn more_cards_than_there_are() {
        assert!(near(at_least(5, 1, 7, 1), 1.0));
        assert_eq!(exact_one(5, 2, 7, 3), 0.0);
    }
}
