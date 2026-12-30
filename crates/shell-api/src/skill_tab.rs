use archforge_mof::{Obj, Store, Uuid};

use crate::cx::Ctx;

#[derive(Debug, Clone, PartialEq)]
pub struct Doc {
    pub skill: Uuid,
    pub text: String,
    pub saved: String,
    pub changed_at: f64,
    pub preview: bool,
    pub selection: Option<(usize, usize)>,
    pub refused: Option<(String, String)>,
    pub notice: Option<String>,
    pub link: Option<String>,
    pub name: String,
    pub focus_name: bool,
    pub settings_refused: Option<String>,
}

pub fn is_skill(store: &Store, id: Uuid) -> bool {
    skill_obj(store, id).is_some()
}

pub fn skill_obj(store: &Store, id: Uuid) -> Option<Obj> {
    let s = store.by_uuid(id)?;
    (store.is_alive(s) && store.class_of(s).ok() == Some(archforge_core::SKILL)).then_some(s)
}

pub fn body_of(store: &Store, s: Obj) -> String {
    store.get(s, archforge_core::skill::BODY).ok().and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

pub fn open_cx(cx: &mut Ctx, id: Uuid) {
    let Some(store) = cx.session.as_ref().map(|s| s.doc()) else { return };
    let Some(s) = skill_obj(store, id) else { return };
    if !cx.canvas.skills.iter().any(|d| d.skill == id) {
        let body = body_of(store, s);
        cx.canvas.skills.push(Doc {
            name: archforge_core::skills::name_of(store, s),
            focus_name: false,
            settings_refused: None,
            skill: id,
            text: body.clone(),
            saved: body,
            changed_at: 0.0,
            preview: false,
            selection: None,
            refused: None,
            notice: None,
            link: None,
        });
    }
    if !cx.canvas.tabs.contains(&id) {
        cx.canvas.tabs.push(id);
    }
    if cx.canvas.active != Some(id) {
        cx.canvas.notice = None;
    }
    cx.canvas.active = Some(id);
    cx.canvas.focused = false;
}
