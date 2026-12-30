use std::any::Any;
use std::fmt::{Debug, Display};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Weak};

use archforge_diagram::figure::{Card, Line};
use archforge_engine::Revision;
use archforge_mof::{ClassId, Obj, Store, Uuid};
use egui::Vec2;

use crate::cx::{Ctx, CtxRef};
use crate::source_destination::SourceAt;

pub trait EffectiveContents: Sync {
    fn context(&self, store: &Store, d: Obj) -> Option<Uuid>;
    fn request(&self, cx: &mut Ctx, egui: &egui::Context, context: Uuid) -> Option<u64>;
    fn read(&self, cx: &mut Ctx, egui: &egui::Context, request: u64) -> Reading;
    fn cancel(&self, cx: &mut Ctx, request: u64);
    fn source_path(&self, store: &Store, touched: Obj) -> Option<Vec<String>>;
}

impl Debug for dyn EffectiveContents {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("EffectiveContents")
    }
}

impl PartialEq for dyn EffectiveContents {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(self, other)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    Updating,
    Published { path: Vec<String>, drawing: Drawing, verification: Verification },
    Failed(Failed),
    Gone,
}

pub trait Arranged: Send + Sync {
    fn cards(&self) -> Vec<ResultCard>;
    fn lines(&self) -> Vec<ResultLine>;
    fn counterpart(&self, old: &Key) -> Option<Key>;
    fn holding(&self, source: Uuid) -> Option<Key> {
        let _ = source;
        None
    }
    fn inspect(&self, key: &Key, pages: usize) -> Option<Inspection>;
    fn source_at(&self, cx: &CtxRef<'_>, source: Uuid) -> SourceAt {
        let _ = (cx, source);
        SourceAt { current: true, ..SourceAt::default() }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Inspection {
    pub name: String,
    pub kind: String,
    pub sources: Sources,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sources {
    pub total: usize,
    pub more: bool,
    pub sources: Vec<Source>,
}

#[derive(Debug, Clone)]
pub struct Inspected {
    pub scene: Weak<dyn Arranged>,
    pub key: Key,
    pub pages: usize,
    pub language: String,
    pub inspection: Option<Arc<Inspection>>,
}

impl Inspected {
    pub fn of(&self, scene: &Arc<dyn Arranged>, key: &Key, pages: usize, language: &str) -> bool {
        std::ptr::addr_eq(self.scene.as_ptr(), Arc::as_ptr(scene)) && self.key == *key && self.pages == pages && self.language == language
    }
}

impl PartialEq for Inspected {
    fn eq(&self, other: &Self) -> bool {
        Weak::ptr_eq(&self.scene, &other.scene)
            && (&self.key, self.pages, &self.language, &self.inspection) == (&other.key, other.pages, &other.language, &other.inspection)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub id: Uuid,
    pub origin: String,
    pub path: Vec<String>,
    pub contributions: Vec<Contribution>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Contribution {
    pub text: String,
    pub alternative: Option<String>,
}

#[derive(Clone)]
pub struct ResultCard {
    pub key: Key,
    pub class: ClassId,
    pub card: Card,
    pub place: archforge_diagram::Rect,
    pub origin: Option<String>,
}

#[derive(Clone)]
pub struct ResultLine {
    pub key: Key,
    pub line: Line,
    pub ends: [usize; 2],
    pub name: Option<String>,
    pub kind: Option<String>,
    pub origin: Option<String>,
}

#[derive(Clone)]
pub struct Key(Arc<dyn Keyed>);

impl Key {
    pub fn new<K: Eq + Hash + Debug + Display + Send + Sync + 'static>(key: Arc<K>) -> Key {
        Key(key)
    }

    pub fn of<K: 'static>(&self) -> Option<&K> {
        self.0.as_any().downcast_ref()
    }
}

impl PartialEq for Key {
    fn eq(&self, other: &Key) -> bool {
        self.0.is(other.0.as_any())
    }
}

impl Eq for Key {}

impl Hash for Key {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.hash_into(state);
    }
}

impl Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(&*self.0, f)
    }
}

impl Display for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        Display::fmt(&*self.0, f)
    }
}

trait Keyed: Any + Debug + Display + Send + Sync {
    fn as_any(&self) -> &dyn Any;
    fn is(&self, other: &dyn Any) -> bool;
    fn hash_into(&self, state: &mut dyn Hasher);
}

impl<K: Eq + Hash + Debug + Display + Send + Sync + 'static> Keyed for K {
    fn as_any(&self) -> &dyn Any {
        self
    }

    fn is(&self, other: &dyn Any) -> bool {
        other.downcast_ref::<K>() == Some(self)
    }

    fn hash_into(&self, mut state: &mut dyn Hasher) {
        self.hash(&mut state);
    }
}

impl std::fmt::Debug for dyn Arranged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Arranged({} cards, {} lines)", self.cards().len(), self.lines().len())
    }
}

impl PartialEq for dyn Arranged {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(self, other)
    }
}

impl Eq for dyn Arranged {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Drawing {
    Scene(Arc<dyn Arranged>),
    Empty,
    CanvasLimit { counts: Option<(u64, u64)>, counted: String, cap: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verification {
    pub checks: Checks,
    pub unresolved: Vec<String>,
    pub unsettled: Vec<String>,
    pub unsettled_total: u64,
}

impl Verification {
    pub const LISTED: usize = 3;
    pub const CHECKS: usize = 100;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Checks {
    NotChecked,
    NoViolations,
    NotFullyVerified { unresolved: u64 },
    Violations { violations: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failed {
    Transient,
    Limit { of: Bounded, counted: String, attempted: u64, cap: u64 },
    Unresolvable,
    Unbuildable,
    InvalidModel { found: String },
    Undecided { said: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bounded {
    Read,
    Depth,
    Work,
    Result,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    Updating { last: Option<Arc<dyn Arranged>> },
    Published { drawing: Drawing, verification: Verification, selected: Option<Key> },
    Failed(Failed),
}

impl Standing {
    pub fn scene(&self) -> Option<&Arc<dyn Arranged>> {
        match self {
            Standing::Updating { last } => last.as_ref(),
            Standing::Published { drawing: Drawing::Scene(scene), .. } => Some(scene),
            Standing::Published { .. } | Standing::Failed(_) => None,
        }
    }

    pub fn selected(&self) -> Option<&Key> {
        match self {
            Standing::Published { drawing: Drawing::Scene(_), selected, .. } => selected.as_ref(),
            Standing::Published { .. } | Standing::Updating { .. } | Standing::Failed(_) => None,
        }
    }

    pub fn updating(&self) -> Standing {
        Standing::Updating { last: self.scene().cloned() }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EffectiveView {
    pub showing: Showing,
    pub published: Option<(Uuid, Vec<String>)>,
}

#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::large_enum_variant,
    reason = "one per tab that has shown Effective contents, kept in place; boxing how it stands would only add an allocation each time that changes"
)]
pub enum Showing {
    Authored {
        effective: Option<(Vec2, f32)>,
    },
    Effective {
        by: &'static dyn EffectiveContents,
        context: Uuid,
        request: Option<u64>,
        revision: Revision,
        reading: Standing,
        held: Option<Key>,
        authored: Aside,
        fit: Fit,
        changes: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Fit {
    Kept,
    Next,
    Stale { pan: Vec2, zoom: f32 },
}

impl Showing {
    pub fn selected(&self) -> Option<&Key> {
        match self {
            Showing::Effective { reading, .. } => reading.selected(),
            Showing::Authored { .. } => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Aside {
    pub pan: Vec2,
    pub zoom: f32,
    pub selection: Vec<Uuid>,
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Bare;

    impl Arranged for Bare {
        fn cards(&self) -> Vec<ResultCard> {
            Vec::new()
        }

        fn lines(&self) -> Vec<ResultLine> {
            Vec::new()
        }

        fn inspect(&self, _: &Key, _: usize) -> Option<Inspection> {
            None
        }

        fn counterpart(&self, _: &Key) -> Option<Key> {
            None
        }
    }

    struct Unasked;

    impl EffectiveContents for Unasked {
        fn context(&self, _: &Store, _: Obj) -> Option<Uuid> {
            None
        }

        fn request(&self, _: &mut Ctx, _: &egui::Context, _: Uuid) -> Option<u64> {
            None
        }

        fn read(&self, _: &mut Ctx, _: &egui::Context, _: u64) -> Reading {
            Reading::Gone
        }

        fn cancel(&self, _: &mut Ctx, _: u64) {}

        fn source_path(&self, _: &Store, _: Obj) -> Option<Vec<String>> {
            None
        }
    }

    #[test]
    fn a_result_is_selected_only_in_a_scene_published() {
        let key = Key::new(Arc::new(7_u32));
        let scene: Arc<dyn Arranged> = Arc::new(Bare);
        let verification = Verification { checks: Checks::NoViolations, unresolved: Vec::new(), unsettled: Vec::new(), unsettled_total: 0 };
        let published = |drawing| Standing::Published { drawing, verification: verification.clone(), selected: Some(key.clone()) };
        let limit = Drawing::CanvasLimit { counts: None, counted: "cards in one view".into(), cap: 5000 };
        assert_eq!(published(Drawing::Empty).selected(), None, "empty");
        assert_eq!(published(limit).selected(), None, "past the canvas's limits");
        let shown = published(Drawing::Scene(Arc::clone(&scene)));
        assert_eq!(shown.selected(), Some(&key), "a scene published");
        let updating = shown.updating();
        assert_eq!((updating.scene(), updating.selected()), (Some(&scene), None), "updating: drawn, nothing selected");
        assert_eq!(Standing::Failed(Failed::Transient).selected(), None, "failed");
        let aside = Aside { pan: Vec2::ZERO, zoom: 1.0, selection: Vec::new() };
        let (by, context, revision) = (&Unasked as &'static dyn EffectiveContents, Uuid::v7(0, [1; 10]), Revision { history: 1, revision: 0 });
        let effective =
            Showing::Effective { by, context, request: None, revision, reading: shown, held: None, authored: aside, fit: Fit::Kept, changes: 0 };
        assert_eq!(effective.selected(), Some(&key), "the tab gives its scene's");
        assert_eq!(Showing::Authored { effective: None }.selected(), None, "the authored diagram");
    }
}
