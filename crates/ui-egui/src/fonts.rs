use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, mpsc};

use egui::FontFamily;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FontEntry {
    pub families: Vec<String>,
    pub post_script: String,
    pub weight: u16,
    pub italic: bool,
    pub stretch: u16,
    pub key: String,
    pub index: u32,
    pub len: u64,
}

pub trait FontSource: Send + Sync {
    fn scan(&self, cap: u64) -> Vec<FontEntry>;
    fn read(&self, entry: &FontEntry, cap: u64) -> Result<Vec<u8>, String>;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Caps {
    pub face: u64,
    pub total: u64,
    pub count: usize,
}

impl Default for Caps {
    fn default() -> Self {
        Self { face: 64 << 20, total: 256 << 20, count: 32 }
    }
}

enum Job {
    Load(String, FontEntry),
}

enum Done {
    Scanned(Table),
    Loaded(String, u32, Result<Vec<u8>, String>),
}

pub(crate) const JAPANESE_FALLBACKS: &[&str] = &[
    "Hiragino Sans",
    "Hiragino Kaku Gothic ProN",
    "Yu Gothic UI",
    "Yu Gothic",
    "Meiryo UI",
    "Meiryo",
    "Noto Sans CJK JP",
    "Noto Sans JP",
    "Source Han Sans JP",
    "BIZ UDPGothic",
    "IPAexGothic",
    "IPAPGothic",
    "TakaoPGothic",
    "VL PGothic",
];

pub(crate) const CHINESE_FALLBACKS: &[&str] = &[
    "PingFang SC",
    "Hiragino Sans GB",
    "Microsoft YaHei UI",
    "Microsoft YaHei",
    "Noto Sans CJK SC",
    "Noto Sans SC",
    "Source Han Sans SC",
    "Source Han Sans CN",
    "WenQuanYi Micro Hei",
    "WenQuanYi Zen Hei",
    "Droid Sans Fallback",
    "Heiti SC",
    "SimHei",
];

pub(crate) fn fallback_lists(language: &str) -> &'static [&'static [&'static str]] {
    if language == "ja" { &[JAPANESE_FALLBACKS, CHINESE_FALLBACKS] } else { &[CHINESE_FALLBACKS] }
}

#[derive(Default)]
pub(crate) struct Table {
    names: BTreeMap<String, String>,
    regular: BTreeMap<String, FontEntry>,
}

const MAX_FAMILY: usize = 256;

pub(crate) fn table(mut entries: Vec<FontEntry>) -> Table {
    entries.sort_by(|a, b| (&a.families, &a.key, a.index).cmp(&(&b.families, &b.key, b.index)));
    let mut regular: BTreeMap<String, (String, FontEntry)> = BTreeMap::new();
    for e in &entries {
        let Some(family) = e.families.first().map(|f| f.trim()) else { continue };
        if family.is_empty() || family.len() > MAX_FAMILY || family.starts_with('.') || family.chars().any(char::is_control) {
            continue;
        }
        let slot = regular.entry(family.to_lowercase()).or_insert_with(|| (family.to_string(), e.clone()));
        if irregularity(e) < irregularity(&slot.1) {
            slot.1 = e.clone();
        }
    }
    let mut names: BTreeMap<String, String> = regular.iter().map(|(key, (name, _))| (key.clone(), name.clone())).collect();
    let canonical = |e: &FontEntry| e.families.first().and_then(|f| regular.get(&f.trim().to_lowercase())).map(|r| r.0.clone());
    for other_names in [false, true] {
        for e in &entries {
            let Some(family) = canonical(e) else { continue };
            let others: Vec<&String> = if other_names { vec![&e.post_script] } else { e.families.iter().skip(1).collect() };
            for name in others {
                let key = name.trim().to_lowercase();
                if !key.is_empty() {
                    names.entry(key).or_insert_with(|| family.clone());
                }
            }
        }
    }
    Table { names, regular: regular.into_values().collect() }
}

#[derive(Default)]
struct Asked {
    in_flight: BTreeSet<String>,
    failed: BTreeSet<String>,
}

#[derive(Default)]
pub(crate) struct FontState {
    pub(crate) caps: Caps,
    started: bool,
    jobs: Option<mpsc::Sender<Job>>,
    done: Option<mpsc::Receiver<Done>>,
    scanned: bool,
    table: Table,
    asked: Mutex<Asked>,
    defs: Option<egui::FontDefinitions>,
    added: BTreeMap<String, u64>,
    loaded_bytes: u64,
    fallbacks: BTreeMap<String, String>,
    fallback_order: Vec<String>,
    generation: u64,
    set: u64,
    drawn: u64,
    #[cfg(test)]
    pending: Option<egui::FontDefinitions>,
    fallback_seen: Option<(&'static str, u64)>,
    no_source: bool,
    said: BTreeSet<String>,
    noticed: Option<&'static str>,
    notice: Option<&'static str>,
}

pub(crate) fn unserved_message(code: &str) -> String {
    let name = crate::i18n::LANGUAGES.iter().find(|l| l.code == code).map_or(code, |l| l.native_name);
    format!("{name} ({code}) needs a font this computer does not have: its text shows as boxes until one is installed.")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unserved {
    NoSource,
    NoneInstalled,
    Refused,
}

pub(crate) fn definitions() -> egui::FontDefinitions {
    let mut defs = egui::FontDefinitions::default();
    if defs.font_data.contains_key("Hack")
        && let Some(chain) = defs.families.get_mut(&FontFamily::Proportional)
        && !chain.iter().any(|f| f == "Hack")
    {
        chain.insert(1.min(chain.len()), "Hack".to_string());
    }
    crate::ux::install(&mut defs);
    defs
}

fn arrange(defs: &mut egui::FontDefinitions, before: &[String], order: &[String]) {
    for chain in defs.families.values_mut() {
        let head = chain.first().cloned();
        let rest = chain.iter().skip(1).filter(|k| !before.contains(k) && !order.contains(k));
        let behind = order.iter().filter(|k| Some(*k) != head.as_ref());
        *chain = head.iter().chain(rest).chain(behind).cloned().collect();
    }
}

fn irregularity(e: &FontEntry) -> u32 {
    u32::from(e.italic) * 100_000 + u32::from(e.weight.abs_diff(400)) + u32::from(e.stretch.abs_diff(5)) * 1000
}

pub(crate) fn baseline_shift(face: &[u8], index: u32, reference: &[u8], reference_index: u32) -> f32 {
    use skrifa::MetadataProvider;
    use skrifa::instance::{LocationRef, Size};
    let metrics = |bytes: &[u8], index: u32| {
        let m = skrifa::FontRef::from_index(bytes, index).ok()?.metrics(Size::unscaled(), LocationRef::default());
        let em = f32::from(m.units_per_em.max(1));
        Some((m.ascent / em, (m.ascent - m.descent + m.leading) / em))
    };
    let (Some((ascent, height)), Some((ref_ascent, ref_height))) = (metrics(face, index), metrics(reference, reference_index)) else { return 0.0 };
    let shift = ref_ascent - ascent - 0.5 * (ref_height - height);
    if shift.is_finite() { shift.clamp(-0.5, 0.5) } else { 0.0 }
}

pub(crate) fn readable(bytes: &[u8], index: u32) -> bool {
    use skrifa::raw::TableProvider;
    skrifa::FontRef::from_index(bytes, index).is_ok_and(|f| f.head().is_ok() && f.hhea().is_ok() && f.maxp().is_ok() && f.cmap().is_ok())
}

impl FontState {
    pub(crate) fn frame(&mut self, source: Option<&Arc<dyn FontSource>>, ctx: &egui::Context) {
        self.drawn = self.set;
        #[cfg(test)]
        if let Some(defs) = self.pending.take() {
            self.defs = Some(defs);
            self.give(ctx);
        }
        if !self.started {
            self.started = true;
            let defs = self.defs.get_or_insert_with(definitions);
            ctx.set_fonts(defs.clone());
            self.set += 1;
            if let Some(source) = source {
                self.start(Arc::clone(source), ctx);
            } else {
                self.no_source = true;
            }
        }
        let Some(done) = &self.done else {
            self.fallback(ctx, crate::i18n::language());
            return;
        };
        let mut events = Vec::new();
        let mut stopped = false;
        loop {
            match done.try_recv() {
                Ok(event) => events.push(event),
                Err(mpsc::TryRecvError::Empty) => break,
                Err(mpsc::TryRecvError::Disconnected) => {
                    stopped = true;
                    break;
                }
            }
        }
        self.take(ctx, events);
        if stopped {
            self.done = None;
            self.jobs = None;
            self.scanned = true;
            self.generation += 1;
            let asked = self.asked.get_mut().unwrap_or_else(std::sync::PoisonError::into_inner);
            let in_flight = std::mem::take(&mut asked.in_flight);
            asked.failed.extend(in_flight);
        }
        self.fallback(ctx, crate::i18n::language());
    }

    fn take(&mut self, ctx: &egui::Context, events: Vec<Done>) {
        for event in events {
            match event {
                Done::Scanned(table) => {
                    self.scanned = true;
                    self.table = table;
                }
                Done::Loaded(family, index, bytes) => self.add(ctx, family, index, bytes),
            }
            self.generation += 1;
        }
    }

    fn start(&mut self, source: Arc<dyn FontSource>, ctx: &egui::Context) {
        let (jobs, job_rx) = mpsc::channel::<Job>();
        let (done_tx, done) = mpsc::channel::<Done>();
        let ctx = ctx.clone();
        let face_cap = self.caps.face;
        let worker = move || {
            let scanned = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| table(source.scan(face_cap)))).unwrap_or_else(|_| {
                log::warn!("the installed fonts could not be scanned; no installed font is loaded");
                Table::default()
            });
            if done_tx.send(Done::Scanned(scanned)).is_err() {
                return;
            }
            ctx.request_repaint();
            while let Ok(Job::Load(family, entry)) = job_rx.recv() {
                let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| source.read(&entry, face_cap)))
                    .unwrap_or_else(|_| Err("the font reader stopped".to_string()));
                if done_tx.send(Done::Loaded(family, entry.index, read)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
        };
        match std::thread::Builder::new().name("archforge-fonts".into()).stack_size(8 << 20).spawn(worker) {
            Ok(_) => {
                self.jobs = Some(jobs);
                self.done = Some(done);
            }
            Err(e) => log::warn!("the font worker could not start ({e}); no installed font is loaded"),
        }
    }

    fn resolve(&self, name: &str) -> Option<&str> {
        let name = name.trim();
        if name.is_empty() || self.table.names.is_empty() {
            return None;
        }
        self.table.names.get(&name.to_lowercase()).map(String::as_str)
    }

    fn request(&self, family: &str) {
        let Ok(mut asked) = self.asked.lock() else { return };
        if asked.in_flight.contains(family) || asked.failed.contains(family) {
            return;
        }
        let Some(entry) = self.table.regular.get(family) else { return };
        let over = self.added.len() + asked.in_flight.len() >= self.caps.count
            || entry.len > self.caps.face
            || self.loaded_bytes.saturating_add(entry.len) > self.caps.total;
        let sent = !over && self.jobs.as_ref().is_some_and(|jobs| jobs.send(Job::Load(family.to_string(), entry.clone())).is_ok());
        if sent {
            asked.in_flight.insert(family.to_string());
        } else {
            log::warn!("font {family:?} is not loaded: past the limit of loaded fonts, or no font worker");
            asked.failed.insert(family.to_string());
        }
    }

    fn add(&mut self, ctx: &egui::Context, family: String, index: u32, bytes: Result<Vec<u8>, String>) {
        let (caps, loaded, count) = (self.caps, self.loaded_bytes, self.added.len());
        let fits = |b: &Vec<u8>| b.len() as u64 <= caps.face && loaded.saturating_add(b.len() as u64) <= caps.total && count < caps.count;
        let asked = self.asked.get_mut().unwrap_or_else(std::sync::PoisonError::into_inner);
        asked.in_flight.remove(&family);
        let bytes = match bytes {
            Ok(b) if fits(&b) && readable(&b, index) => b,
            Ok(_) => {
                log::warn!("font {family:?} cannot be drawn: not a font egui reads, or past a limit");
                asked.failed.insert(family);
                return;
            }
            Err(e) => {
                log::warn!("font {family:?} cannot be read: {e}");
                asked.failed.insert(family);
                return;
            }
        };
        self.loaded_bytes = self.loaded_bytes.saturating_add(bytes.len() as u64);
        let data: &'static [u8] = Box::leak(bytes.into_boxed_slice());
        let defs = self.defs.get_or_insert_with(definitions);
        let mut tweak = egui::FontTweak::default();
        if let Some(reference) = defs.families.get(&FontFamily::Proportional).and_then(|c| c.first()).and_then(|k| defs.font_data.get(k)) {
            tweak.y_offset_factor = baseline_shift(data, index, (*reference.font).as_ref(), reference.index);
        }
        let key = format!("fallback:{family}");
        defs.font_data.insert(key.clone(), Arc::new(egui::FontData { index, tweak, ..egui::FontData::from_static(data) }));
        self.fallbacks.insert(family.clone(), key);
        let order = self.fallback_keys(crate::i18n::language());
        let defs = self.defs.get_or_insert_with(definitions);
        arrange(defs, &self.fallback_order, &order);
        self.fallback_order = order;
        self.give(ctx);
        ctx.request_repaint();
        self.added.insert(family, ctx.cumulative_pass_nr());
    }

    fn installed_fallback(&self, list: &[&str]) -> Option<String> {
        let failed = |f: &str| self.asked.lock().map(|a| a.failed.contains(f)).unwrap_or(false);
        list.iter().filter_map(|name| self.resolve(name)).find(|f| self.table.regular.contains_key(*f) && !failed(f)).map(str::to_string)
    }

    fn fallback_keys(&self, language: &str) -> Vec<String> {
        let mut order: Vec<String> = Vec::new();
        for list in fallback_lists(language).iter().chain([&JAPANESE_FALLBACKS, &CHINESE_FALLBACKS]) {
            for name in *list {
                if let Some(key) = self.resolve(name).and_then(|f| self.fallbacks.get(f))
                    && !order.contains(key)
                {
                    order.push(key.clone());
                }
            }
        }
        order
    }

    fn fallback(&mut self, ctx: &egui::Context, language: &'static str) {
        if !self.scanned && !self.no_source {
            return;
        }
        if self.fallback_seen == Some((language, self.generation)) {
            return;
        }
        self.fallback_seen = Some((language, self.generation));
        for list in fallback_lists(language) {
            for _ in 0..list.len() {
                if list.iter().filter_map(|n| self.resolve(n)).any(|f| self.fallbacks.contains_key(f)) {
                    break;
                }
                let waiting =
                    list.iter().filter_map(|n| self.resolve(n)).any(|f| self.asked.lock().map(|a| a.in_flight.contains(f)).unwrap_or(false));
                match self.installed_fallback(list) {
                    Some(family) if !waiting && !self.added.contains_key(&family) => self.request(&family),
                    _ => break,
                }
            }
        }
        self.say_unserved(language);
        if self.noticed != Some(language) {
            self.noticed = None;
            self.notice = None;
            if self.unserved(language).is_some() {
                self.noticed = Some(language);
                self.notice = Some(language);
            }
        }
        let order = self.fallback_keys(language);
        if order != self.fallback_order {
            let defs = self.defs.get_or_insert_with(definitions);
            arrange(defs, &self.fallback_order, &order);
            self.fallback_order = order;
            self.give(ctx);
            ctx.request_repaint();
        }
    }

    pub(crate) fn drawn(&self) -> u64 {
        self.drawn
    }

    fn give(&mut self, ctx: &egui::Context) {
        ctx.fonts_mut(|f| f.layout_job(egui::text::LayoutJob::single_section("x".into(), Default::default())));
        ctx.set_fonts(self.defs.get_or_insert_with(definitions).clone());
        self.set += 1;
    }

    #[cfg(test)]
    pub(crate) fn give_next(&mut self, defs: egui::FontDefinitions) {
        self.pending = Some(defs);
    }

    fn installed_for(&self, lists: &[&[&str]]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for f in lists.iter().flat_map(|l| l.iter()).filter_map(|n| self.resolve(n)) {
            if self.table.regular.contains_key(f) && !out.iter().any(|o| o == f) {
                out.push(f.to_string());
            }
        }
        out
    }

    fn pending(&self) -> bool {
        !self.no_source && (!self.scanned || self.asked.lock().map(|a| !a.in_flight.is_empty()).unwrap_or(false))
    }

    pub(crate) fn unserved(&self, language: &str) -> Option<Unserved> {
        let lists: &[&[&str]] = match language {
            "ja" => &[JAPANESE_FALLBACKS, CHINESE_FALLBACKS],
            "zh-Hans" => &[CHINESE_FALLBACKS],
            _ => return None,
        };
        if self.no_source {
            return Some(Unserved::NoSource);
        }
        let installed = self.installed_for(lists);
        if self.pending() || installed.iter().any(|f| self.fallbacks.contains_key(f)) {
            return None;
        }
        Some(if installed.is_empty() { Unserved::NoneInstalled } else { Unserved::Refused })
    }

    pub(crate) fn take_notice(&mut self) -> Option<&'static str> {
        self.notice.take()
    }

    fn say_unserved(&mut self, language: &str) {
        if self.pending() {
            return;
        }
        let (script, lists): (&str, &[&[&str]]) = match language {
            "ja" => ("Japanese", &[JAPANESE_FALLBACKS, CHINESE_FALLBACKS]),
            "zh-Hans" => ("Simplified Chinese", &[CHINESE_FALLBACKS]),
            _ => ("Japanese or Chinese", &[CHINESE_FALLBACKS, JAPANESE_FALLBACKS]),
        };
        let installed = self.installed_for(lists);
        let loaded = |list: &[&str]| list.iter().filter_map(|n| self.resolve(n)).any(|f| self.fallbacks.contains_key(f));
        let message = if self.no_source {
            Some(format!("this host offers no installed fonts: {script} text shows as boxes"))
        } else if installed.is_empty() {
            Some(format!("no installed font draws {script}; such text shows as boxes until one is installed (for example Noto Sans CJK)"))
        } else if !lists.iter().any(|l| loaded(l)) {
            Some(format!(
                "the installed {script} fonts ({}) could not be loaded: past the limits of loaded fonts, or not a font egui draws; such text shows as boxes",
                installed.join(", ")
            ))
        } else if language == "ja" && !loaded(JAPANESE_FALLBACKS) {
            Some("no Japanese font is installed or loadable; Japanese text takes the Chinese font's character forms".to_string())
        } else {
            None
        };
        if let Some(message) = message
            && self.said.insert(message.clone())
        {
            log::warn!("{message}");
        }
    }

    #[cfg(test)]
    pub(crate) fn fallback_order(&self) -> &[String] {
        &self.fallback_order
    }

    #[cfg(test)]
    pub(crate) fn settled(&self, ctx: &egui::Context) -> bool {
        if self.done.is_none() {
            return true;
        }
        let pass = ctx.cumulative_pass_nr();
        self.scanned && self.asked.lock().map(|a| a.in_flight.is_empty()).unwrap_or(true) && self.added.values().all(|p| pass > *p)
    }

    #[cfg(test)]
    pub(crate) fn wait(&mut self, ctx: &egui::Context, timeout: std::time::Duration) {
        let Some(done) = &self.done else { return };
        let mut events = Vec::new();
        if let Ok(event) = done.recv_timeout(timeout) {
            events.push(event);
            while let Ok(event) = done.try_recv() {
                events.push(event);
            }
        }
        self.take(ctx, events);
    }

    #[cfg(test)]
    pub(crate) fn in_flight(&self) -> usize {
        self.asked.lock().map(|a| a.in_flight.len()).unwrap_or(0)
    }
}
