//! A measurement, not a check: what a frame of Effective contents costs on a large result, with a
//! result selected and Properties listing its sources a page and then more at a time, and what one
//! read of the request costs, which a frame no longer pays once the result is published. Run with
//! `cargo test -p archforge --test uml_window effective::frames -- --ignored --nocapture`.

use std::time::{Duration, Instant};

use super::*;

/// How many packages Sales merges, each with an Order: Sales's Order has one source more.
const MERGED: usize = 500;
/// How many of Invoice's attributes no rule types: Sales's Invoice gives none, Shared's Lib's Money.
const UNRESOLVED: usize = 1_000;
/// How many frames each median is of.
const FRAMES: usize = 120;

/// Sales's own diagram open, Sales merging Shared, whose Invoice gives each of `UNRESOLVED`
/// attributes a type Sales's Invoice gives none, and `MERGED` packages, each with an Order.
fn large() -> Harness<'static, Shell> {
    let (mut h, sales, _, _) = sales_open(ThemeKind::Light);
    let invoice = class_in(&h, "Sales", "Invoice");
    let [lib, shared] = ["Lib", "Shared"].map(|name| made(&mut h, "uml.package.add", json!({ "name": name })).to_string());
    let money = made(&mut h, "uml.data-type.add", json!({ "package": lib, "name": "Money" })).to_string();
    let theirs = made(&mut h, "uml.class.add", json!({ "package": shared, "name": "Invoice" })).to_string();
    for a in 0..UNRESOLVED {
        made(&mut h, "uml.attribute.add", json!({ "class": invoice.to_string(), "name": format!("a{a}") }));
        made(&mut h, "uml.attribute.add", json!({ "class": theirs, "name": format!("a{a}"), "type": money }));
    }
    let merge = json!({ "receiving_package": sales.to_string(), "merged_package": shared, "expected_revision": expected(&h) });
    made(&mut h, "uml.package-merge.add", merge);
    merge_orders(&mut h, sales, 1..=MERGED);
    h
}

/// The median, the fastest and the slowest of `n` runs of `f`.
fn timed(n: usize, mut f: impl FnMut()) -> (Duration, Duration, Duration) {
    let mut took: Vec<Duration> = (0..n)
        .map(|_| {
            let t = Instant::now();
            f();
            t.elapsed()
        })
        .collect();
    took.sort();
    (took[n / 2], took[0], took[n - 1])
}

/// The median, fastest and slowest of `FRAMES` frames drawn one at a time, after a few unmeasured.
fn frames(h: &mut Harness<'static, Shell>) -> String {
    for _ in 0..5 {
        h.step();
    }
    let (median, low, high) = timed(FRAMES, || h.step());
    format!("{median:?} ({low:?}..{high:?})")
}

/// Selects `key` in the scene published to `tab`, as a pick would, or nothing.
fn pick(h: &mut Harness<'static, Shell>, tab: Uuid, key: Option<Key>) {
    match &mut h.state_mut().canvas.effective.get_mut(&tab).expect("the tab shows Effective contents").showing {
        Showing::Effective { reading: Standing::Published { selected, .. }, .. } => *selected = key,
        other => panic!("no result published: {other:?}"),
    }
    h.run();
}

#[test]
#[ignore = "a measurement"]
fn a_frame_of_a_large_result_with_its_sources_listed() {
    let t = Instant::now();
    let mut h = large();
    println!("fixture {:?}", t.elapsed());
    inspecting(&mut h);
    let Standing::Published { verification, .. } = reading(&h) else { panic!("no result published") };
    println!("unsettled {} {:?}", verification.unsettled_total, verification.checks);
    let tab = h.state().canvas.active.unwrap();
    let (by, request) = match &h.state().canvas.effective[&tab].showing {
        Showing::Effective { by, request, .. } => (*by, request.expect("a request held")),
        other => panic!("{other:?}"),
    };
    let egui = h.ctx.clone();
    let mut published = true;
    let (read, ..) = timed(50, || {
        let reading = archforge_ui_egui::testing::cx(h.state_mut(), |cx| by.read(cx, &egui, request));
        published &= matches!(reading, archforge_shell_api::effective::Reading::Published { .. });
    });
    assert!(published, "each read gave the result published");
    println!("one read of the request {read:?}");
    let (order, _) = card_key(&h, "Order");
    pick(&mut h, tab, Some(order));
    let total = inspected(&h, 1).sources.total;
    println!("sources {total}");
    for pages in 1..=total.div_ceil(100) {
        if pages > 1 {
            to_the_end(&mut h);
            let more = rect_of(&h, &format!("{SOURCES}.more")).center();
            click(&mut h, more);
        }
        let took = frames(&mut h);
        println!("pages {pages} listed {} frame {took}", listed(&h).sources.sources.len());
    }
    pick(&mut h, tab, None);
    println!("none selected frame {}", frames(&mut h));
}

/// What a frame of the same large result costs with Models listing the model's 500 packages and
/// more beside it, Order picked, and how many of their rows a frame lays out (AR-900).
#[test]
#[ignore = "a measurement"]
fn a_frame_beside_models_listing_a_large_model() {
    let mut h = large();
    inspecting(&mut h);
    let tab = h.state().canvas.active.unwrap();
    let (order, _) = card_key(&h, "Order");
    pick(&mut h, tab, Some(order));
    let rows = ids(&h).iter().filter(|id| id.starts_with("workspace.explorer.row.") && id.matches('.').count() == 3).count();
    println!("rows laid out {rows}");
    let n = std::env::var("AR900_FRAMES").ok().and_then(|n| n.parse().ok()).unwrap_or(FRAMES);
    for _ in 0..5 {
        h.step();
    }
    let (median, low, high) = timed(n, || h.step());
    println!("frame {median:?} ({low:?}..{high:?}) of {n}");
}

/// How many classes Sales holds in the scene of [`a_frame_of_5000_cards_and_their_wrapping`]: as
/// many cards as one view draws.
const CARDS: usize = 5_000;

/// What a frame of Effective contents costs on a scene of `CARDS` cards, each fourth starting a
/// chain of three generalizations, and, of it, wrapping the scene into rows as wide as the canvas,
/// which the frame does once, beside reading its cards and lines alone.
#[test]
#[ignore = "a measurement"]
fn a_frame_of_5000_cards_and_their_wrapping() {
    let t = Instant::now();
    let (mut h, sales, ..) = sales_open(ThemeKind::Light);
    let mut last = class_in(&h, "Sales", "Invoice");
    for i in 2..CARDS {
        let class = made(&mut h, "uml.class.add", json!({ "package": sales.to_string(), "name": format!("C{i}") }));
        if i % 4 != 0 {
            made(&mut h, "uml.generalization.add", json!({ "specific": class.to_string(), "general": last.to_string() }));
        }
        last = class;
    }
    h.run();
    println!("fixture {:?}", t.elapsed());
    inspecting(&mut h);
    let (scene, _) = scene(&h);
    let canvas = rect_of(&h, "workspace.canvas");
    println!("cards {} lines {} on a canvas {canvas:?}", scene.cards().len(), scene.lines().len());
    println!("frame {}", frames(&mut h));
    let (flowed, ..) = timed(FRAMES, || drop(std::hint::black_box(archforge_ui_egui::testing::effective_cards(&scene, canvas))));
    let (cards, ..) = timed(FRAMES, || drop(std::hint::black_box(scene.cards())));
    let (lines, ..) = timed(FRAMES, || drop(std::hint::black_box(scene.lines())));
    println!(
        "flowed {flowed:?}: of it cards() {cards:?}, lines() {lines:?}, the wrap and keeping its places {:?}",
        flowed.saturating_sub(cards + lines)
    );
}
