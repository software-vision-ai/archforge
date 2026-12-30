use craft_i18n::Folded;
use egui::{Rect, Stroke, StrokeKind, pos2, vec2};

pub(crate) use archforge_shell_api::search::{Typed, fold, joins, starts};

use crate::Shell;
use crate::home::control;
use crate::i18n::tr;
use crate::notation_ui::Detail;
use crate::ux::{self, Palette, icons, types};
use crate::widgets;

#[derive(Debug, Default)]
pub struct Search {
    pub open: bool,
    pub query: String,
    pub highlight: usize,
    seen: Option<Target>,
    drawn: Vec<Target>,
    pub asked: bool,
    pub cramped: bool,
    focus: bool,
    found: Vec<Found>,
    finding: Option<std::sync::mpsc::Receiver<Vec<crate::FoundProject>>>,
    scope: Option<std::path::PathBuf>,
    pub(crate) index: Vec<crate::project_search::Entry>,
    indexed: Option<(std::path::PathBuf, u64, &'static str)>,
}

#[derive(Debug)]
struct Found {
    path: std::path::PathBuf,
    label: String,
    detail: Detail,
    text: Folded,
}

const MAX_QUERY: usize = 120;
const MAX_PROJECTS: usize = 8;
const MAX_FOLDERS: usize = 4;
const ROW: f32 = 36.0;
const LIST_WIDTH: f32 = 420.0;
const NAME_AT: f32 = 40.0;
const GAP: f32 = 12.0;

#[derive(Debug, Clone, PartialEq, Hash)]
enum Target {
    Project(std::path::PathBuf),
    Folder(std::path::PathBuf),
    Action(&'static str),
    Model(crate::project_search::Found),
}

struct Hit {
    target: Target,
    icon: &'static ux::Icon,
    label: String,
    detail: Detail,
}

pub(crate) fn open_if_asked(shell: &mut Shell, ctx: &egui::Context) {
    if std::mem::take(&mut shell.home_search.asked) {
        open(shell, ctx);
    }
}

fn open(shell: &mut Shell, ctx: &egui::Context) {
    let scope = scope(shell);
    let search = &mut shell.home_search;
    search.focus = true;
    if search.open {
        return;
    }
    search.open = true;
    search.highlight = 0;
    search.seen = None;
    search.drawn.clear();
    search.scope = scope;
    if search.scope.is_some() {
        return;
    }
    if search.finding.is_none()
        && let Some(find) = shell.services.find_projects.clone()
        && !shell.state.pinned.is_empty()
    {
        let ctx = ctx.clone();
        shell.home_search.finding = Some(find(shell.state.pinned.clone(), Box::new(move || ctx.request_repaint())));
    }
}

fn take_found(shell: &mut Shell) {
    let Some(rx) = &shell.home_search.finding else { return };
    let found = match rx.try_recv() {
        Ok(found) => found,
        Err(std::sync::mpsc::TryRecvError::Empty) => return,
        Err(std::sync::mpsc::TryRecvError::Disconnected) => Vec::new(),
    };
    shell.home_search.finding = None;
    shell.home_search.found = found
        .into_iter()
        .map(|f| {
            let label = f.path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let base = shell.state.pinned.get(f.folder).and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
            let detail = Detail { way: base.into_iter().chain(f.within).collect(), sep: crate::FOLDER_SEP, ..Detail::default() };
            let text = fold(&format!("{label}\n{}\n{}", detail.text(), f.path.to_string_lossy()));
            Found { path: f.path, label, detail, text }
        })
        .collect();
}

#[cfg(any(test, feature = "testing"))]
pub(crate) fn open_with(shell: &mut Shell, query: &str) {
    shell.home_search.open = true;
    shell.home_search.scope = scope(shell);
    shell.home_search.query = query.to_string();
    shell.home_search.highlight = 0;
    shell.home_search.seen = None;
    shell.home_search.drawn.clear();
}

fn scope(shell: &Shell) -> Option<std::path::PathBuf> {
    shell.active.and(shell.project.as_ref()).map(|p| p.path.clone()).filter(|_| shell.session.is_some())
}

fn fresh_index(shell: &mut Shell) {
    let (Some(session), Some(path)) = (shell.session.as_ref(), scope(shell)) else { return };
    let key = (path, session.revision(), crate::i18n::language());
    if shell.home_search.indexed.as_ref() != Some(&key) {
        shell.home_search.index = crate::project_search::index(shell.kinds, shell.notation_uis, session.doc());
        shell.home_search.indexed = Some(key);
    }
}

pub(crate) fn close(shell: &mut Shell) {
    let search = &mut shell.home_search;
    search.open = false;
    search.query.clear();
    search.highlight = 0;
    search.seen = None;
    search.drawn.clear();
    search.focus = false;
}

fn hits(shell: &Shell, query: &str) -> Vec<(String, Vec<Hit>)> {
    let mut groups = Vec::new();
    let typed = Typed::words(query);
    if shell.home_search.scope.is_some() {
        let (diagrams, elements) = crate::project_search::hits(&shell.home_search.index, query);
        for (heading, entries) in [(tr("Diagrams"), diagrams), (tr("Elements"), elements)] {
            let rows: Vec<Hit> = entries
                .into_iter()
                .map(|e| Hit { target: Target::Model(e.found), icon: e.icon, label: e.label.clone(), detail: e.detail.clone() })
                .collect();
            if !rows.is_empty() {
                groups.push((heading, rows));
            }
        }
        return groups;
    }
    let recent = shell.state.recent.iter().map(|r| Hit {
        target: Target::Project(r.path.clone()),
        icon: &icons::ER_DIAGRAM,
        label: r.name.clone(),
        detail: Detail { way: shell.folders_of(&r.path), sep: crate::FOLDER_SEP, ..Detail::default() },
    });
    let recent = recent.filter(|h| match &h.target {
        Target::Project(path) => typed.in_any(&[&h.label, &h.detail.text(), &path.to_string_lossy()]),
        _ => false,
    });
    let mut listed = std::collections::HashSet::new();
    let found = shell
        .home_search
        .found
        .iter()
        .filter(|f| !shell.state.recent.iter().any(|r| r.path == f.path) && typed.in_folded(&[&f.text]))
        .filter(|f| listed.insert(f.path.as_path()))
        .map(|f| Hit { target: Target::Project(f.path.clone()), icon: &icons::ER_DIAGRAM, label: f.label.clone(), detail: f.detail.clone() });
    let projects: Vec<Hit> = recent.chain(found).take(MAX_PROJECTS).collect();
    if !projects.is_empty() && shell.picking.is_none() {
        groups.push((tr("Projects"), projects));
    }
    let folders: Vec<Hit> = shell
        .state
        .pinned
        .iter()
        .filter(|f| typed.in_any(&[&f.to_string_lossy(), &f.file_name().unwrap_or_default().to_string_lossy()]))
        .take(MAX_FOLDERS)
        .map(|f| Hit {
            target: Target::Folder(f.clone()),
            icon: &icons::FOLDER,
            label: f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
            detail: Detail::new(tr("Open a project here"), String::new()),
        })
        .collect();
    if !folders.is_empty() && shell.can_open_project() {
        groups.push((tr("Pinned folders"), folders));
    }
    let actions: Vec<Hit> = actions(shell).into_iter().filter(|h| typed.in_any(&[&h.label])).collect();
    if !actions.is_empty() {
        groups.push((tr("Actions"), actions));
    }
    groups
}

fn actions(shell: &Shell) -> Vec<Hit> {
    let rows = crate::actions::ACTIONS.iter().filter_map(|a| Some((a, a.search.as_ref()?)));
    rows.filter(|(a, _)| (a.available)(shell))
        .map(|(a, search)| {
            let label = search.label.map_or_else(|| (a.label)(shell), |own| own());
            Hit { target: Target::Action(a.id), icon: (search.icon)(shell), label, detail: Detail::default() }
        })
        .collect()
}

fn result_id(id: &str, target: &Target) -> egui::Id {
    widgets::egui_id(&format!("{id}.result")).with(target)
}

#[cfg(test)]
pub(crate) fn project_row_id(id: &str, path: &std::path::Path) -> egui::Id {
    result_id(id, &Target::Project(path.to_path_buf()))
}

fn run(shell: &mut Shell, target: Target) {
    close(shell);
    match target {
        Target::Project(path) => shell.open_path(&path),
        Target::Model(found) => crate::project_search::go(shell, found),
        Target::Folder(path) => shell.open_from_picker_in(Some(&path)),
        Target::Action(id) => crate::actions::run(shell, id),
    }
}

pub(crate) fn field(shell: &mut Shell, ui: &mut egui::Ui, p: &Palette, field: Rect, placeholder: &str, prefix: &str) {
    let paint = ui.painter().clone();
    let mid = field.center().y;
    if shell.home_search.open && shell.home_search.scope != scope(shell) {
        close(shell);
    }
    fresh_index(shell);
    let id = format!("{prefix}.search");
    let open_now = shell.home_search.open;
    paint.rect_filled(field, 15.0, if open_now { p.surface } else { p.page });
    paint.rect_stroke(field, 15.0, Stroke::new(1.0, if open_now { p.accent } else { p.border }), StrokeKind::Inside);
    ux::icon_mid(&paint, pos2(field.left() + 18.0, mid), &icons::SEARCH, p.text_secondary);
    let chord = if ui.ctx().os() == egui::os::OperatingSystem::Mac { "⌘K" } else { "Ctrl K" };
    let key = ux::galley(&paint, chord, types::CAPTION, p.text_muted, None);
    let key_at = pos2(field.right() - 14.0 - key.size().x, mid - key.size().y / 2.0);
    let text = Rect::from_min_max(pos2(field.left() + 32.0, field.top()), pos2((key_at.x - 8.0).max(field.left() + 32.0), field.bottom()));
    if !open_now {
        paint.galley(key_at, key, p.text_muted.into());
        ux::text_mid(&paint, text.left(), mid, placeholder, types::UI, p.text_secondary, Some(text.width()));
        if control(shell, ui, &id, "field", field, true).accessible_name(placeholder).clicked() {
            open(shell, ui.ctx());
        }
        return;
    }
    widgets::record_visible(ui, &mut shell.registry, &id, "field", field);
    let groups = hits(shell, &shell.home_search.query.clone());
    let count = groups.iter().map(|(_, h)| h.len()).sum::<usize>();
    let modal = shell.about.is_some();
    let (up, down, enter, escape) = ui.input_mut(|i| {
        if modal {
            return (false, false, false, false);
        }
        (
            crate::actions::take_alone(i, egui::Key::ArrowUp),
            crate::actions::take_alone(i, egui::Key::ArrowDown),
            i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
            crate::actions::take_alone(i, egui::Key::Escape),
        )
    });
    if escape {
        close(shell);
        return;
    }
    let seen_at = shell.home_search.seen.as_ref().and_then(|seen| groups.iter().flat_map(|(_, h)| h).position(|h| h.target == *seen));
    let search = &mut shell.home_search;
    if let Some(at) = seen_at {
        search.highlight = at;
    }
    if count > 0 {
        if down {
            search.highlight = (search.highlight + 1) % count;
        }
        if up {
            search.highlight = (search.highlight + count - 1) % count;
        }
        search.highlight = search.highlight.min(count - 1);
    }
    let moved = (up || down) && !groups.iter().flat_map(|(_, h)| h).map(|h| &h.target).eq(shell.home_search.drawn.iter());
    if enter
        && seen_at.is_some()
        && !moved
        && let Some(target) = groups.iter().flat_map(|(_, h)| h).nth(shell.home_search.highlight).map(|h| h.target.clone())
    {
        run(shell, target);
        return;
    }
    let row = ui.fonts_mut(|f| f.row_height(&types::UI.font()));
    let inner = Rect::from_min_max(pos2(text.left(), mid - row / 2.0), pos2(text.right(), mid + row / 2.0));
    let input = widgets::egui_id(&format!("{id}.input"));
    let before = shell.home_search.query.clone();
    let edit = egui::TextEdit::singleline(&mut shell.home_search.query)
        .id(input)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(types::UI.font())
        .text_color(p.text.into())
        .hint_text(egui::RichText::new(placeholder).color(p.text_secondary).font(types::UI.font()))
        .char_limit(MAX_QUERY)
        .desired_width(inner.width());
    let resp = ui.put(inner, edit);
    let _ = resp.clone().accessible_name(placeholder);
    if std::mem::take(&mut shell.home_search.focus) {
        resp.request_focus();
    }
    let groups = if shell.home_search.query == before {
        groups
    } else {
        shell.home_search.highlight = 0;
        hits(shell, &shell.home_search.query.clone())
    };
    list(shell, ui, p, field, &groups, &id);
    take_found(shell);
}

fn list(shell: &mut Shell, ui: &egui::Ui, p: &Palette, field: Rect, groups: &[(String, Vec<Hit>)], id: &str) {
    let rows = groups.iter().map(|(_, h)| h.len()).sum::<usize>() as f32;
    let height = if groups.is_empty() { 52.0 } else { 8.0 + groups.len() as f32 * 28.0 + rows * ROW };
    let least = field.width().max(LIST_WIDTH);
    let name_room = (least - 8.0) * 0.6;
    let line = |text: &str, room| ux::galley(ui.painter(), text, types::CAPTION, p.text_secondary, room);
    let needed = groups.iter().flat_map(|(_, hits)| hits).map(|hit| {
        let name = ux::galley(ui.painter(), &hit.label, types::UI, p.text, Some(name_room));
        (8.0 + NAME_AT + name.size().x + GAP + line(&hit.detail.text(), None).size().x + GAP).ceil() + 1.0
    });
    let room = field.right() - ui.ctx().content_rect().left() - 8.0;
    let width = needed.fold(least, f32::max).min(room.max(least));
    let r = Rect::from_min_size(pos2(field.right() - width, field.bottom() + 6.0), vec2(width, height));
    let picked = ux::overlay(ui, widgets::egui_id(&format!("{id}.list")), r, |ui| {
        let paint = ui.painter().clone();
        ux::shadow(&paint, r, 10.0, p.shadow);
        paint.rect_filled(r, 10.0, p.surface);
        paint.rect_stroke(r, 10.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
        if groups.is_empty() {
            ux::text_mid(&paint, r.left() + 16.0, r.center().y, &tr("No matches"), types::UI, p.text_secondary, Some(r.width() - 32.0));
            return None;
        }
        let mut picked = None;
        let mut y = r.top() + 4.0;
        let mut n = 0;
        for (heading, hits) in groups {
            ux::text(&paint, pos2(r.left() + 16.0, y + 10.0), &heading.to_uppercase(), types::EYEBROW, p.text_secondary, Some(r.width() - 32.0));
            y += 28.0;
            for hit in hits {
                let row = Rect::from_min_size(pos2(r.left() + 4.0, y), vec2(r.width() - 8.0, ROW));
                widgets::record_visible(ui, &mut shell.registry, &format!("{id}.result.{n}"), "menu-item", row);
                let resp = ui.interact(row, result_id(id, &hit.target), egui::Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                let detail = hit.detail.text();
                let resp = resp.accessible_name(widgets::row_name([hit.label.as_str(), detail.as_str()]));
                ui.ctx().accesskit_node_builder(resp.id, |node| node.set_role(egui::accesskit::Role::MenuItem));
                if resp.hovered() && crate::explorer::pointer_moves(ui) {
                    shell.home_search.highlight = n;
                }
                if n == shell.home_search.highlight {
                    paint.rect_filled(row, 6.0, p.accent_tint);
                }
                let on = n == shell.home_search.highlight;
                ux::icon_mid(&paint, pos2(row.left() + 20.0, row.center().y), hit.icon, if on { p.accent } else { p.text_secondary });
                let name = ux::text_mid(&paint, row.left() + NAME_AT, row.center().y, &hit.label, types::UI, p.text, Some(name_room));
                if !detail.is_empty() {
                    let room = (row.right() - GAP - (name.right() + GAP)).max(0.0);
                    let fits = |way: &str| line(&hit.detail.with(way), None).size().x <= room;
                    let (way, cut) = ux::cut_front(&hit.detail.way, hit.detail.sep, fits);
                    let g = line(&hit.detail.with(&way), Some(room).filter(|_| cut));
                    paint.galley(pos2(row.right() - GAP - g.size().x, row.center().y - g.size().y / 2.0), g, p.text_secondary.into());
                    if cut {
                        resp.clone().on_hover_text(&detail);
                    }
                }
                if resp.clicked() {
                    picked = Some(hit.target.clone());
                }
                y += ROW;
                n += 1;
            }
        }
        picked
    });
    shell.home_search.seen = groups.iter().flat_map(|(_, h)| h).nth(shell.home_search.highlight).map(|h| h.target.clone());
    shell.home_search.drawn = groups.iter().flat_map(|(_, h)| h).map(|h| h.target.clone()).collect();
    if let Some(target) = picked {
        run(shell, target);
        return;
    }
    let outside = ui.input(|i| i.pointer.any_pressed() && !i.pointer.interact_pos().is_some_and(|pos| r.contains(pos) || field.contains(pos)));
    if outside {
        close(shell);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actions::tests::shell;
    use crate::state::{RecentSort, RecentView};
    use crate::theme::ThemeKind;

    fn rows(shell: &Shell) -> Vec<(Target, ux::Icon, String)> {
        actions(shell).into_iter().map(|h| (h.target, *h.icon, h.label)).collect()
    }

    fn row(id: &'static str, icon: ux::Icon, label: &str) -> (Target, ux::Icon, String) {
        (Target::Action(id), icon, label.to_string())
    }

    #[test]
    fn the_lists_actions_are_worded_and_drawn_as_they_were() {
        let (mut shell, ..) = shell();
        shell.state.theme = ThemeKind::Light;
        shell.state.recent_view = RecentView::List;
        shell.state.recent_sort = RecentSort::LastOpened;
        assert_eq!(
            rows(&shell),
            [
                row("file.new", icons::PLUS, "New project"),
                row("file.open", icons::FOLDER, "Open project…"),
                row("home.pin-folder", icons::PLUS, "Pin a folder"),
                row("home.appearance", icons::MOON, "Switch to the dark appearance"),
                row("home.recent-view", icons::GRID, "Show recent projects as a gallery"),
                row("home.recent-sort", icons::LIST, "Sort recent projects by name"),
            ]
        );
        shell.state.theme = ThemeKind::Dark;
        shell.state.recent_view = RecentView::Gallery;
        let flipped: Vec<_> = rows(&shell).into_iter().skip(3).take(2).collect();
        let wanted = [
            row("home.appearance", icons::SUN, "Switch to the light appearance"),
            row("home.recent-view", icons::LIST, "Show recent projects as a list"),
        ];
        assert_eq!(flipped, wanted);
    }

    #[test]
    fn the_list_shows_a_row_while_its_action_is_available() {
        let open = Target::Action("file.open");
        let shown = |shell: &Shell| rows(shell).into_iter().map(|(target, ..)| target).collect::<Vec<_>>();
        let (mut shell, ..) = shell();
        crate::new_project::open(&mut shell);
        assert!(!shown(&shell).contains(&open) && !crate::actions::available(&shell, "file.open"));
        shell.new_project = None;
        assert!(shown(&shell).contains(&open) && crate::actions::available(&shell, "file.open"));
        shell.services.projects = None;
        assert!(!shown(&shell).contains(&open) && !shown(&shell).contains(&Target::Action("file.new")));
    }

    #[test]
    fn projects_are_left_out_while_a_folder_pick_waits() {
        let (mut shell, ..) = shell();
        shell.state.pinned = vec!["/pinned".into()];
        shell.state.remember("Shop", std::path::Path::new("/shop.archforge"), 0);
        let groups = |shell: &Shell| hits(shell, "").into_iter().map(|(heading, _)| heading).collect::<Vec<_>>();
        assert_eq!(groups(&shell)[..2], [tr("Projects"), tr("Pinned folders")]);
        shell.picking = Some((crate::Pick::Pin, std::sync::mpsc::channel().1));
        assert_eq!(groups(&shell), [tr("Pinned folders"), tr("Actions")]);
    }

    #[test]
    fn a_project_found_twice_is_listed_once() {
        let (mut shell, ..) = shell();
        let found = |path: &str| Found { path: path.into(), label: "Billing".into(), detail: Detail::default(), text: fold("Billing") };
        shell.home_search.found = vec![found("/w/Billing.archforge"), found("/w/Billing.archforge"), found("/w/Other.archforge")];
        let projects = hits(&shell, "").into_iter().find(|(heading, _)| *heading == tr("Projects")).map(|(_, rows)| rows).unwrap_or_default();
        let paths: Vec<Target> = projects.into_iter().map(|h| h.target).collect();
        assert_eq!(paths, [Target::Project("/w/Billing.archforge".into()), Target::Project("/w/Other.archforge".into())]);
    }

    #[test]
    fn the_search_ignores_capitals_and_accents_and_keeps_the_order() {
        let (mut shell, ..) = shell();
        for name in ["ﾞDraft", "Prüfstand", "Straße", "Bestellungen prüfen"] {
            shell.state.remember(name, &std::env::temp_dir().join(format!("{name}.archforge")), 1);
        }
        shell.state.pin(&std::env::temp_dir().join("ﾞDraft"));
        let rows = |group: &str, query: &str| {
            let groups = hits(&shell, query);
            let found = groups.into_iter().find(|(heading, _)| heading == group);
            found.map(|(_, rows)| rows.into_iter().map(|h| h.label).collect::<Vec<_>>()).unwrap_or_default()
        };
        assert_eq!(rows("Projects", "bestellung"), ["Bestellungen prüfen"]);
        assert_eq!(rows("Projects", "prufen"), ["Bestellungen prüfen"]);
        assert_eq!(rows("Projects", "STRASSE"), ["Straße"]);
        assert_eq!(rows("Projects", "PRÜF"), ["Bestellungen prüfen", "Prüfstand"]);
        assert_eq!(rows("Projects", "pruf stand"), ["Prüfstand"]);
        assert_eq!(rows("Projects", "ﾞDraft"), ["ﾞDraft"], "a name that starts with a mark finds itself");
        assert_eq!(rows("Pinned folders", "ﾞDraft"), ["ﾞDraft"], "and so does a pinned folder by its name");
    }

    #[test]
    fn running_an_action_row_closes_the_search_and_runs_it() {
        let (mut shell, ..) = shell();
        let dark = shell.state.theme.is_dark();
        shell.home_search.open = true;
        run(&mut shell, Target::Action("home.appearance"));
        assert!(!shell.home_search.open);
        assert_ne!(shell.state.theme.is_dark(), dark);
    }
}
