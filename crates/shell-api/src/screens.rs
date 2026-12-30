use std::sync::OnceLock;

use crate::i18n::Rows;
use crate::kinds::DiagramKind;
use crate::notation_ui::NotationUi;

pub struct ScreensPart {
    pub ui: &'static dyn NotationUi,
    pub kinds: &'static [&'static dyn DiagramKind],
}

pub struct ScreensRegistry {
    parts: &'static [ScreensPart],
    notation_uis: OnceLock<Vec<&'static dyn NotationUi>>,
    kinds: OnceLock<Vec<&'static dyn DiagramKind>>,
}

impl ScreensRegistry {
    pub const fn new(parts: &'static [ScreensPart]) -> Self {
        Self { parts, notation_uis: OnceLock::new(), kinds: OnceLock::new() }
    }

    pub fn parts(&self) -> &'static [ScreensPart] {
        self.parts
    }

    pub fn notation_uis(&'static self) -> &'static [&'static dyn NotationUi] {
        self.notation_uis.get_or_init(|| self.parts.iter().map(|part| part.ui).collect())
    }

    pub fn kinds(&'static self) -> &'static [&'static dyn DiagramKind] {
        self.kinds.get_or_init(|| self.parts.iter().flat_map(|part| part.kinds.iter().copied()).collect())
    }

    pub fn catalogues(&self) -> impl Iterator<Item = &'static [Rows]> + 'static {
        self.parts.iter().map(|part| part.ui.catalogues())
    }
}
