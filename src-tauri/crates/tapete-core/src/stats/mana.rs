//! **Mana symbols** of a cost (`{2}{W}{U/B}{G/P}{X}`): how many of each color it asks
//! for.

/// The colors in the usual order (WUBRG) and colorless.
pub const COLORS: [&str; 6] = ["W", "U", "B", "R", "G", "C"];

/// What a cost asks for.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Cost {
    /// Symbols of each color, in the order of `COLORS`. A hybrid counts for both colors; a
    /// Phyrexian one, for its own.
    pub pips: [u32; 6],
    /// Has `{X}`.
    pub x: bool,
}

pub fn read(cost: &str) -> Cost {
    let mut c = Cost::default();
    let mut rest = cost;
    while let Some(i) = rest.find('{') {
        let Some(j) = rest[i..].find('}') else {
            break;
        };
        let symbol = &rest[i + 1..i + j];
        for part in symbol.split('/') {
            let part = part.trim().to_ascii_uppercase();
            if part == "X" {
                c.x = true;
            } else if let Some(k) = COLORS.iter().position(|col| *col == part) {
                c.pips[k] += 1;
            }
        }
        rest = &rest[i + j + 1..];
    }
    c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_symbols() {
        assert_eq!(read("{2}{W}{W}").pips, [2, 0, 0, 0, 0, 0]);
        let h = read("{U/B}{G/P}{2/R}{C}");
        assert_eq!(h.pips, [0, 1, 1, 1, 1, 1]);
        assert!(!h.x);
        let x = read("{X}{X}{R}");
        assert!(x.x);
        assert_eq!(x.pips[3], 1);
        // Split cards come with both costs.
        assert_eq!(read("{1}{R} // {1}{U}").pips, [0, 1, 0, 1, 0, 0]);
        assert_eq!(read("").pips, [0; 6]);
    }
}
