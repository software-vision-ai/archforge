use std::time::{Duration, Instant};

use super::*;

const MERGED: usize = 500;
const UNRESOLVED: usize = 1_000;
const FRAMES: usize = 120;

fn large_of(merged: usize, unresolved: usize) -> Harness<'static, Shell> {
    let (mut h, sales, _, _) = sales_open(ThemeKind::Light);
    let invoice = class_in(&h, "Sales", "Invoice");
    let [lib, shared] = ["Lib", "Shared"].map(|name| made(&mut h, "uml.package.add", json!({ "name": name })).to_string());
    let money = made(&mut h, "uml.data-type.add", json!({ "package": lib, "name": "Money" })).to_string();
    let theirs = made(&mut h, "uml.class.add", json!({ "package": shared, "name": "Invoice" })).to_string();
    for a in 0..unresolved {
        made(&mut h, "uml.attribute.add", json!({ "class": invoice.to_string(), "name": format!("a{a}") }));
        made(&mut h, "uml.attribute.add", json!({ "class": theirs, "name": format!("a{a}"), "type": money }));
    }
    let merge = json!({ "receiving_package": sales.to_string(), "merged_package": shared, "expected_revision": expected(&h) });
    made(&mut h, "uml.package-merge.add", merge);
    merge_orders(&mut h, sales, 1..=merged);
    h
}

fn large() -> Harness<'static, Shell> {
    large_of(MERGED, UNRESOLVED)
}

fn every_page(h: &mut Harness<'static, Shell>, mut each: impl FnMut(&mut Harness<'static, Shell>, usize)) {
    let total = inspected(h, 1).sources.total;
    let more = format!("{SOURCES}.more");
    for pages in 1..=total.div_ceil(100) {
        if pages > 1 {
            let laid = archforge_ui_egui::testing::registry(h.state()).laid_out(archforge_shell_api::widgets::egui_id(&more));
            let body = h.state().panels.body.expect("Properties shows");
            h.state_mut().panels.scroll += laid.expect("Show more laid out").top() - body.top();
            h.run();
            let at = rect_of(h, &more).center();
            click(h, at);
        }
        assert_eq!(listed(h).sources.sources.len(), total.min(100 * pages), "page {pages} of {total} sources listed");
        each(h, pages);
    }
}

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

fn frames(h: &mut Harness<'static, Shell>) -> String {
    for _ in 0..5 {
        h.step();
    }
    let (median, low, high) = timed(FRAMES, || h.step());
    format!("{median:?} ({low:?}..{high:?})")
}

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
    every_page(&mut h, |h, pages| {
        let took = frames(h);
        println!("pages {pages} listed {} frame {took}", listed(h).sources.sources.len());
    });
    pick(&mut h, tab, None);
    println!("none selected frame {}", frames(&mut h));
}

#[test]
fn the_measurement_lists_every_page_of_sources() {
    let mut h = large_of(100, 40);
    inspecting(&mut h);
    let tab = h.state().canvas.active.unwrap();
    let (order, _) = card_key(&h, "Order");
    pick(&mut h, tab, Some(order));
    let mut listed_each = Vec::new();
    every_page(&mut h, |h, _| listed_each.push(listed(h).sources.sources.len()));
    assert_eq!(listed_each, [100, 101]);
}

struct Reads {
    scene: Arc<dyn Arranged>,
    reads: std::sync::atomic::AtomicUsize,
}

impl Reads {
    fn counting(h: &mut Harness<'static, Shell>) -> Arc<Reads> {
        let tab = h.state().canvas.active.unwrap();
        match &mut h.state_mut().canvas.effective.get_mut(&tab).expect("the tab shows Effective contents").showing {
            Showing::Effective { reading: Standing::Published { drawing: Drawing::Scene(scene), .. }, .. } => {
                let reads = Arc::new(Reads { scene: Arc::clone(scene), reads: Default::default() });
                *scene = Arc::clone(&reads) as Arc<dyn Arranged>;
                reads
            }
            other => panic!("no scene published: {other:?}"),
        }
    }

    fn reads(&self) -> usize {
        self.reads.load(Ordering::SeqCst)
    }
}

impl Arranged for Reads {
    fn cards(&self) -> Vec<archforge_shell_api::effective::ResultCard> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.scene.cards()
    }

    fn lines(&self) -> Vec<archforge_shell_api::effective::ResultLine> {
        self.reads.fetch_add(1, Ordering::SeqCst);
        self.scene.lines()
    }

    fn counterpart(&self, old: &Key) -> Option<Key> {
        self.scene.counterpart(old)
    }

    fn holding(&self, source: Uuid) -> Option<Key> {
        self.scene.holding(source)
    }

    fn inspect(&self, key: &Key, pages: usize) -> Option<Inspection> {
        self.scene.inspect(key, pages)
    }

    fn source_at(&self, cx: &archforge_shell_api::cx::CtxRef<'_>, source: Uuid) -> archforge_shell_api::source_destination::SourceAt {
        self.scene.source_at(cx, source)
    }
}

fn rows_laid_out(h: &Harness<'static, Shell>) -> (usize, usize) {
    let registry = archforge_ui_egui::testing::registry(h.state());
    let shown = ids(h);
    let rows = listed(h).sources.sources.iter().map(|s| format!("{SOURCE}.{}", s.id)).collect::<Vec<_>>();
    let laid = rows.iter().filter(|id| registry.laid_out(archforge_shell_api::widgets::egui_id(id)).is_some()).count();
    (laid, rows.iter().filter(|id| shown.contains(id)).count())
}

fn keys_on(h: &Harness<'static, Shell>, id: &str) -> bool {
    h.ctx.memory(|m| m.focused()) == Some(archforge_shell_api::widgets::egui_id(id))
}

#[test]
fn a_frame_with_nothing_changed_reads_no_line_and_lays_out_the_sources_that_show() {
    let mut h = large_of(100, 40);
    inspecting(&mut h);
    let tab = h.state().canvas.active.unwrap();
    let (order, _) = card_key(&h, "Order");
    pick(&mut h, tab, Some(order));
    let scene = Reads::counting(&mut h);
    h.run();
    let read = scene.reads();
    for _ in 0..10 {
        h.step();
    }
    assert_eq!(scene.reads() - read, 0, "ten frames over the scene as it was read");
    let mut laid_each = Vec::new();
    every_page(&mut h, |h, pages| {
        let (laid, shown) = rows_laid_out(h);
        assert!(shown > 0 && laid <= shown + 4, "page {pages}: {laid} rows laid out, {shown} of them show");
        laid_each.push(laid);
    });
    assert_eq!(laid_each.len(), 2, "both pages listed");
    h.state_mut().panels.scroll = 0.0;
    h.run();
    let sources = listed(&h).sources.sources.clone();
    let [far, next] = [50, 51].map(|i| format!("{SOURCE}.{}", sources[i].id));
    let far_open = format!("{far}.open");
    assert!(!ids(&h).contains(&far_open), "row 50 out of view");
    h.ctx.memory_mut(|m| m.request_focus(archforge_shell_api::widgets::egui_id(&far_open)));
    h.run();
    assert!(keys_on(&h, &far_open) && ids(&h).contains(&far_open), "row 50 brought into view with the keyboard");
    let next_open = format!("{next}.open");
    for _ in 0..2 {
        key(&mut h, egui::Key::Tab, egui::Modifiers::NONE);
    }
    assert!(keys_on(&h, &next_open) && ids(&h).contains(&next_open), "Tab goes on to row 51");
    for _ in 0..2 {
        key(&mut h, egui::Key::PageDown, egui::Modifiers::NONE);
    }
    assert!(keys_on(&h, &next_open) && !ids(&h).contains(&next_open), "row 51 keeps the keyboard out of view");
    key(&mut h, egui::Key::Tab, egui::Modifiers::SHIFT);
    assert!(keys_on(&h, &far) && ids(&h).contains(&far), "Shift+Tab goes back to row 50, brought into view");
}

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

const CARDS: usize = 5_000;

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
        "flowed {flowed:?}: of it cards() {cards:?}, lines() {lines:?}, the wrap and the lines' routes {:?}",
        flowed.saturating_sub(cards + lines)
    );
}
