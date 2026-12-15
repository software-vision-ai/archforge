//! Reading a scene of Effective contents and wrapping it into rows as wide as the canvas
//! ([`crate::effective_view::flowed`]) once for each scene, width of the canvas and language, not
//! each frame (AR-904, AR-910); and a measurement, not a check, of what it costs at the canvas's
//! limit of 5,000 cards and 5,000 lines, read and wrapped, and kept, beside what reading the
//! scene's cards and lines alone costs. Run that one in a release build with
//! `cargo test -p archforge-ui-egui --release --lib effective_flow -- --ignored --nocapture`.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use archforge_shell_api::effective::{Arranged, Inspection, Key, ResultCard, ResultLine};

/// The most cards and lines one view draws (UML's canvas limits).
const MOST: usize = 5_000;
/// A frame at 60 Hz.
const FRAME: Duration = Duration::from_micros(16_667);

/// A scene of `MOST` cards set out as an arrangement sets them, 40 to a row, and the lines that
/// join them: each card as UML's reads it, with its own key and the words of its origin. It counts
/// the reads of its cards and of its lines.
struct Wide {
    card: archforge_diagram::figure::Card,
    line: archforge_diagram::figure::Line,
    places: Vec<archforge_diagram::Rect>,
    ends: Vec<[usize; 2]>,
    reads: [AtomicUsize; 2],
}

impl Wide {
    /// Joined by `ends`, which pair the cards' places.
    fn new(ends: Vec<[usize; 2]>) -> Wide {
        let card = archforge_diagram::figure::Card {
            eyebrow: archforge_diagram::figure::Text::said("Class"),
            title: archforge_diagram::figure::CardTitle::Named("Order".to_string()),
            compartments: Vec::new(),
            more: ("", ""),
            hidden: 0,
            elsewhere: false,
            tone: archforge_diagram::figure::Tone::Plain,
            slanted: false,
            braces: None,
            template: Vec::new(),
            owner_path: Vec::new(),
        };
        let places = (0..MOST).map(|i| archforge_diagram::Rect::new((i % 40) as f64 * 280.0, (i / 40) as f64 * 220.0, 200.0, 140.0)).collect();
        Wide { card, line: archforge_diagram::figure::Line::default(), places, ends, reads: Default::default() }
    }

    /// How often its cards and its lines were read.
    fn reads(&self) -> [usize; 2] {
        self.reads.each_ref().map(|r| r.load(Ordering::SeqCst))
    }
}

impl Arranged for Wide {
    fn cards(&self) -> Vec<ResultCard> {
        self.reads[0].fetch_add(1, Ordering::SeqCst);
        let class = archforge_mof::ClassId::new(0, 0);
        let at = |(i, &place)| ResultCard { key: Key::new(Arc::new(i)), class, card: self.card.clone(), place, origin: Some("Local".to_string()) };
        self.places.iter().enumerate().map(at).collect()
    }

    fn lines(&self) -> Vec<ResultLine> {
        self.reads[1].fetch_add(1, Ordering::SeqCst);
        let at = |(i, &ends)| ResultLine { key: Key::new(Arc::new(MOST + i)), line: self.line.clone(), ends, name: None, kind: None, origin: None };
        self.ends.iter().enumerate().map(at).collect()
    }

    fn inspect(&self, _: &Key, _: usize) -> Option<Inspection> {
        None
    }

    fn counterpart(&self, _: &Key) -> Option<Key> {
        None
    }
}

/// Where `cards` are, in their order.
fn places(cards: &[ResultCard]) -> Vec<archforge_diagram::Rect> {
    cards.iter().map(|c| c.place).collect()
}

/// A scene is read and wrapped once for each width of the canvas and language: drawn again on a
/// canvas as wide, wherever it is, its cards show where its wrap put them and neither they nor its
/// lines are read again; another width, another language or another scene reads it once more.
#[test]
fn a_scene_is_read_once_for_each_width_of_the_canvas_and_language() {
    let canvas = |width: f32| egui::Rect::from_min_size(egui::pos2(300.0, 40.0), egui::vec2(width, 700.0));
    let [scene, other] = [(); 2].map(|()| Arc::new(Wide::new(vec![[0, 1], [41, 3]])));
    let shown = Arc::clone(&scene) as Arc<dyn Arranged>;
    let mut kept = None;
    let first = places(&crate::effective_view::flowed(&mut kept, &shown, canvas(1200.0)).cards);
    for _ in 0..10 {
        let again = crate::effective_view::flowed(&mut kept, &shown, canvas(1200.0).translate(egui::vec2(40.0, 25.0)));
        assert_eq!(places(&again.cards), first, "the cards show where the wrap put them");
    }
    assert_eq!(scene.reads(), [1, 1], "read once over eleven draws");
    crate::effective_view::flowed(&mut kept, &shown, canvas(700.0));
    let narrow = places(&crate::effective_view::flowed(&mut kept, &shown, canvas(700.0)).cards);
    assert_eq!(scene.reads(), [2, 2], "another width");
    crate::i18n::set_language("de");
    crate::effective_view::flowed(&mut kept, &shown, canvas(700.0));
    crate::effective_view::flowed(&mut kept, &shown, canvas(700.0));
    crate::i18n::set_language("en");
    assert_eq!(scene.reads(), [3, 3], "another language");
    let fresh = |width: f32| places(&crate::effective_view::flowed(&mut None, &shown, canvas(width)).cards);
    assert_eq!([first, narrow], [fresh(1200.0), fresh(700.0)], "kept as wrapped");
    let other_shown = Arc::clone(&other) as Arc<dyn Arranged>;
    crate::effective_view::flowed(&mut kept, &other_shown, canvas(700.0));
    crate::effective_view::flowed(&mut kept, &other_shown, canvas(700.0));
    assert_eq!(other.reads(), [1, 1], "another scene");
}

/// The median, the fastest and the slowest of 200 runs of `f`, after a few to warm it.
fn timed<T>(mut f: impl FnMut() -> T) -> (Duration, Duration, Duration) {
    (0..5).for_each(|_| drop(std::hint::black_box(f())));
    let mut took: Vec<Duration> = (0..200)
        .map(|_| {
            let t = Instant::now();
            drop(std::hint::black_box(f()));
            t.elapsed()
        })
        .collect();
    took.sort();
    (took[took.len() / 2], took[0], took[took.len() - 1])
}

#[test]
#[ignore = "a measurement"]
fn wrapping_5000_cards_into_rows_costs_little_of_a_frame() {
    let canvas = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 900.0));
    // Lines between neighbours scattered over the scene, by a fixed sequence: some blocks of many
    // cards, many of one.
    let mut n: u64 = 0x2545_f491_4f6c_dd1d;
    let mut next = move || {
        n ^= n << 13;
        n ^= n >> 7;
        n ^= n << 17;
        (n % MOST as u64) as usize
    };
    let scattered = (0..MOST).map(|_| [next(), next()]).collect();
    let scenes = [
        ("no lines: 5,000 blocks of one card", Wide::new(Vec::new())),
        ("5,000 lines in a chain: one block", Wide::new((0..MOST).map(|i| [i, (i + 1) % MOST]).collect())),
        ("5,000 lines scattered", Wide::new(scattered)),
    ];
    let mut worst = Duration::ZERO;
    for (what, scene) in scenes {
        let scene = Arc::new(scene) as Arc<dyn Arranged>;
        let (wrapped, low, high) = timed(|| crate::effective_view::flowed(&mut None, &scene, canvas));
        let mut kept = None;
        let (shown, ..) = timed(|| crate::effective_view::flowed(&mut kept, &scene, canvas));
        let ((cards, ..), (lines, ..)) = (timed(|| scene.cards()), timed(|| scene.lines()));
        let wrap = wrapped.saturating_sub(cards + lines);
        let share = |d: Duration| 100.0 * d.as_secs_f64() / FRAME.as_secs_f64();
        println!(
            "{what}: read and wrapped {wrapped:?} ({low:?}..{high:?}), {:.2}% of a 60 Hz frame, of it cards() {cards:?}, lines() {lines:?}, the wrap and the lines' routes {wrap:?}; kept {shown:?}, {:.2}%",
            share(wrapped),
            share(shown)
        );
        worst = worst.max(wrapped);
    }
    // Asserted in a release build alone: a debug build runs many times slower.
    if !cfg!(debug_assertions) {
        assert!(worst < FRAME / 20, "wrapping takes {worst:?}, more than a twentieth of a 60 Hz frame");
    }
}
