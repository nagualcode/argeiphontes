//! I Ching 64-Hexagram Oracle (King Wen sequence), paying homage to Akira Rabelais's
//! `i`-key I Ching divination in Argeïphontes Lyre v1.004 (`EasterPram`) [MAN][DESIGN].
//!
//! Each hexagram carries its exact 6-bit binary trigram pattern (bit 0 = bottom line,
//! bit 5 = top line; 1 = solid Yang `━━━`, 0 = broken Yin `━ ━`), King Wen number
//! (1..=64), Chinese romanization, and English title.

#[derive(Clone, Copy, Debug)]
pub struct Hexagram {
    pub number: u8,
    pub lines: u8, // 6 bits: bit 0 = bottom, bit 5 = top (1 = yang, 0 = yin)
    pub pinyin: &'static str,
    pub name: &'static str,
}

/// All 64 King Wen I Ching hexagrams (1-indexed via `hexagram(1..=64)`).
pub const HEXAGRAMS: [Hexagram; 64] = [
    Hexagram { number: 1,  lines: 0b111111, pinyin: "Qian",       name: "The Creative" },
    Hexagram { number: 2,  lines: 0b000000, pinyin: "Kun",        name: "The Receptive" },
    Hexagram { number: 3,  lines: 0b010001, pinyin: "Zhun",       name: "Difficulty at the Beginning" },
    Hexagram { number: 4,  lines: 0b100010, pinyin: "Meng",       name: "Youthful Folly" },
    Hexagram { number: 5,  lines: 0b010111, pinyin: "Xu",         name: "Waiting" },
    Hexagram { number: 6,  lines: 0b111010, pinyin: "Song",       name: "Conflict" },
    Hexagram { number: 7,  lines: 0b000010, pinyin: "Shi",        name: "The Army" },
    Hexagram { number: 8,  lines: 0b010000, pinyin: "Bi",         name: "Holding Together" },
    Hexagram { number: 9,  lines: 0b110111, pinyin: "Xiao Chu",   name: "Small Taming" },
    Hexagram { number: 10, lines: 0b111011, pinyin: "Lu",         name: "Treading" },
    Hexagram { number: 11, lines: 0b000111, pinyin: "Tai",        name: "Peace" },
    Hexagram { number: 12, lines: 0b111000, pinyin: "Pi",         name: "Standstill" },
    Hexagram { number: 13, lines: 0b111101, pinyin: "Tong Ren",   name: "Fellowship" },
    Hexagram { number: 14, lines: 0b101111, pinyin: "Da You",     name: "Great Possession" },
    Hexagram { number: 15, lines: 0b000100, pinyin: "Qian",       name: "Modesty" },
    Hexagram { number: 16, lines: 0b001000, pinyin: "Yu",         name: "Enthusiasm" },
    Hexagram { number: 17, lines: 0b011001, pinyin: "Sui",        name: "Following" },
    Hexagram { number: 18, lines: 0b100110, pinyin: "Gu",         name: "Work on the Decayed" },
    Hexagram { number: 19, lines: 0b000011, pinyin: "Lin",        name: "Approach" },
    Hexagram { number: 20, lines: 0b110000, pinyin: "Guan",       name: "Contemplation" },
    Hexagram { number: 21, lines: 0b101001, pinyin: "Shi He",     name: "Biting Through" },
    Hexagram { number: 22, lines: 0b100101, pinyin: "Bi",         name: "Grace" },
    Hexagram { number: 23, lines: 0b100000, pinyin: "Bo",         name: "Splitting Apart" },
    Hexagram { number: 24, lines: 0b000001, pinyin: "Fu",         name: "Return" },
    Hexagram { number: 25, lines: 0b111001, pinyin: "Wu Wang",    name: "Innocence" },
    Hexagram { number: 26, lines: 0b100111, pinyin: "Da Chu",     name: "Great Taming" },
    Hexagram { number: 27, lines: 0b100001, pinyin: "Yi",         name: "Nourishment" },
    Hexagram { number: 28, lines: 0b011110, pinyin: "Da Guo",     name: "Preponderance of Great" },
    Hexagram { number: 29, lines: 0b010010, pinyin: "Kan",        name: "The Abysmal" },
    Hexagram { number: 30, lines: 0b101101, pinyin: "Li",         name: "The Clinging Fire" },
    Hexagram { number: 31, lines: 0b011100, pinyin: "Xian",       name: "Influence" },
    Hexagram { number: 32, lines: 0b001110, pinyin: "Heng",       name: "Duration" },
    Hexagram { number: 33, lines: 0b111100, pinyin: "Dun",        name: "Retreat" },
    Hexagram { number: 34, lines: 0b001111, pinyin: "Da Zhuang",  name: "Great Power" },
    Hexagram { number: 35, lines: 0b101000, pinyin: "Jin",        name: "Progress" },
    Hexagram { number: 36, lines: 0b000101, pinyin: "Ming Yi",    name: "Darkening of the Light" },
    Hexagram { number: 37, lines: 0b110101, pinyin: "Jia Ren",    name: "The Family" },
    Hexagram { number: 38, lines: 0b101011, pinyin: "Kui",        name: "Opposition" },
    Hexagram { number: 39, lines: 0b010100, pinyin: "Jian",       name: "Obstruction" },
    Hexagram { number: 40, lines: 0b001010, pinyin: "Xie",        name: "Deliverance" },
    Hexagram { number: 41, lines: 0b100011, pinyin: "Sun",        name: "Decrease" },
    Hexagram { number: 42, lines: 0b110001, pinyin: "Yi",         name: "Increase" },
    Hexagram { number: 43, lines: 0b011111, pinyin: "Guai",       name: "Breakthrough" },
    Hexagram { number: 44, lines: 0b111110, pinyin: "Gou",        name: "Coming to Meet" },
    Hexagram { number: 45, lines: 0b011000, pinyin: "Cui",        name: "Gathering Together" },
    Hexagram { number: 46, lines: 0b000110, pinyin: "Sheng",      name: "Pushing Upward" },
    Hexagram { number: 47, lines: 0b011010, pinyin: "Kun",        name: "Oppression" },
    Hexagram { number: 48, lines: 0b010110, pinyin: "Jing",       name: "The Well" },
    Hexagram { number: 49, lines: 0b011101, pinyin: "Ge",         name: "Revolution" },
    Hexagram { number: 50, lines: 0b101110, pinyin: "Ding",       name: "The Cauldron" },
    Hexagram { number: 51, lines: 0b001001, pinyin: "Zhen",       name: "The Arousing Thunder" },
    Hexagram { number: 52, lines: 0b100100, pinyin: "Gen",        name: "Keeping Still" },
    Hexagram { number: 53, lines: 0b110100, pinyin: "Jian",       name: "Development" },
    Hexagram { number: 54, lines: 0b001011, pinyin: "Gui Mei",    name: "The Marrying Maiden" },
    Hexagram { number: 55, lines: 0b001101, pinyin: "Feng",       name: "Abundance" },
    Hexagram { number: 56, lines: 0b101100, pinyin: "Lu",         name: "The Wanderer" },
    Hexagram { number: 57, lines: 0b110110, pinyin: "Xun",        name: "The Gentle Wind" },
    Hexagram { number: 58, lines: 0b011011, pinyin: "Dui",        name: "The Joyous Lake" },
    Hexagram { number: 59, lines: 0b110010, pinyin: "Huan",       name: "Dispersion" },
    Hexagram { number: 60, lines: 0b010011, pinyin: "Jie",        name: "Limitation" },
    Hexagram { number: 61, lines: 0b110011, pinyin: "Zhong Fu",   name: "Inner Truth" },
    Hexagram { number: 62, lines: 0b001100, pinyin: "Xiao Guo",   name: "Small Exceeding" },
    Hexagram { number: 63, lines: 0b010101, pinyin: "Ji Ji",      name: "After Completion" },
    Hexagram { number: 64, lines: 0b101010, pinyin: "Wei Ji",     name: "Before Completion" },
];

#[inline]
pub fn hexagram(num: i64) -> &'static Hexagram {
    let idx = (num.clamp(1, 64) - 1) as usize;
    &HEXAGRAMS[idx]
}

/// Deterministic 64-bit seed derived from a King Wen hexagram.
#[inline]
pub fn hexagram_seed(num: i64) -> u64 {
    let h = hexagram(num);
    ((h.number as u64) << 32) ^ ((h.lines as u64) * 0x9E37_79B9_7F4A_7C15) ^ 0xA86E_1F07_1997
}
