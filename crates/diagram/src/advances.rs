//! How wide a card's title is where no font is at hand: the engine sizes a new card by its title,
//! and only the window lays text out. The advance of each character the table holds is the design's
//! own, Inter's, so a new card fits its title; a shell test holds the table to the font's file and
//! new cards to their titles as drawn.

/// The advances of the characters [`covered`] places, in thousandths of the text's size, rounded
/// up: Inter's regular and semibold faces, the styles a title is set in.
const REGULAR: [u16; COVERED_LEN] = [
    282, 288, 466, 634, 642, 982, 645, 300, 365, 365, 501, 662, 289, 460, 289, 361, 631, 407, 610, 618, 646, 594, 621, 566, 619, 621, 289, 302, 662,
    662, 662, 512, 966, 690, 655, 731, 722, 602, 591, 747, 744, 269, 571, 672, 566, 904, 754, 765, 639, 765, 644, 642, 646, 745, 690, 986, 683, 679,
    629, 365, 361, 365, 472, 457, 323, 562, 613, 572, 613, 584, 371, 614, 592, 243, 243, 549, 243, 876, 591, 600, 613, 613, 377, 528, 328, 592, 563,
    819, 546, 563, 553, 427, 333, 427, 662, 282, 288, 572, 611, 725, 550, 271, 569, 591, 915, 454, 583, 662, 0, 667, 478, 456, 662, 442, 446, 323,
    586, 603, 289, 269, 305, 483, 583, 803, 848, 882, 512, 690, 690, 690, 690, 690, 690, 994, 731, 602, 602, 602, 602, 269, 269, 269, 269, 735, 754,
    765, 765, 765, 765, 765, 662, 765, 745, 745, 745, 745, 679, 636, 617, 562, 562, 562, 562, 562, 562, 918, 572, 584, 584, 584, 584, 243, 243, 243,
    243, 583, 591, 600, 600, 600, 600, 600, 662, 600, 592, 592, 592, 592, 563, 613, 563, 690, 562, 690, 562, 690, 562, 731, 572, 731, 572, 731, 572,
    731, 572, 722, 710, 735, 613, 602, 584, 602, 584, 602, 584, 602, 584, 602, 584, 747, 614, 747, 614, 747, 614, 747, 614, 744, 592, 777, 592, 269,
    243, 269, 243, 269, 243, 269, 243, 269, 243, 840, 485, 571, 243, 672, 549, 526, 566, 243, 566, 243, 566, 340, 563, 360, 595, 243, 754, 591, 754,
    591, 754, 591, 1400, 754, 591, 765, 600, 765, 600, 765, 600, 1005, 1000, 644, 377, 644, 377, 644, 377, 642, 528, 642, 528, 642, 528, 642, 528,
    646, 328, 646, 376, 646, 328, 745, 592, 745, 592, 745, 592, 745, 592, 745, 592, 745, 592, 986, 819, 679, 563, 679, 629, 553, 629, 553, 629, 553,
    315, 602, 602, 842, 579, 731, 642, 269, 269, 571, 1114, 1125, 885, 672, 754, 629, 723, 690, 646, 655, 579, 820, 602, 960, 618, 754, 754, 672,
    749, 904, 744, 765, 744, 639, 731, 646, 629, 829, 683, 721, 701, 958, 973, 817, 883, 650, 731, 1015, 644, 562, 594, 565, 437, 614, 584, 811, 495,
    592, 592, 542, 576, 771, 589, 600, 588, 613, 572, 466, 563, 688, 546, 598, 578, 823, 837, 644, 737, 559, 572, 843, 555, 584, 584, 592, 437, 572,
    528, 243, 243, 243, 925, 897, 592, 542, 592, 563, 588,
];
const SEMIBOLD: [u16; COVERED_LEN] = [
    252, 322, 523, 644, 651, 1005, 663, 326, 374, 374, 540, 673, 319, 466, 319, 379, 660, 423, 624, 637, 667, 613, 640, 577, 641, 640, 319, 330, 673,
    673, 673, 544, 1000, 728, 660, 737, 723, 606, 588, 750, 746, 277, 580, 704, 566, 923, 760, 769, 646, 773, 653, 651, 661, 736, 728, 1021, 720,
    714, 653, 374, 379, 374, 482, 470, 352, 575, 625, 583, 625, 592, 389, 626, 613, 262, 262, 570, 262, 901, 612, 609, 625, 625, 397, 550, 354, 613,
    587, 840, 569, 589, 566, 455, 359, 455, 673, 252, 322, 583, 630, 750, 564, 316, 569, 612, 915, 461, 635, 673, 0, 664, 452, 459, 673, 454, 464,
    352, 615, 601, 319, 333, 324, 488, 635, 832, 870, 908, 544, 728, 728, 728, 728, 728, 728, 1014, 737, 606, 606, 606, 606, 277, 277, 277, 277, 752,
    760, 769, 769, 769, 769, 769, 673, 769, 736, 736, 736, 736, 714, 658, 644, 575, 575, 575, 575, 575, 575, 913, 583, 592, 592, 592, 592, 262, 262,
    262, 262, 594, 612, 609, 609, 609, 609, 609, 673, 609, 613, 613, 613, 613, 589, 625, 589, 728, 575, 728, 575, 728, 575, 737, 583, 737, 583, 737,
    583, 737, 583, 723, 740, 752, 625, 606, 592, 606, 592, 606, 592, 606, 592, 606, 592, 750, 626, 750, 626, 750, 626, 750, 626, 746, 613, 797, 613,
    277, 262, 277, 262, 277, 262, 277, 262, 277, 262, 857, 523, 580, 262, 704, 570, 567, 566, 262, 566, 262, 566, 377, 573, 419, 602, 262, 760, 612,
    760, 612, 760, 612, 1400, 760, 612, 769, 609, 769, 609, 769, 609, 1014, 992, 653, 397, 653, 397, 653, 397, 651, 550, 651, 550, 651, 550, 651,
    550, 661, 354, 661, 420, 661, 354, 736, 613, 736, 613, 736, 613, 736, 613, 736, 613, 736, 613, 1021, 840, 714, 589, 714, 653, 566, 653, 566, 653,
    566, 335, 606, 606, 853, 582, 737, 651, 277, 277, 580, 1117, 1126, 892, 704, 760, 673, 726, 728, 647, 660, 582, 853, 606, 1033, 637, 760, 760,
    704, 750, 923, 746, 769, 746, 646, 737, 661, 673, 834, 720, 752, 706, 979, 1002, 826, 907, 659, 737, 1034, 653, 575, 605, 573, 448, 646, 592,
    847, 511, 613, 613, 570, 595, 798, 611, 609, 605, 625, 583, 496, 589, 748, 569, 637, 594, 848, 871, 667, 784, 580, 583, 859, 570, 592, 592, 613,
    448, 583, 550, 262, 262, 262, 938, 916, 613, 570, 613, 589, 605,
];

/// How many characters the tables hold.
const COVERED_LEN: usize = 415;

/// The place of `c` in the tables: Latin with its accented letters, and Cyrillic; none for a
/// character they do not hold.
fn covered(c: char) -> Option<usize> {
    let (first, before) = match c {
        ' '..='~' => (' ', 0),
        '\u{a0}'..='\u{17f}' => ('\u{a0}', 95),
        '\u{400}'..='\u{45f}' => ('\u{400}', 319),
        _ => return None,
    };
    usize::try_from(u32::from(c).saturating_sub(u32::from(first))).ok().map(|at| at.saturating_add(before))
}

/// The advance of a Chinese, Japanese or Korean character: its full square.
const SQUARE: u16 = 1000;
/// The advance taken for any other character the tables do not hold: the widest letter Inter has.
const WIDEST: u16 = 1400;
/// What Inter's kerning adds at most between an underscore and the next character, and before a
/// `j`. Between letters it takes away far more than it adds, and [`KERNING`] makes up for the rest.
const AFTER_UNDERSCORE: u16 = 34;
const UNDERSCORE_TO_J: u16 = 97;
/// The share a text is widened by for the few pairs of letters Inter sets apart.
const KERNING: f32 = 1.02;

/// The advance of `c`, in thousandths of the text's size, never under what is drawn.
fn advance(c: char, semibold: bool) -> u16 {
    let by_face = |regular: u16, bold: u16| if semibold { bold } else { regular };
    let table = if semibold { &SEMIBOLD } else { &REGULAR };
    match covered(c).and_then(|at| table.get(at)) {
        Some(a) => *a,
        None => match c {
            // An accent written after its letter is drawn over it.
            '\u{300}'..='\u{36f}' => 0,
            // Signs of print, as the tables' letters by the face.
            '‘' | '’' | '‛' => by_face(261, 294),
            '‚' => by_face(242, 273),
            '“' | '”' | '‟' => by_face(441, 507),
            '„' => by_face(421, 480),
            '‐' | '‑' => by_face(359, 422),
            '‹' | '›' => by_face(385, 416),
            '–' => 500,
            '—' => 1000,
            '•' => by_face(563, 504),
            '…' => by_face(865, 957),
            '€' => by_face(667, 679),
            '\u{2e80}'..='\u{9fff}' | '\u{ac00}'..='\u{d7a3}' | '\u{f900}'..='\u{faff}' | '\u{ff00}'..='\u{ff60}' => SQUARE,
            _ => WIDEST,
        },
    }
}

/// Whether the advance of `c` is known, and not only taken to be no wider than the widest letter's.
pub(crate) fn known(c: char) -> bool {
    advance(c, false) != WIDEST || covered(c).is_some()
}

/// How wide `text` is at `size`, regular or semibold: as wide as it is drawn or a little wider,
/// never narrower.
pub(crate) fn width(text: &str, semibold: bool, size: f32) -> f32 {
    each(text.chars(), semibold).sum::<f32>() / 1000.0 * size * KERNING
}

/// How wide the box of a line of `text` is at `size`, regular or semibold: [`width`], but on a long line no more
/// than `most` over its letters' own, as the pairs a font sets apart are few on it.
pub(crate) fn boxed(text: &str, semibold: bool, size: f32, most: f32) -> f32 {
    let wide = width(text, semibold, size);
    wide.min(wide / KERNING + most)
}

/// How many of the first characters of `text` stand within `room` at `size`, regular or semibold, as
/// [`width`] measures them.
pub(crate) fn fitting(text: &[char], semibold: bool, size: f32, room: f32) -> usize {
    let mut taken = 0.0;
    let fits = |wide: &f32| {
        taken += wide;
        taken / 1000.0 * size * KERNING <= room
    };
    each(text.iter().copied(), semibold).take_while(fits).count()
}

/// The width each character of `text` takes, in thousandths of the text's size, what sets it apart from the
/// one before among it.
fn each(text: impl Iterator<Item = char>, semibold: bool) -> impl Iterator<Item = f32> {
    let mut before = None;
    text.map(move |c| {
        let apart = match (before, c) {
            (Some('_'), 'j') => UNDERSCORE_TO_J,
            (Some('_'), _) => AFTER_UNDERSCORE,
            _ => 0,
        };
        before = Some(c);
        f32::from(advance(c, semibold)) + f32::from(apart)
    })
}
