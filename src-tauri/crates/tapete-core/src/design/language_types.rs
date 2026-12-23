//! **Type lines without network** in the design languages (Spanish has its
//! own grammar in `draft::spanish_type_line`). They avoid "Land" showing up
//! on a card in Polish when Scryfall does not bring the printed line.
//!
//! So as not to invent a grammar per language (genders, cases), the tables
//! store **whole phrases** per common combination ("Legendary Land",
//! "Basic Land"…) and the most common subtypes. Outside that, `None`: what
//! Scryfall printed prevails, or the English.
//!
//! In languages with printed cards, each phrase comes from a real card on
//! Scryfall (noted alongside; the noun of "Planeswalker" alone, from its
//! legendary form, because there is none without it). Romanian, Polish,
//! Dutch and Ukrainian have no cards: development wrote their tables
//! and they have **no official source**.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

use super::model::DesignLang;

struct TypeTable {
    types: &'static [(&'static str, &'static str)],
    subtypes: &'static [(&'static str, &'static str)],
    /// Between the types and the subtypes (" — "; Chinese, " ～").
    separator: &'static str,
    /// Between two subtypes; `None` if the language changes the order and only
    /// one is known ("Druido Elfo" in Italian).
    union: Option<&'static str>,
    /// Between the last two subtypes, if it is not the joiner (" et " in French).
    last_union: Option<&'static str>,
}

const FR: TypeTable = TypeTable {
    types: &[
        ("Land", "Terrain"),                           // Abandoned Campground (DSK 255)
        ("Legendary Land", "Terrain légendaire"),      // Academy Ruins (DRC 58)
        ("Creature", "Créature"),                      // Aarakocra Sneak (CLB 54)
        ("Legendary Creature", "Créature légendaire"), // Aatchik, Emerald Radian (DFT 187)
        ("Artifact", "Artefact"),                      // Abandoned Sarcophagus (C20 236)
        ("Legendary Artifact", "Artefact légendaire"), // Ace's Baseball Bat (WHO 170)
        ("Enchantment", "Enchantement"),               // Abiding Grace (MH2 1)
        ("Legendary Enchantment", "Enchantement légendaire"), // The Sibsig Ceremony (TDM 340)
        ("Instant", "Éphémère"),                       // Abandon Reason (J25 513)
        ("Legendary Instant", "Éphémère légendaire"),  // Isildur's Fateful Strike (LTR 356)
        ("Sorcery", "Rituel"),                         // Abandon the Post (MID 127)
        ("Legendary Sorcery", "Rituel légendaire"),    // Urza's Ruinous Blast (CMM 842)
        ("Planeswalker", "Planeswalker"),
        ("Legendary Planeswalker", "Planeswalker légendaire"), // Kaya, Geist Hunter (TDC 294)
        ("Battle", "Bataille"),                                // Invasion of Alara (MOM 230)
        ("Plane", "Plan"),           // Stormcage Containment Facility (WHO 600)
        ("Phenomenon", "Phénomène"), // Fixed Point in Time (WHO 582)
        ("Scheme", "Machination"),   // Your Plans Mean Nothing (DSC 367)
        ("Basic Land", "Terrain de base"), // Forest (TDM 291)
    ],
    subtypes: &[
        ("Plains", "plaine"),        // Plains (TDM 287)
        ("Island", "île"),           // Island (TDM 288)
        ("Swamp", "marais"),         // Swamp (TDM 289)
        ("Mountain", "montagne"),    // Mountain (TDM 290)
        ("Forest", "forêt"),         // Forest (TDM 291)
        ("Equipment", "équipement"), // Adaptive Omnitool (DRC 16)
        ("Vehicle", "véhicule"),     // Cultivator's Caravan (DRC 127)
        ("Treasure", "trésor"),      // Glittering Stockpile (OTC 167)
        ("Clue", "indice"),          // Found Footage (DSK 246)
        ("Food", "nourriture"),      // Heaped Harvest (BLB 175)
        ("Aura", "aura"),            // Shiny Impetus (TDC 231)
        ("Saga", "saga"),            // Thunder of Unity (TDM 391)
        ("Class", "classe"),         // Wizard Class (BLC 112)
        ("Shrine", "reliquaire"),    // Go-Shintai of Boundless Vigor (NEO 187)
        ("Lesson", "leçon"),         // Basic Conjuration (STX 315)
        ("Trap", "piège"),           // Mindbreak Trap (OTP 12)
    ],
    separator: " — ",
    // Llanowar Elves: «Créature — elfe et druide».
    union: Some(", "),
    last_union: Some(" et "),
};

const DE: TypeTable = TypeTable {
    types: &[
        ("Land", "Land"),                              // Abandoned Campground (DSK 255)
        ("Legendary Land", "Legendäres Land"),         // Academy Ruins (DRC 58)
        ("Creature", "Kreatur"),                       // Aarakocra Sneak (CLB 54)
        ("Legendary Creature", "Legendäre Kreatur"),   // Aatchik, Emerald Radian (DFT 187)
        ("Artifact", "Artefakt"),                      // Abandoned Sarcophagus (C20 236)
        ("Legendary Artifact", "Legendäres Artefakt"), // Ace's Baseball Bat (WHO 170)
        ("Enchantment", "Verzauberung"),               // from the legendary one
        ("Legendary Enchantment", "Legendäre Verzauberung"), // The Sibsig Ceremony (TDM 340)
        ("Instant", "Spontanzauber"),                  // Abandon Reason (J25 513)
        ("Legendary Instant", "Legendärer Spontanzauber"), // Isildur's Fateful Strike (LTR 356)
        ("Sorcery", "Hexerei"),                        // Abandon Hope (TMP 107)
        ("Legendary Sorcery", "Legendäre Hexerei"),    // Urza's Ruinous Blast (CMM 842)
        ("Planeswalker", "Planeswalker"),
        ("Legendary Planeswalker", "Legendärer Planeswalker"), // Kaya, Geist Hunter (TDC 294)
        ("Battle", "Schlacht"),                                // Invasion of Alara (MOM 230)
        ("Plane", "Welt"),              // Stormcage Containment Facility (WHO 600)
        ("Phenomenon", "Phänomen"),     // Fixed Point in Time (WHO 582)
        ("Scheme", "Komplott"),         // Your Plans Mean Nothing (DSC 367)
        ("Basic Land", "Standardland"), // Forest (TDM 291)
    ],
    subtypes: &[
        ("Plains", "Ebene"),         // Plains (TDM 287)
        ("Island", "Insel"),         // Island (TDM 288)
        ("Swamp", "Sumpf"),          // Swamp (TDM 289)
        ("Mountain", "Gebirge"),     // Mountain (TDM 290)
        ("Forest", "Wald"),          // Forest (TDM 291)
        ("Equipment", "Ausrüstung"), // Accorder's Shield (M14 204)
        ("Vehicle", "Fahrzeug"),     // Cultivator's Caravan (DRC 127)
        ("Treasure", "Schatz"),      // Glittering Stockpile (OTC 167)
        ("Clue", "Hinweis"),         // Found Footage (DSK 246)
        ("Food", "Speise"),          // Heaped Harvest (BLB 175)
        ("Aura", "Aura"),            // Shiny Impetus (TDC 231)
        ("Saga", "Sage"),            // Thunder of Unity (TDM 391)
        ("Class", "Klasse"),         // Wizard Class (BLC 112)
        ("Shrine", "Schrein"),       // Go-Shintai of Boundless Vigor (NEO 187)
        ("Lesson", "Lektion"),       // Basic Conjuration (STX 315)
        ("Trap", "Falle"),           // Mindbreak Trap (OTP 12)
    ],
    separator: " — ",
    // Llanowar Elves: «Kreatur — Elf, Druide».
    union: Some(", "),
    last_union: None,
};

const IT: TypeTable = TypeTable {
    types: &[
        ("Land", "Terra"),                               // Abandoned Campground (DSK 255)
        ("Legendary Land", "Terra Leggendaria"),         // Academy Ruins (DRC 58)
        ("Creature", "Creatura"),                        // Aarakocra Sneak (CLB 54)
        ("Legendary Creature", "Creatura Leggendaria"),  // Aatchik, Emerald Radian (DFT 187)
        ("Artifact", "Artefatto"),                       // Abandoned Sarcophagus (C20 236)
        ("Legendary Artifact", "Artefatto Leggendario"), // Mox Jasper (TDM 325)
        ("Enchantment", "Incantesimo"),                  // Abiding Grace (MH2 1)
        ("Legendary Enchantment", "Incantesimo Leggendario"), // The Sibsig Ceremony (TDM 340)
        ("Instant", "Istantaneo"),                       // Abandon Reason (J25 513)
        ("Legendary Instant", "Istantaneo Leggendario"), // Isildur's Fateful Strike (LTR 91)
        ("Sorcery", "Stregoneria"),                      // Abandon the Post (MID 127)
        ("Legendary Sorcery", "Stregoneria Leggendaria"), // Yawgmoth's Vile Offering (MOC 271)
        ("Planeswalker", "Planeswalker"),
        ("Legendary Planeswalker", "Planeswalker Leggendario"), // Kaya, Geist Hunter (TDC 294)
        ("Battle", "Battaglia"),                                // Invasion of Alara (MOM 230)
        ("Plane", "Piano"),                                     // Undercity Reaches (MOC 163)
        ("Phenomenon", "Fenomeno"),                             // Spatial Merging (MOC 158)
        ("Scheme", "Intrigo"),                                  // Your Plans Mean Nothing (DSC 367)
        ("Basic Land", "Terra Base"),                           // Forest (TDM 286)
    ],
    subtypes: &[
        ("Plains", "Pianura"),            // Plains (TDM 278)
        ("Island", "Isola"),              // Island (TDM 280)
        ("Swamp", "Palude"),              // Swamp (TDM 282)
        ("Mountain", "Montagna"),         // Mountain (TDM 284)
        ("Forest", "Foresta"),            // Forest (TDM 286)
        ("Equipment", "Equipaggiamento"), // Swiftfoot Boots (TDC 328)
        ("Vehicle", "Veicolo"),           // Cultivator's Caravan (DRC 127)
        ("Treasure", "Tesoro"),           // Buried Treasure (LCI 246)
        ("Clue", "Indizio"),              // Found Footage (DSK 246)
        ("Food", "Cibo"),                 // Heaped Harvest (BLB 175)
        ("Aura", "Aura"),                 // Shiny Impetus (TDC 231)
        ("Saga", "Saga"),                 // Thunder of Unity (TDM 391)
        ("Class", "Classe"),              // Innkeeper's Talent (BLB 180)
        ("Shrine", "Santuario"),          // Go-Shintai of Boundless Vigor (NEO 187)
        ("Lesson", "Lezione"),            // Basic Conjuration (STX 315)
        ("Trap", "Trappola"),             // Mindbreak Trap (OTP 12)
    ],
    separator: " — ",
    // Llanowar Elves: «Creatura — Druido Elfo» (the order changes).
    union: None,
    last_union: None,
};

const PT: TypeTable = TypeTable {
    types: &[
        ("Land", "Terreno"),                                // Wooded Foothills (MH3 441)
        ("Legendary Land", "Terreno Lendário"),             // Phyrexian Tower (MH3 355)
        ("Creature", "Criatura"),                           // Grizzled Leotau (PLST ARB-69)
        ("Legendary Creature", "Criatura Lendária"),        // Rosheen, Roaring Prophet (MH3 434)
        ("Artifact", "Artefato"),                           // Unstable Amulet (MH3 421)
        ("Legendary Artifact", "Artefato Lendário"),        // Mindslaver (OTP 63)
        ("Enchantment", "Encantamento"),                    // Primal Prayers (MH3 429)
        ("Legendary Enchantment", "Encantamento Lendário"), // Necrodominance (MH3 411)
        ("Instant", "Mágica Instantânea"),                  // Flusterstorm (MH3 496)
        ("Legendary Instant", "Mágica Instantânea Lendária"), // Isildur's Fateful Strike (LTR 91)
        ("Sorcery", "Feitiço"),                             // Flare of Cultivation (MH3 425)
        ("Legendary Sorcery", "Feitiço Lendário"),          // Yawgmoth's Vile Offering (MOC 271)
        ("Planeswalker", "Planeswalker"),
        ("Legendary Planeswalker", "Planeswalker Lendário"), // Oko, Thief of Crowns (OTP 50)
        ("Battle", "Batalha"),                               // Invasion of Alara (MOM 230)
        ("Plane", "Plano"),                                  // Undercity Reaches (MOC 163)
        ("Phenomenon", "Fenômeno"),                          // Spatial Merging (MOC 158)
        ("Basic Land", "Terreno Básico"),                    // Forest (MH3 319)
    ],
    subtypes: &[
        ("Plains", "Planície"),       // Plains (MH3 311)
        ("Island", "Ilha"),           // Island (MH3 313)
        ("Swamp", "Pântano"),         // Swamp (MH3 315)
        ("Mountain", "Montanha"),     // Mountain (MH3 317)
        ("Forest", "Floresta"),       // Forest (MH3 319)
        ("Equipment", "Equipamento"), // Meteoric Mace (MH3 283)
        ("Vehicle", "Veículo"),       // Dreadmobile (MH3 87)
        ("Treasure", "Tesouro"),      // Buried Treasure (LCI 246)
        ("Clue", "Pista"),            // Esoteric Duplicator (BIG 5)
        ("Food", "Comida"),           // Three Bowls of Porridge (WOE 253)
        ("Aura", "Aura"),             // Lion Umbra (MH3 426)
        ("Saga", "Saga"),             // The Hunger Tide Rises (MH3 158)
        ("Class", "Classe"),          // Artificer Class (CLB 663)
        ("Shrine", "Sacrário"),       // Go-Shintai of Boundless Vigor (NEO 187)
        ("Lesson", "Lição"),          // Spirit Summoning (STX 236)
        ("Trap", "Armadilha"),        // Mindbreak Trap (OTP 12)
    ],
    separator: " — ",
    // Llanowar Elves: «Criatura — Elfo Druida».
    union: Some(" "),
    last_union: None,
};

const RU: TypeTable = TypeTable {
    types: &[
        ("Land", "Земля"),                               // Windbrisk Heights (CLB 930)
        ("Legendary Land", "Легендарная Земля"),         // Kher Keep (CLB 899)
        ("Creature", "Существо"),                        // Elder Brain (CLB 936)
        ("Legendary Creature", "Легендарное Существо"),  // Niv-Mizzet, Parun (CLB 851)
        ("Artifact", "Артефакт"),                        // Thought Vessel (CLB 879)
        ("Legendary Artifact", "Легендарный Артефакт"),  // Luxior, Giada's Gift (SNC 240)
        ("Enchantment", "Чары"),                         // Firja's Retribution (CLB 846)
        ("Legendary Enchantment", "Легендарные Чары"),   // Passionate Archaeologist (CLB 656)
        ("Instant", "Мгновенное заклинание"),            // Memory Plunder (CLB 849)
        ("Sorcery", "Волшебство"),                       // Extract from Darkness (CLB 844)
        ("Legendary Sorcery", "Легендарное Волшебство"), // Jaya's Immolating Inferno (CMR 415)
        ("Planeswalker", "Planeswalker"),
        ("Legendary Planeswalker", "Легендарный Planeswalker"), // Xenagos, the Reveler (CLB 853)
        ("Basic Land", "Базовая Земля"),                        // Forest (CLB 470)
    ],
    subtypes: &[
        ("Plains", "Равнина"),       // Plains (CLB 454)
        ("Island", "Остров"),        // Island (CLB 458)
        ("Swamp", "Болото"),         // Swamp (CLB 462)
        ("Mountain", "Гора"),        // Mountain (CLB 466)
        ("Forest", "Лес"),           // Forest (CLB 470)
        ("Equipment", "Снаряжение"), // Skullclamp (CLB 870)
        ("Vehicle", "Машина"),       // Nautiloid Ship (CLB 373)
        ("Treasure", "Клад"),        // Dire Mimic (CLB 310)
        ("Clue", "Улика"),           // Agent's Toolkit (NCC 66)
        ("Food", "Еда"),             // Golden Egg (ELD 220)
        ("Aura", "Аура"),            // Endless Evil (CLB 665)
        ("Saga", "Сага"),            // Firja's Retribution (CLB 846)
        ("Class", "Класс"),          // Artificer Class (CLB 663)
        ("Shrine", "Святыня"),       // Go-Shintai of Boundless Vigor (NEO 187)
        ("Lesson", "Урок"),          // Spirit Summoning (STX 236)
        ("Trap", "Ловушка"),         // Whiplash Trap (C20 127)
    ],
    separator: " — ",
    // Llanowar Elves: «Существо — Эльф Друид».
    union: Some(" "),
    last_union: None,
};

const JA: TypeTable = TypeTable {
    types: &[
        ("Land", "土地"),                                 // Abandoned Campground (DSK 255)
        ("Legendary Land", "伝説の土地"),                 // Academy Ruins (DRC 58)
        ("Creature", "クリーチャー"),                     // Aarakocra Sneak (CLB 54)
        ("Legendary Creature", "伝説のクリーチャー"),     // Aatchik, Emerald Radian (DFT 187)
        ("Artifact", "アーティファクト"),                 // Abandoned Sarcophagus (C20 236)
        ("Legendary Artifact", "伝説のアーティファクト"), // Ace's Baseball Bat (WHO 170)
        ("Enchantment", "エンチャント"),                  // Abiding Grace (MH2 1)
        ("Legendary Enchantment", "伝説のエンチャント"),  // The Sibsig Ceremony (TDM 340)
        ("Instant", "インスタント"),                      // Abandon Reason (J25 513)
        ("Legendary Instant", "伝説のインスタント"),      // Isildur's Fateful Strike (LTR 356)
        ("Sorcery", "ソーサリー"),                        // Strategic Betrayal (PWCS 2026-6)
        ("Legendary Sorcery", "伝説のソーサリー"),        // Urza's Ruinous Blast (CMM 842)
        ("Planeswalker", "プレインズウォーカー"),
        ("Legendary Planeswalker", "伝説のプレインズウォーカー"), // The Eternal Wanderer (PW26 4)
        ("Battle", "バトル"),                                     // Invasion of Alara (MOM 230)
        ("Plane", "次元"),          // Stormcage Containment Facility (WHO 600)
        ("Phenomenon", "現象"),     // Fixed Point in Time (WHO 582)
        ("Scheme", "計略"),         // Your Plans Mean Nothing (DSC 367)
        ("Basic Land", "基本土地"), // Forest (TDM 291)
    ],
    subtypes: &[
        ("Plains", "平地"),      // Plains (TDM 287)
        ("Island", "島"),        // Island (TDM 288)
        ("Swamp", "沼"),         // Swamp (TDM 289)
        ("Mountain", "山"),      // Mountain (TDM 290)
        ("Forest", "森"),        // Forest (TDM 291)
        ("Equipment", "装備品"), // Accorder's Shield (M14 204)
        ("Vehicle", "機体"),     // Cultivator's Caravan (DRC 127)
        ("Treasure", "宝物"),    // Glittering Stockpile (OTC 167)
        ("Clue", "手掛かり"),    // Found Footage (DSK 246)
        ("Food", "食物"),        // Heaped Harvest (BLB 175)
        ("Aura", "オーラ"),      // Sheltered by Ghosts (PJSC 2026-1)
        ("Saga", "英雄譚"),      // Thunder of Unity (TDM 391)
        ("Class", "クラス"),     // Wizard Class (BLC 112)
        ("Shrine", "祭殿"),      // Go-Shintai of Boundless Vigor (NEO 187)
        ("Lesson", "講義"),      // Basic Conjuration (STX 315)
        ("Trap", "罠"),          // Mindbreak Trap (OTP 12)
    ],
    separator: " — ",
    // Llanowar Elves: «クリーチャー — エルフ・ドルイド».
    union: Some("・"),
    last_union: None,
};

const KO: TypeTable = TypeTable {
    types: &[
        ("Land", "대지"),                             // Spire Garden (CLB 361)
        ("Legendary Land", "전설적 대지"),            // Baldur's Gate (CLB 345)
        ("Creature", "생물"),                         // Elder Brain (CLB 936)
        ("Legendary Creature", "전설적 생물"),        // Zevlor, Elturel Exile (CLB 441)
        ("Artifact", "마법물체"),                     // Stonespeaker Crystal (CLB 450)
        ("Legendary Artifact", "전설적 마법물체"),    // Luxior, Giada's Gift (SNC 240)
        ("Enchantment", "부여마법"),                  // Legion Loyalty (CLB 371)
        ("Legendary Enchantment", "전설적 부여마법"), // Raised by Giants (CLB 250)
        ("Instant", "순간마법"),                      // Lightning Bolt (CLB 401)
        ("Sorcery", "집중마법"),                      // Fireball (CLB 397)
        ("Legendary Sorcery", "전설적 집중마법"),     // Primevals' Glorious Rebirth (DOM 201)
        ("Planeswalker", "플레인즈워커"),
        ("Legendary Planeswalker", "전설적 플레인즈워커"), // Tasha, the Witch Queen (CLB 364)
        ("Basic Land", "기본 대지"),                       // Forest (CLB 470)
    ],
    subtypes: &[
        ("Plains", "들"),      // Plains (CLB 454)
        ("Island", "섬"),      // Island (CLB 458)
        ("Swamp", "늪"),       // Swamp (CLB 462)
        ("Mountain", "산"),    // Mountain (CLB 466)
        ("Forest", "숲"),      // Forest (CLB 470)
        ("Equipment", "장비"), // Cloak of the Bat (CLB 443)
        ("Vehicle", "탑승물"), // Nautiloid Ship (CLB 373)
        ("Treasure", "보물"),  // Dire Mimic (CLB 310)
        ("Food", "음식"),      // Golden Egg (ELD 220)
        ("Aura", "마법진"),    // Predatory Impetus (CLB 249)
        ("Saga", "서사시"),    // Waking the Trolls (KHM 234)
        ("Class", "직업"),     // Sorcerer Class (AFR 233)
        ("Shrine", "성지"),    // Go-Shintai of Boundless Vigor (NEO 187)
        ("Lesson", "수업"),    // Spirit Summoning (STX 236)
    ],
    separator: " — ",
    // Llanowar Elves: «생물 — 엘프 드루이드».
    union: Some(" "),
    last_union: None,
};

const ZHS: TypeTable = TypeTable {
    types: &[
        ("Land", "地"),                        // Brotherhood Headquarters (ACR 266)
        ("Legendary Land", "传奇地"),          // Abstergo Entertainment (ACR 265)
        ("Creature", "生物"),                  // Palazzo Archers (ACR 222)
        ("Legendary Creature", "传奇生物"),    // Sokrates, Athenian Teacher (ACR 250)
        ("Artifact", "神器"),                  // Hidden Blade (ACR 307)
        ("Legendary Artifact", "传奇神器"),    // Yggdrasil, Rebirth Engine (ACR 264)
        ("Enchantment", "结界"),               // Bleeding Effect (ACR 232)
        ("Legendary Enchantment", "传奇结界"), // Necrodominance (MH3 411)
        ("Instant", "瞬间"),                   // Terminate (ACR 251)
        ("Legendary Instant", "传奇瞬间"),     // Isildur's Fateful Strike (LTR 356)
        ("Sorcery", "法术"),                   // Reconstruct History (ACR 245)
        ("Legendary Sorcery", "传奇法术"),     // Yawgmoth's Vile Offering (MOC 271)
        ("Planeswalker", "鹏洛客"),
        ("Legendary Planeswalker", "传奇鹏洛客"), // Oko, Thief of Crowns (OTP 50)
        ("Battle", "战役"),                       // Invasion of Alara (MOM 230)
        ("Plane", "时空"),                        // Undercity Reaches (MOC 163)
        ("Phenomenon", "异象"),                   // Spatial Merging (MOC 158)
        ("Basic Land", "基本地"),                 // Forest (ACR 110)
    ],
    subtypes: &[
        ("Plains", "平原"),    // Plains (ACR 102)
        ("Island", "海岛"),    // Island (ACR 104)
        ("Swamp", "沼泽"),     // Swamp (ACR 106)
        ("Mountain", "山脉"),  // Mountain (ACR 108)
        ("Forest", "树林"),    // Forest (ACR 110)
        ("Equipment", "武具"), // Hidden Blade (ACR 307)
        ("Vehicle", "载具"),   // Adrestia (ACR 252)
        ("Treasure", "珍宝"),  // Glittering Stockpile (OTC 167)
        ("Clue", "线索"),      // Esoteric Duplicator (BIG 70)
        ("Food", "食品"),      // Three Bowls of Porridge (WOE 253)
        ("Aura", "灵气"),      // Amphibian Downpour (MH3 449)
        ("Saga", "传纪"),      // The Aesir Escape Valhalla (ACR 39)
        ("Class", "职业"),     // Artificer Class (CLB 663)
        ("Shrine", "祭祠"),    // Go-Shintai of Boundless Vigor (NEO 187)
        ("Lesson", "课程"),    // Spirit Summoning (STX 236)
        ("Trap", "陷阱"),      // Mindbreak Trap (OTP 12)
    ],
    // Llanowar Elves: «生物 ～妖精／德鲁伊».
    separator: " ～",
    union: Some("／"),
    last_union: None,
};

const ZHT: TypeTable = TypeTable {
    types: &[
        ("Land", "地"),                        // Windbrisk Heights (CLB 930)
        ("Legendary Land", "傳奇地"),          // Kher Keep (CLB 899)
        ("Creature", "生物"),                  // Elder Brain (CLB 936)
        ("Legendary Creature", "傳奇生物"),    // Niv-Mizzet, Parun (CLB 851)
        ("Artifact", "神器"),                  // Thought Vessel (CLB 879)
        ("Legendary Artifact", "傳奇神器"),    // Luxior, Giada's Gift (SNC 240)
        ("Enchantment", "結界"),               // Firja's Retribution (CLB 846)
        ("Legendary Enchantment", "傳奇結界"), // Passionate Archaeologist (CLB 656)
        ("Instant", "瞬間"),                   // Memory Plunder (CLB 849)
        ("Sorcery", "巫術"),                   // Extract from Darkness (CLB 844)
        ("Legendary Sorcery", "傳奇巫術"),     // Jaya's Immolating Inferno (CMR 415)
        ("Planeswalker", "鵬洛客"),
        ("Legendary Planeswalker", "傳奇鵬洛客"), // Xenagos, the Reveler (CLB 853)
        ("Basic Land", "基本地"),                 // Forest (CLB 470)
    ],
    subtypes: &[
        ("Plains", "平原"),    // Plains (CLB 454)
        ("Island", "海島"),    // Island (CLB 458)
        ("Swamp", "沼澤"),     // Swamp (CLB 462)
        ("Mountain", "山脈"),  // Mountain (CLB 466)
        ("Forest", "樹林"),    // Forest (CLB 470)
        ("Equipment", "武具"), // Skullclamp (CLB 870)
        ("Vehicle", "載具"),   // Nautiloid Ship (CLB 373)
        ("Treasure", "珍寶"),  // Dire Mimic (CLB 310)
        ("Clue", "線索"),      // Agent's Toolkit (NCC 66)
        ("Food", "食品"),      // Golden Egg (ELD 220)
        ("Aura", "靈氣"),      // Endless Evil (CLB 665)
        ("Saga", "傳紀"),      // Firja's Retribution (CLB 846)
        ("Class", "職業"),     // Artificer Class (CLB 663)
        ("Shrine", "祭祠"),    // Go-Shintai of Boundless Vigor (NEO 187)
        ("Lesson", "課程"),    // Spirit Summoning (STX 236)
    ],
    // Llanowar Elves: «生物 ～妖精／德魯伊».
    separator: " ～",
    union: Some("／"),
    last_union: None,
};

// ── No official source (there are no printed cards in these languages) ─────

const RO: TypeTable = TypeTable {
    types: &[
        ("Land", "Teren"),
        ("Legendary Land", "Teren legendar"),
        ("Creature", "Creatură"),
        ("Legendary Creature", "Creatură legendară"),
        ("Artifact", "Artefact"),
        ("Legendary Artifact", "Artefact legendar"),
        ("Enchantment", "Farmec"),
        ("Legendary Enchantment", "Farmec legendar"),
        ("Instant", "Instantaneu"),
        ("Legendary Instant", "Instantaneu legendar"),
        ("Sorcery", "Vrajă"),
        ("Legendary Sorcery", "Vrajă legendară"),
        ("Planeswalker", "Planeswalker"),
        ("Legendary Planeswalker", "Planeswalker legendar"),
        ("Battle", "Bătălie"),
        ("Plane", "Plan"),
        ("Phenomenon", "Fenomen"),
        ("Scheme", "Uneltire"),
        ("Basic Land", "Teren de bază"),
    ],
    subtypes: &[
        ("Plains", "Câmpie"),
        ("Island", "Insulă"),
        ("Swamp", "Mlaștină"),
        ("Mountain", "Munte"),
        ("Forest", "Pădure"),
        ("Equipment", "Echipament"),
        ("Vehicle", "Vehicul"),
        ("Treasure", "Comoară"),
        ("Clue", "Indiciu"),
        ("Food", "Hrană"),
        ("Blood", "Sânge"),
        ("Gold", "Aur"),
        ("Aura", "Aură"),
        ("Saga", "Saga"),
        ("Class", "Clasă"),
        ("Curse", "Blestem"),
        ("Shrine", "Altar"),
        ("Lesson", "Lecție"),
        ("Trap", "Capcană"),
    ],
    separator: " — ",
    union: Some(" "),
    last_union: None,
};

const PL: TypeTable = TypeTable {
    types: &[
        ("Land", "Kraina"),
        ("Legendary Land", "Legendarna kraina"),
        ("Creature", "Stwór"),
        ("Legendary Creature", "Legendarny stwór"),
        ("Artifact", "Artefakt"),
        ("Legendary Artifact", "Legendarny artefakt"),
        ("Enchantment", "Zaklęcie"),
        ("Legendary Enchantment", "Legendarne zaklęcie"),
        ("Instant", "Czar natychmiastowy"),
        ("Legendary Instant", "Legendarny czar natychmiastowy"),
        ("Sorcery", "Czar"),
        ("Legendary Sorcery", "Legendarny czar"),
        ("Planeswalker", "Planeswalker"),
        ("Legendary Planeswalker", "Legendarny planeswalker"),
        ("Battle", "Bitwa"),
        ("Plane", "Płaszczyzna"),
        ("Phenomenon", "Zjawisko"),
        ("Scheme", "Intryga"),
        ("Basic Land", "Podstawowa kraina"),
    ],
    subtypes: &[
        ("Plains", "Równina"),
        ("Island", "Wyspa"),
        ("Swamp", "Bagno"),
        ("Mountain", "Góra"),
        ("Forest", "Las"),
        ("Equipment", "Ekwipunek"),
        ("Vehicle", "Pojazd"),
        ("Treasure", "Skarb"),
        ("Clue", "Trop"),
        ("Food", "Jedzenie"),
        ("Blood", "Krew"),
        ("Gold", "Złoto"),
        ("Aura", "Aura"),
        ("Saga", "Saga"),
        ("Class", "Klasa"),
        ("Curse", "Klątwa"),
        ("Shrine", "Kapliczka"),
        ("Lesson", "Lekcja"),
        ("Trap", "Pułapka"),
    ],
    separator: " — ",
    union: Some(" "),
    last_union: None,
};

const NL: TypeTable = TypeTable {
    types: &[
        ("Land", "Land"),
        ("Legendary Land", "Legendarisch land"),
        ("Creature", "Wezen"),
        ("Legendary Creature", "Legendarisch wezen"),
        ("Artifact", "Artefact"),
        ("Legendary Artifact", "Legendarisch artefact"),
        ("Enchantment", "Betovering"),
        ("Legendary Enchantment", "Legendarische betovering"),
        ("Instant", "Instant"),
        ("Legendary Instant", "Legendarische instant"),
        ("Sorcery", "Tovenarij"),
        ("Legendary Sorcery", "Legendarische tovenarij"),
        ("Planeswalker", "Planeswalker"),
        ("Legendary Planeswalker", "Legendarische planeswalker"),
        ("Battle", "Strijd"),
        ("Plane", "Vlak"),
        ("Phenomenon", "Fenomeen"),
        ("Scheme", "Komplot"),
        ("Basic Land", "Basisland"),
    ],
    subtypes: &[
        ("Plains", "Vlakte"),
        ("Island", "Eiland"),
        ("Swamp", "Moeras"),
        ("Mountain", "Berg"),
        ("Forest", "Bos"),
        ("Equipment", "Uitrusting"),
        ("Vehicle", "Voertuig"),
        ("Treasure", "Schat"),
        ("Clue", "Aanwijzing"),
        ("Food", "Voedsel"),
        ("Blood", "Bloed"),
        ("Gold", "Goud"),
        ("Aura", "Aura"),
        ("Saga", "Saga"),
        ("Class", "Klasse"),
        ("Curse", "Vloek"),
        ("Shrine", "Heiligdom"),
        ("Lesson", "Les"),
        ("Trap", "Val"),
    ],
    separator: " — ",
    union: Some(" "),
    last_union: None,
};

const UK: TypeTable = TypeTable {
    types: &[
        ("Land", "Земля"),
        ("Legendary Land", "Легендарна Земля"),
        ("Creature", "Істота"),
        ("Legendary Creature", "Легендарна Істота"),
        ("Artifact", "Артефакт"),
        ("Legendary Artifact", "Легендарний Артефакт"),
        ("Enchantment", "Чари"),
        ("Legendary Enchantment", "Легендарні Чари"),
        ("Instant", "Миттєве закляття"),
        ("Legendary Instant", "Легендарне Миттєве закляття"),
        ("Sorcery", "Чаклунство"),
        ("Legendary Sorcery", "Легендарне Чаклунство"),
        ("Planeswalker", "Planeswalker"),
        ("Legendary Planeswalker", "Легендарний Planeswalker"),
        ("Battle", "Битва"),
        ("Plane", "Площина"),
        ("Phenomenon", "Феномен"),
        ("Scheme", "Задум"),
        ("Basic Land", "Базова Земля"),
    ],
    subtypes: &[
        ("Plains", "Рівнина"),
        ("Island", "Острів"),
        ("Swamp", "Болото"),
        ("Mountain", "Гора"),
        ("Forest", "Ліс"),
        ("Equipment", "Спорядження"),
        ("Vehicle", "Машина"),
        ("Treasure", "Скарб"),
        ("Clue", "Доказ"),
        ("Food", "Їжа"),
        ("Blood", "Кров"),
        ("Gold", "Золото"),
        ("Aura", "Аура"),
        ("Saga", "Сага"),
        ("Class", "Клас"),
        ("Curse", "Прокляття"),
        ("Shrine", "Святиня"),
        ("Lesson", "Урок"),
        ("Trap", "Пастка"),
    ],
    separator: " — ",
    union: Some(" "),
    last_union: None,
};

fn table(lang: DesignLang) -> Option<&'static TypeTable> {
    Some(match lang {
        DesignLang::Fr => &FR,
        DesignLang::De => &DE,
        DesignLang::It => &IT,
        DesignLang::Pt => &PT,
        DesignLang::Ru => &RU,
        DesignLang::Ja => &JA,
        DesignLang::Ko => &KO,
        DesignLang::Zhs => &ZHS,
        DesignLang::Zht => &ZHT,
        DesignLang::Ro => &RO,
        DesignLang::Pl => &PL,
        DesignLang::Nl => &NL,
        DesignLang::Uk => &UK,
        DesignLang::Es | DesignLang::En => return None,
    })
}

/// What Scryfall prints in each language (`scripts/printed-types.mjs`): the
/// whole types part ("Legendary Artifact Creature") and each subtype on its own.
/// It covers every combination of types and supertypes that exists on real
/// cards and almost all subtypes; the hand-written tables above
/// remain for the languages without cards (Romanian, Polish, Dutch, Ukrainian).
#[derive(Default, Deserialize)]
struct PrintedTypes {
    #[serde(default)]
    #[serde(alias = "tipos")]
    types: BTreeMap<String, String>,
    #[serde(default)]
    #[serde(alias = "subtipos")]
    subtypes: BTreeMap<String, String>,
}

#[derive(Default, Deserialize)]
struct PrintedFile {
    #[serde(default)]
    #[serde(alias = "idiomas")]
    languages: BTreeMap<String, PrintedTypes>,
}

fn printed_types(lang: DesignLang) -> Option<&'static PrintedTypes> {
    static FILE: OnceLock<PrintedFile> = OnceLock::new();
    FILE.get_or_init(|| {
        serde_json::from_str(include_str!("../../assets/printed-types.json")).unwrap_or_default()
    })
    .languages
    .get(lang.code())
}

/// Every subtype known in English (`Elf`, `Equipment`…), of the ones Scryfall has printed in some
/// language: one word each.
pub fn subtypes() -> &'static std::collections::BTreeSet<String> {
    static ALL: OnceLock<std::collections::BTreeSet<String>> = OnceLock::new();
    ALL.get_or_init(|| {
        [
            DesignLang::De,
            DesignLang::Es,
            DesignLang::Fr,
            DesignLang::It,
            DesignLang::Ja,
            DesignLang::Pt,
        ]
        .into_iter()
        .filter_map(printed_types)
        .flat_map(|t| t.subtypes.keys())
        .filter(|s| !s.contains(' '))
        .cloned()
        .collect()
    })
}

/// A subtype in `lang`, as printed; `None` if it is not known there.
pub fn subtype_in(en: &str, lang: DesignLang) -> Option<&'static str> {
    printed_types(lang)?.subtypes.get(en).map(String::as_str)
}

/// The English type line of one written in English or in any design language ("Criatura legendaria
/// — Tritón"), tidied: capitals, the long dash and single spaces. A subtype that is not known stays
/// as written. `None` if what comes before the dash is not a known combination of types, so it also
/// tells a type line from any other text.
pub fn english_type_line(line: &str) -> Option<String> {
    let line = line.split_whitespace().collect::<Vec<_>>().join(" ");
    let (types, subs) = split_type_line(&line);
    if types.is_empty() {
        return None;
    }
    let (head, lang) = match english_types(types) {
        Some(h) => (h, None),
        None => {
            let (h, l) = foreign_types().get(&types.to_lowercase())?;
            (h.clone(), Some(*l))
        }
    };
    let subs: Vec<String> = subs
        .split([' ', '·', '・', '/'])
        .filter(|s| !s.is_empty())
        .map(|s| english_subtype(s, lang))
        .collect();
    Some(if subs.is_empty() {
        head
    } else {
        format!("{head} — {}", subs.join(" "))
    })
}

/// What goes before and after the dash (long, short or a hyphen between spaces) or the wave of the
/// Chinese cards.
fn split_type_line(line: &str) -> (&str, &str) {
    for dash in ["—", "–", "―", "～", " - ", " : "] {
        if let Some((a, b)) = line.split_once(dash) {
            return (a.trim(), b.trim());
        }
    }
    (line.trim(), "")
}

/// Supertypes and card types, as they are written before the dash.
const TYPE_WORDS: [(&str, bool); 21] = [
    ("Basic", false),
    ("Legendary", false),
    ("Snow", false),
    ("World", false),
    ("Ongoing", false),
    ("Token", false),
    ("Kindred", true),
    ("Tribal", true),
    ("Artifact", true),
    ("Battle", true),
    ("Conspiracy", true),
    ("Creature", true),
    ("Dungeon", true),
    ("Emblem", true),
    ("Enchantment", true),
    ("Instant", true),
    ("Land", true),
    ("Planeswalker", true),
    ("Plane", true),
    ("Scheme", true),
    ("Sorcery", true),
];

/// The types part in English with its capitals; `None` if a word is not one or no card type is
/// among them.
fn english_types(types: &str) -> Option<String> {
    let mut any = false;
    let mut words = Vec::new();
    for w in types.split_whitespace() {
        let (word, card_type) = TYPE_WORDS.iter().find(|(t, _)| t.eq_ignore_ascii_case(w))?;
        any |= card_type;
        words.push(*word);
    }
    any.then(|| words.join(" "))
}

/// The types part in every other language (lower case) → in English and which language it was.
fn foreign_types() -> &'static BTreeMap<String, (String, DesignLang)> {
    static ALL: OnceLock<BTreeMap<String, (String, DesignLang)>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut m = BTreeMap::new();
        for l in DesignLang::ALL {
            let printed = printed_types(l)
                .into_iter()
                .flat_map(|t| t.types.iter().map(|(k, v)| (k.as_str(), v.as_str())));
            let by_hand = table(l).into_iter().flat_map(|t| t.types.iter().copied());
            for (en, own) in printed.chain(by_hand) {
                // Only what `english_types` also takes.
                if let Some(en) = english_types(en) {
                    m.entry(own.to_lowercase()).or_insert((en, l));
                }
            }
        }
        m
    })
}

/// A subtype in English: with its capitals if it is known, translated if the line was in `lang`
/// and otherwise as it was written.
fn english_subtype(s: &str, lang: Option<DesignLang>) -> String {
    let lower = s.to_lowercase();
    if let Some(l) = lang {
        let printed = printed_types(l).and_then(|t| {
            t.subtypes
                .iter()
                .find(|(_, v)| v.to_lowercase() == lower)
                .map(|(k, _)| k.clone())
        });
        let by_hand = || {
            table(l)?
                .subtypes
                .iter()
                .find(|(_, v)| v.to_lowercase() == lower)
                .map(|(k, _)| k.to_string())
        };
        if let Some(en) = printed.or_else(by_hand) {
            return en;
        }
    }
    subtypes()
        .iter()
        .find(|k| k.to_lowercase() == lower)
        .cloned()
        .unwrap_or_else(|| s.to_string())
}

/// Spanish has no hand-written table (the grammar is in
/// `draft::spanish_type_line`): only how subtypes are joined.
const ES: TypeTable = TypeTable {
    types: &[],
    subtypes: &[],
    separator: " — ",
    // Elfo Druida
    union: Some(" "),
    last_union: None,
};

/// The type line in `lang` (other than English) of an English one, without
/// network. The types come from what Scryfall printed or, if not, from the phrases of
/// the table; an unknown subtype is left in English (better "Créature —
/// Eldrazi" than the whole line untranslated). `None` if the types are unknown.
pub fn type_line_in(en: &str, lang: DesignLang) -> Option<String> {
    let t = if lang == DesignLang::Es {
        &ES
    } else {
        table(lang)?
    };
    let printed = printed_types(lang);
    let (types, subtypes) = match en.split_once('—') {
        Some((a, b)) => (a.trim(), Some(b.trim())),
        None => (en.trim(), None),
    };
    let types = types.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut r = match printed.and_then(|i| i.types.get(&types)) {
        Some(printed_type) => printed_type.clone(),
        None => t.types.iter().find(|(k, _)| *k == types)?.1.to_string(),
    };
    if let Some(sub) = subtypes {
        let words: Vec<&str> = sub
            .split_whitespace()
            .map(|p| {
                t.subtypes
                    .iter()
                    .find(|(k, _)| *k == p)
                    .map(|(_, v)| *v)
                    .or_else(|| printed.and_then(|i| i.subtypes.get(p)).map(String::as_str))
                    .unwrap_or(p)
            })
            .collect();
        let n = words.len();
        let joined = match (n, t.union) {
            (0, _) => return None,
            (1, _) => words[0].to_string(),
            // The language changes the order of the subtypes and it is not known which applies.
            (_, None) => words.join(" "),
            (_, Some(u)) => match t.last_union {
                Some(y) => format!("{}{y}{}", words[..n - 1].join(u), words[n - 1]),
                None => words.join(u),
            },
        };
        r.push_str(t.separator);
        r.push_str(&joined);
    }
    Some(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_language_translates_the_basics() {
        for l in DesignLang::ALL {
            if matches!(l, DesignLang::Es | DesignLang::En) {
                assert!(table(l).is_none());
                continue;
            }
            let t = table(l).unwrap();
            // The combinations that cannot be missing in any of them.
            for k in [
                "Land",
                "Legendary Land",
                "Creature",
                "Legendary Creature",
                "Artifact",
                "Enchantment",
                "Instant",
                "Sorcery",
                "Legendary Planeswalker",
                "Basic Land",
            ] {
                assert!(t.types.iter().any(|(x, _)| *x == k), "{l:?}: missing «{k}»");
            }
            for k in [
                "Plains",
                "Island",
                "Swamp",
                "Mountain",
                "Forest",
                "Equipment",
                "Aura",
            ] {
                assert!(
                    t.subtypes.iter().any(|(x, _)| *x == k),
                    "{l:?}: missing «{k}»"
                );
            }
            assert!(type_line_in("Basic Land — Forest", l).is_some(), "{l:?}");
        }
    }

    #[test]
    fn phrases_and_subtypes() {
        assert_eq!(
            type_line_in("Basic Land — Forest", DesignLang::De).as_deref(),
            Some("Standardland — Wald")
        );
        assert_eq!(
            type_line_in("Legendary Artifact — Equipment", DesignLang::Ja).as_deref(),
            Some("伝説のアーティファクト — 装備品")
        );
        assert_eq!(
            type_line_in("Land — Island Swamp", DesignLang::Fr).as_deref(),
            Some("Terrain — île et marais")
        );
        assert_eq!(
            type_line_in("Land — Island Swamp", DesignLang::De).as_deref(),
            Some("Land — Insel, Sumpf")
        );
        assert_eq!(
            type_line_in("Land — Plains Forest", DesignLang::Zhs).as_deref(),
            Some("地 ～平原／树林")
        );
        // Italian changes the order of the subtypes: with two, they go as they come.
        assert_eq!(
            type_line_in("Land — Island Swamp", DesignLang::It).as_deref(),
            Some("Terra — Isola Palude")
        );
        assert_eq!(
            type_line_in("Sorcery", DesignLang::Pl).as_deref(),
            Some("Czar")
        );
        // Creatures (too many subtypes): the subtype stays in English.
        assert_eq!(
            type_line_in("Creature — Eldrazi", DesignLang::Fr).as_deref(),
            Some("Créature — eldrazi")
        );
        // Mixed types come from what Scryfall printed.
        assert_eq!(
            type_line_in("Artifact Creature — Golem", DesignLang::Fr).as_deref(),
            Some("Créature-artefact — golem")
        );
        // A subtype that no card has on its own stays in English.
        assert_eq!(
            type_line_in("Creature — Xyzzy", DesignLang::Fr).as_deref(),
            Some("Créature — Xyzzy")
        );
        assert_eq!(type_line_in("Land", DesignLang::En), None);
    }
}
