use egui::{Event, IMEPurpose, ImeEvent, Key, Modifiers, Rect, output::IMEOutput};

const MAX_TYPED: usize = 1024;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MenuFilter {
    text: String,
    composing: usize,
}

impl MenuFilter {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    pub fn clear(&mut self) {
        *self = MenuFilter::default();
    }

    pub fn take(&mut self, ui: &egui::Ui) -> bool {
        ui.input_mut(|i| {
            let there = i.events.len();
            i.events.retain(|e| !self.read(e));
            i.events.len() < there
        })
    }

    fn read(&mut self, e: &Event) -> bool {
        let nothing = |t: &str| t.chars().all(|c| matches!(c, '\n' | '\r'));
        match e {
            Event::Text(text) | Event::Ime(ImeEvent::Preedit { text, .. } | ImeEvent::Commit(text)) if nothing(text) => {
                let composed = self.composing > 0;
                self.put("");
                return composed;
            }
            Event::Ime(ImeEvent::Preedit { text, .. }) => self.composing = self.put(text),
            Event::Text(text) | Event::Paste(text) | Event::Ime(ImeEvent::Commit(text)) => {
                self.put(text);
            }
            Event::Ime(ImeEvent::DeleteSurrounding { before_chars, .. }) => self.take_back(*before_chars),
            Event::Key { key: Key::Backspace, pressed: true, modifiers, .. } if modifiers.matches_logically(Modifiers::NONE) => {
                let back = usize::from(self.composing == 0);
                self.put("");
                self.take_back(back);
            }
            _ => return false,
        }
        true
    }

    fn put(&mut self, typed: &str) -> usize {
        self.text.truncate(self.text.len().saturating_sub(std::mem::take(&mut self.composing)));
        let at = self.text.len();
        let room = MAX_TYPED.saturating_sub(self.text.chars().count());
        let typed = typed.chars().map(|c| if c.is_control() { ' ' } else { c });
        let first = self.text.is_empty();
        self.text.extend(typed.skip_while(|c| first && c.is_whitespace()).take(room));
        self.text.len() - at
    }

    fn take_back(&mut self, chars: usize) {
        let composed = self.text.split_off(self.text.len().saturating_sub(self.composing));
        for _ in 0..chars {
            self.text.pop();
        }
        self.text.push_str(&composed);
    }
}

impl From<&str> for MenuFilter {
    fn from(typed: &str) -> MenuFilter {
        let mut filter = MenuFilter::default();
        filter.put(typed);
        filter
    }
}

pub fn input_method_at(ui: &egui::Ui, at: Rect, end: f32) {
    let cursor_rect = Rect::from_min_max(egui::pos2(end, at.top()), egui::pos2(end, at.bottom()));
    let ime = IMEOutput { purpose: IMEPurpose::Normal, rect: at, cursor_rect, should_interrupt_composition: false };
    ui.output_mut(|o| {
        o.ime.get_or_insert(ime);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(t: &str) -> Event {
        Event::Text(t.into())
    }

    fn composing(t: &str) -> Event {
        Event::Ime(ImeEvent::Preedit { text: t.into(), active_range_chars: None })
    }

    fn composed(t: &str) -> Event {
        Event::Ime(ImeEvent::Commit(t.into()))
    }

    fn back() -> Event {
        Event::Key { key: Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE }
    }

    fn after(events: &[Event]) -> (String, Vec<bool>) {
        let mut filter = MenuFilter::default();
        let took = events.iter().map(|e| filter.read(e)).collect();
        (filter.text, took)
    }

    fn reads(events: &[Event]) -> String {
        after(events).0
    }

    #[test]
    fn what_is_typed_is_read_in_the_order_it_came() {
        assert_eq!(reads(&[text("d"), text("x"), back(), text("e")]), "de");
        assert_eq!(reads(&[back(), text("ab"), back(), back(), back(), text("c")]), "c");
        assert_eq!(reads(&[text("e\u{301}"), text("x"), back()]), "e\u{301}");
        assert_eq!(reads(&[text("Sh"), Event::Paste("op\n› Desk\t".into())]), "Shop › Desk ", "a paste, its breaks as spaces");
        let shifted = Event::Key { key: Key::Backspace, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::COMMAND };
        assert_eq!(after(&[text("ab"), shifted]), ("ab".into(), vec![true, false]), "another key's");
        let let_go = Event::Key { key: Key::Backspace, physical_key: None, pressed: false, repeat: false, modifiers: Modifiers::NONE };
        assert_eq!(after(&[text("ab"), let_go]), ("ab".into(), vec![true, false]));
    }

    #[test]
    fn a_composition_filters_as_it_is_composed_and_is_put_in_once() {
        assert_eq!(reads(&[text("a"), composing("つ"), composing("つく")]), "aつく");
        assert_eq!(reads(&[text("a"), composing("つく"), composed("机"), text("b")]), "a机b");
        assert_eq!(reads(&[text("a"), composing("つく"), composing(""), text("b")]), "ab", "given up");
        assert_eq!(reads(&[text("a"), composing("つく"), composed("")]), "a", "given up, as other systems say it");
        assert_eq!(reads(&[text("a"), composing("つく"), back()]), "a", "a key it did not take");
        assert_eq!(reads(&[text("a"), composing("つく"), text("b"), composed("机")]), "ab机");
        let rest = Event::Ime(ImeEvent::DeleteSurrounding { before_chars: 2, after_chars: 1 });
        assert_eq!(reads(&[text("abc"), composing("つ"), rest]), "aつ");
        let nothing = [composing(""), composed(""), composed("\n"), composing("\r\n"), text("\n"), text("")];
        assert_eq!(after(&nothing), (String::new(), vec![false; 6]), "nothing is typed");
        for ends in nothing {
            let events = [text("a"), composing("つく"), ends, text("b")];
            assert_eq!(after(&events[..3]), ("a".into(), vec![true; 3]), "ended by {:?}", events[2]);
            assert_eq!(reads(&events), "ab", "ended by {:?}", events[2]);
        }
    }

    #[test]
    fn a_filter_starts_with_no_space_and_has_an_end() {
        assert_eq!(after(&[text(" "), text("a"), text(" ")]), ("a ".into(), vec![true; 3]));
        assert_eq!(reads(&[composing("\u{3000}"), composed("\u{3000}机")]), "机");
        assert_eq!(reads(&[text(&"é".repeat(MAX_TYPED + 5)), text("x")]), "é".repeat(MAX_TYPED));
    }
}
