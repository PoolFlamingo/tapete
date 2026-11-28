//! **The fixed words the engine paints**, per design language: that of a
//! leveler's levels and the Fuse reminder.
//!
//! In languages with printed cards they come from real cards on Scryfall
//! (noted alongside). In Romanian, Polish, Dutch and Ukrainian there are no
//! cards: development wrote them and they are marked "no official source".

use super::model::DesignLang;

/// The word of a leveler's ranges ("NIVEL 2-6"). From *Student of
/// Warfare* (ROE) or, in Korean and Traditional Chinese, from *Hexdrinker* (MH1).
pub fn level_word(lang: DesignLang) -> &'static str {
    match lang {
        DesignLang::Es => "NIVEL",
        DesignLang::En => "LEVEL",
        DesignLang::Fr => "NIVEAU",
        DesignLang::De => "STUFE",
        DesignLang::It => "LIVELLO",
        DesignLang::Pt => "NÍVEL",
        DesignLang::Ru => "УРОВЕНЬ",
        DesignLang::Ja => "Lv",
        DesignLang::Ko => "레벨",
        DesignLang::Zhs => "等级",
        DesignLang::Zht => "等級",
        // No official source.
        DesignLang::Ro => "NIVEL",
        DesignLang::Pl => "POZIOM",
        DesignLang::Nl => "NIVEAU",
        DesignLang::Uk => "РІВЕНЬ",
    }
}

/// The language code printed cards have in the footer (`{lang}` in
/// the footer template). Checked in the footer of recent cards of each
/// language on Scryfall (FDN in French, German, Italian and Japanese; CLB in
/// Russian, Korean and Traditional Chinese; ACR in Simplified Chinese).
/// Portuguese could not be seen (Scryfall shows the English image): "PT", like
/// its code. In languages without cards, the ISO code.
///
/// 🛑 Spanish cards say "SP", but here it stays "ES", as before there were
/// more languages: changing it would change every Spanish card already made.
pub fn footer_code(lang: DesignLang) -> &'static str {
    match lang {
        DesignLang::Es => "ES",
        DesignLang::En => "EN",
        DesignLang::Fr => "FR",
        DesignLang::De => "DE",
        DesignLang::It => "IT",
        DesignLang::Pt => "PT",
        DesignLang::Ru => "RU",
        DesignLang::Ja => "JP",
        DesignLang::Ko => "KR",
        DesignLang::Zhs => "CS",
        DesignLang::Zht => "CT",
        DesignLang::Ro => "RO",
        DesignLang::Pl => "PL",
        DesignLang::Nl => "NL",
        DesignLang::Uk => "UK",
    }
}

/// All the level words, to recognize the ranges in the rules text
/// of any language.
pub fn level_words() -> Vec<&'static str> {
    let mut v: Vec<&str> = DesignLang::TODOS.iter().map(|l| level_word(*l)).collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// The Fuse keyword with its reminder. From *Turn // Burn* (GK1)
/// or *Wear // Tear* (DMC, CMR, PIP).
pub fn fuse_reminder(lang: DesignLang) -> &'static str {
    match lang {
        DesignLang::Es => {
            "Fusionar (Puedes lanzar una o las dos mitades de esta carta desde tu mano.)"
        }
        DesignLang::En => "Fuse (You may cast one or both halves of this card from your hand.)",
        DesignLang::Fr => {
            "Fusion (Vous pouvez lancer une ou deux moitiés de cette carte depuis votre main.)"
        }
        DesignLang::De => {
            "Fusion (Du kannst eine oder beide Hälften dieser Karte aus deiner Hand wirken.)"
        }
        DesignLang::It => {
            "Fusione (Puoi lanciare una o entrambe le metà di questa carta dalla tua mano.)"
        }
        DesignLang::Pt => {
            "Fundir (Você pode conjurar uma ou ambas as metades deste card da sua mão.)"
        }
        DesignLang::Ru => {
            "Слияние (Вы можете разыграть одну или обе половины этой карты из вашей руки.)"
        }
        DesignLang::Ja => {
            "融合（あなたはこのカードの片方の半分または両方の半分をあなたの手札から唱えてもよい。）"
        }
        DesignLang::Zhs => "融咒（你可以从你手上单独施放此牌任一边或一同施放两边。）",
        DesignLang::Zht => "融咒（你可以從你手上單獨施放此牌任一邊或一同施放兩邊。）",
        // Scryfall has no cards with Fuse in Korean: no official source.
        DesignLang::Ko => {
            "융합 (당신은 이 카드의 한쪽 또는 양쪽 절반을 당신의 손에서 발동할 수 있다.)"
        }
        // No official source.
        DesignLang::Ro => {
            "Fuziune (Poți lansa una sau ambele jumătăți ale acestei cărți din mâna ta.)"
        }
        DesignLang::Pl => "Fuzja (Możesz rzucić jedną lub obie połówki tej karty ze swojej ręki.)",
        DesignLang::Nl => {
            "Fusie (Je mag een of beide helften van deze kaart vanuit je hand uitspreken.)"
        }
        DesignLang::Uk => {
            "Злиття (Ви можете розіграти одну або обидві половини цієї карти з вашої руки.)"
        }
    }
}

/// The Fuse keyword alone (what comes before the reminder).
pub fn fuse_word(lang: DesignLang) -> &'static str {
    let r = fuse_reminder(lang);
    let end = r.find([' ', '（']).unwrap_or(r.len());
    &r[..end]
}

/// Whether a rules line is the Fuse one, in any language.
pub fn is_fuse_line(line: &str) -> bool {
    DesignLang::TODOS
        .iter()
        .any(|l| line.starts_with(fuse_word(*l)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fuse_word_is_the_first() {
        assert_eq!(fuse_word(DesignLang::Es), "Fusionar");
        assert_eq!(fuse_word(DesignLang::En), "Fuse");
        assert_eq!(fuse_word(DesignLang::Ja), "融合");
        assert_eq!(fuse_word(DesignLang::Zht), "融咒");
        assert!(is_fuse_line("Fusion (Du kannst…)"));
        assert!(is_fuse_line("Fusionar. (Puedes…)"));
        assert!(!is_fuse_line("Destruye la criatura objetivo."));
    }

    #[test]
    fn footer_code_of_each_language() {
        let codes: Vec<&str> = DesignLang::TODOS.iter().map(|l| footer_code(*l)).collect();
        assert_eq!(
            codes,
            [
                "ES", "EN", "FR", "DE", "IT", "PT", "RO", "PL", "NL", "RU", "UK", "JP", "KR", "CS",
                "CT"
            ]
        );
    }

    #[test]
    fn every_language_has_its_words() {
        for l in DesignLang::TODOS {
            assert!(!level_word(l).is_empty());
            assert!(fuse_reminder(l).contains(['(', '（']));
        }
        assert!(level_words().contains(&"STUFE"));
    }
}
