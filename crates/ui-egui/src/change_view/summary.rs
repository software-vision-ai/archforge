use std::sync::Arc;

use archforge_mof::Universe;
use archforge_notations::differences::{CardField, ElementCard, ElementSides, ListKind};
use egui::{Galley, Rect, Stroke, StrokeKind, pos2};

use super::cards::worded;
use crate::Shell;
use crate::i18n::{fmt, tr, trn};
use crate::model_words::{kind_label, property_label};
use crate::notation_ui::NotationUi;
use crate::settings::control;
use crate::ux::{self, Palette, types};

const MOST_SAID: usize = 3;
const LONGEST_VALUE: usize = 40;
const INSET: f32 = 20.0;
const HEAD_MID: f32 = 25.5;
const BODY_AT: f32 = 46.5;
const BELOW: f32 = 20.5;
const MOST_ROWS: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Words {
    pub(super) head: String,
    pub(super) body: String,
}

pub(super) fn words(uis: &[&'static dyn NotationUi], universe: &Universe, sides: &ElementSides, listed: bool) -> Words {
    let (Some(was), Some(is)) = (&sides.before, &sides.after) else {
        let (head, body) = if sides.before.is_none() {
            (tr("This element was added"), tr("It is only on the After side, so there is nothing to compare."))
        } else {
            (tr("This element was removed"), tr("It is only on the Before side, so there is nothing to compare."))
        };
        return Words { head, body };
    };
    let mut said = differences(uis, universe, (was, is), &sides.fields);
    let shows_other = || from_to(&tr("What it shows changed from {from} to {to}."), &name(was), &name(is));
    if joins_others(sides) {
        said.insert(0, shows_other());
    }
    let owner = sides.lists.after.iter().any(|l| l.kind == ListKind::Ownership && l.rows.iter().any(|r| r.change.is_some()));
    let (members, relationships) = (sides.lists.member_changes, sides.lists.relationship_changes);
    if said.is_empty() && !owner && members == 0 && relationships == 0 {
        if was.name != is.name {
            return Words { head: trn("{n} value changed", "{n} values changed", 1), body: shows_other() };
        }
        let head = if listed { tr("Only what these cards don't show changed") } else { tr("The cards show no difference") };
        return Words { head, body: tr("The cards show the same on both sides.") };
    }
    let count = said.len();
    said.truncate(MOST_SAID);
    if count > MOST_SAID {
        said.push(trn("{n} more value changed.", "{n} more values changed.", count.saturating_sub(MOST_SAID) as u64));
    }
    if owner {
        said.push(tr("The owner changed."));
    }
    said.push(tr("Each difference is marked on the cards below."));
    let heads = [
        (count > 0).then(|| trn("{n} value changed", "{n} values changed", count as u64)),
        (members > 0).then(|| trn("{n} member changed", "{n} members changed", members as u64)),
        (relationships > 0).then(|| trn("{n} relationship changed", "{n} relationships changed", relationships as u64)),
    ];
    let both = |these: String, those: String| fmt(&tr("{these} · {those}"), &[("these", &these), ("those", &those)]);
    let head = heads.into_iter().flatten().reduce(both).unwrap_or_else(|| tr("The owner changed"));
    Words { head, body: joined(&said) }
}

pub(super) fn joins_others(sides: &ElementSides) -> bool {
    let shown = |card: &Option<ElementCard>| card.as_ref().and_then(|c| c.name.clone());
    sides.lists.ends_moved && shown(&sides.before) != shown(&sides.after)
}

fn name(card: &ElementCard) -> String {
    short(&card.name.clone().filter(|n| !n.is_empty()).unwrap_or_else(|| tr("Unnamed")))
}

fn differences(uis: &[&'static dyn NotationUi], universe: &Universe, (was, is): (&ElementCard, &ElementCard), fields: &[CardField]) -> Vec<String> {
    let mut said = Vec::new();
    if is.renamed_from(was) {
        said.push(from_to(&tr("The name changed from {from} to {to}."), &name(was), &name(is)));
    }
    if was.class != is.class {
        said.push(from_to(&tr("The kind changed from {from} to {to}."), &kind_label(uis, universe, was.class), &kind_label(uis, universe, is.class)));
    }
    said.extend(fields.iter().filter(|f| f.changed).map(|f| field_said(uis, universe, f)));
    said
}

fn field_said(uis: &[&'static dyn NotationUi], universe: &Universe, field: &CardField) -> String {
    let property = property_label(uis, universe, field.prop).unwrap_or_else(|| tr("Unknown"));
    let named = |template: String| fmt(&template, &[("property", &property)]);
    match (&field.before, &field.after) {
        (Some(was), Some(is)) => {
            let value = |v| short(&worded(uis, universe, field.prop, v));
            from_to(&named(tr("{property} changed from {from} to {to}.")), &value(was), &value(is))
        }
        (Some(_), None) => named(tr("{property} is only on the Before side.")),
        (None, _) => named(tr("{property} is only on the After side.")),
    }
}

fn from_to(template: &str, from: &str, to: &str) -> String {
    let with_from = |part: &str| fmt(part, &[("from", from)]);
    template.split_once("{to}").map_or_else(|| with_from(template), |(start, end)| format!("{}{to}{}", with_from(start), with_from(end)))
}

fn short(value: &str) -> String {
    let flat = value.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= LONGEST_VALUE { flat } else { format!("{}…", flat.chars().take(LONGEST_VALUE).collect::<String>()) }
}

fn joined(sentences: &[String]) -> String {
    let mut all = String::new();
    for sentence in sentences {
        if !all.is_empty() && !all.ends_with('。') {
            all.push(' ');
        }
        all.push_str(sentence);
    }
    all
}

pub(super) fn laid_out(paint: &egui::Painter, p: &Palette, words: &Words, width: f32) -> Arc<Galley> {
    ux::galley_rows(paint, &words.body, types::UI, p.text_secondary, Some((width - 2.0 * INSET).max(0.0)), MOST_ROWS)
}

pub(super) fn height(body: &Galley) -> f32 {
    BODY_AT + body.size().y + BELOW
}

pub(super) fn draw(shell: &mut Shell, clip: &egui::Ui, p: &Palette, area: Rect, words: &Words, body: Arc<Galley>) {
    let paint = clip.painter().clone();
    let whole = format!("{}, {}", words.head, words.body);
    let _ = control(shell, clip, "workspace.change-view.summary", "status", area, false).on_hover_text(&whole).accessible_name(whole);
    paint.rect_filled(area, 10.0, p.surface);
    paint.rect_stroke(area, 10.0, Stroke::new(1.0, p.border), StrokeKind::Inside);
    let x = area.left() + INSET;
    ux::text_mid(&paint, x, area.top() + HEAD_MID, &words.head, types::LEAD_STRONG, p.text, Some((area.width() - 2.0 * INSET).max(0.0)));
    paint.galley(pos2(x, area.top() + BODY_AT), body, p.text_secondary.into());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_go_in_once_in_either_order() {
        assert_eq!(from_to("from {from} to {to}.", "{to}", "{from}"), "from {to} to {from}.");
        assert_eq!(from_to("{to} after {from}", "a", "b"), "b after a");
        assert_eq!(from_to("only {from}", "a", "b"), "only a");
    }

    #[test]
    fn a_long_value_is_cut_on_a_character() {
        assert_eq!(short("two\n  lines"), "two lines");
        let limit = "é".repeat(LONGEST_VALUE);
        assert_eq!(short(&limit), limit);
        assert_eq!(short(&format!("{limit}é")), format!("{limit}…"));
    }

    #[test]
    fn sentences_join_as_their_script_does() {
        let join = |list: [&str; 2]| joined(&list.map(str::to_string));
        assert_eq!(join(["One.", "Two."]), "One. Two.");
        assert_eq!(join(["一。", "二。"]), "一。二。");
    }
}
