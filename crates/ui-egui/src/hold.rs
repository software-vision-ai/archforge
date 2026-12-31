use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use crate::close_ask::Ask;
use crate::notation_ui::EndedText;
use crate::{Opened, Shell, chat_panel, editing};

pub const CHAT_SETTLE_LIMIT: u64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatSettling {
    Waiting,
    Settled,
    Refused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldRefused {
    Another,
    NoProject,
    Gesture,
    Editing,
    Description,
    ChatRunning,
}

struct Hold {
    was_read_only: bool,
    handed_over: bool,
    chat_since: Option<u64>,
    until_closed: bool,
    typed: Vec<EndedText>,
}

pub(crate) enum Waiting {
    Show(PathBuf),
    Home,
    Open(PathBuf),
    Opened(Box<Opened>),
    Close(PathBuf),
    SaveAndClose(PathBuf),
    Discard(PathBuf, bool),
    Quit,
}

#[derive(Default)]
pub(crate) struct Holding {
    hold: Option<Hold>,
    waiting: VecDeque<Waiting>,
    failed: bool,
    held: Option<(PathBuf, String)>,
    closing: Option<(PathBuf, Hold)>,
    pub(crate) reopen: Vec<PathBuf>,
    reopening: Option<PathBuf>,
}

impl Holding {
    pub(crate) fn keep_until_closed(&mut self) -> Vec<EndedText> {
        let Some(hold) = self.hold.as_mut() else { return Vec::new() };
        hold.until_closed = true;
        std::mem::take(&mut hold.typed)
    }

    pub(crate) fn until_closed(&self) -> bool {
        self.hold.as_ref().is_some_and(|h| h.until_closed)
    }

    pub(crate) fn let_go(&mut self, path: &Path) {
        if self.until_closed() {
            self.closing = self.hold.take().map(|hold| (path.to_path_buf(), hold));
            self.failed = true;
        }
    }

    pub(crate) fn hold_again(&mut self, path: &Path) {
        if self.closing.as_ref().is_some_and(|(held, _)| held == path) {
            self.hold = self.closing.take().map(|(_, hold)| hold);
            self.forget_quit();
        }
    }

    pub(crate) fn closed(&mut self, path: &Path, shown: bool) -> bool {
        if self.closing.as_ref().is_some_and(|(held, _)| held == path) {
            self.closing = None;
            return true;
        }
        if shown && self.until_closed() {
            self.hold = None;
            self.failed = true;
            return true;
        }
        false
    }

    pub(crate) fn forget_quit(&mut self) {
        if self.until_closed() {
            self.waiting.retain(|w| !matches!(w, Waiting::Quit));
        }
    }

    pub(crate) fn quit_waits(&self) -> bool {
        self.waiting.iter().any(|w| matches!(w, Waiting::Quit))
    }

    pub(crate) fn pending(&self) -> bool {
        self.hold.is_some() || self.closing.is_some() || !self.waiting.is_empty()
    }

    pub(crate) fn when_free(&mut self, typed: Vec<EndedText>) -> Vec<EndedText> {
        match self.hold.as_mut() {
            Some(hold) if !hold.until_closed => {
                hold.typed.extend(typed);
                Vec::new()
            }
            _ => typed,
        }
    }

    pub(crate) fn writes_stopped(&self) -> bool {
        self.hold.as_ref().is_some_and(|h| h.handed_over)
    }
}

impl Shell {
    pub(crate) fn open_waits(&self) -> bool {
        self.holding.waiting.iter().any(|w| matches!(w, Waiting::Open(_) | Waiting::Opened(_)))
    }

    pub fn is_held(&self) -> bool {
        self.holding.hold.is_some()
    }

    pub fn begin_hold(&mut self) -> Result<(), HoldRefused> {
        if self.holding.pending() {
            return Err(HoldRefused::Another);
        }
        let session = self.session.as_mut().ok_or(HoldRefused::NoProject)?;
        let was_read_only = session.read_only();
        session.set_read_only(true).map_err(|_| HoldRefused::Gesture)?;
        self.holding.hold = Some(Hold { was_read_only, handed_over: false, chat_since: None, until_closed: false, typed: Vec::new() });
        self.loads.call_off();
        Ok(())
    }

    pub fn settle_chat(&mut self) -> ChatSettling {
        let now = chat_panel::clock(self).now;
        let Some(hold) = self.holding.hold.as_mut() else { return ChatSettling::Refused };
        let first = hold.chat_since.is_none();
        let since = *hold.chat_since.get_or_insert(now);
        if first {
            chat_panel::leaving(self);
        }
        if chat_panel::settled(self) {
            return ChatSettling::Settled;
        }
        if now.saturating_sub(since) < CHAT_SETTLE_LIMIT {
            return ChatSettling::Waiting;
        }
        log::warn!("Chat did not settle within {CHAT_SETTLE_LIMIT} s; the operation is refused");
        self.fail_hold();
        ChatSettling::Refused
    }

    pub fn hand_over_held(&mut self) -> bool {
        let Some(hold) = &self.holding.hold else { return false };
        if !hold.handed_over && self.viewing.is_none() && self.shown_unsaved() {
            self.written = None;
        }
        self.write_changes();
        let revision = self.session.as_ref().map(|s| s.revision());
        if revision.is_none() || self.written != revision {
            return false;
        }
        if let Some(hold) = self.holding.hold.as_mut() {
            hold.handed_over = true;
        }
        true
    }

    pub fn end_hold(&mut self) {
        let typed = self.finish_hold();
        if let Some(refused) = editing::take(self, typed) {
            self.canvas.notice = Some(refused);
        }
    }

    pub(crate) fn finish_hold(&mut self) -> Vec<EndedText> {
        let Some(hold) = self.holding.hold.take() else { return Vec::new() };
        self.holding.failed = false;
        if let Some(session) = self.session.as_mut()
            && let Err(e) = session.set_read_only(hold.was_read_only)
        {
            log::warn!("the session's read-only state could not be put back: {e}");
        }
        hold.typed
    }

    pub fn fail_hold(&mut self) {
        if self.is_held() {
            self.holding.held = self.project.as_ref().map(|p| (p.path.clone(), p.name.clone()));
            self.end_hold();
            self.holding.failed = true;
        }
    }

    pub(crate) fn remember(&mut self, action: Waiting) -> bool {
        if let Waiting::Open(path) = &action
            && (self.tabs.iter().any(|t| t.path == *path && t.closing()) || self.holding.reopen.contains(path))
        {
            if !self.holding.reopen.contains(path) {
                self.holding.reopen.push(path.clone());
            }
            return true;
        }
        let behind_closing = matches!(action, Waiting::Quit) && self.holding.closing.is_some();
        if !(self.is_held() || behind_closing) || (self.holding.until_closed() && matches!(action, Waiting::Close(_) | Waiting::Discard(_, false))) {
            return false;
        }
        if !(matches!(action, Waiting::Quit) && self.holding.waiting.iter().any(|w| matches!(w, Waiting::Quit))) {
            self.holding.waiting.push_back(action);
        }
        true
    }

    pub(crate) fn run_after_hold(&mut self, ctx: &egui::Context) {
        while !self.is_held() && self.holding.closing.is_none() && self.ask.is_none() && !self.quitting() {
            let Some(action) = self.holding.waiting.pop_front() else { return };
            let failed = self.holding.failed;
            match action {
                Waiting::Show(path) => self.tab_of(&path).into_iter().for_each(|i| self.activate(i)),
                Waiting::Home => self.go_home(),
                Waiting::Open(path) => self.open_path(&path),
                Waiting::Opened(opened) => self.open_project(*opened),
                Waiting::Quit if failed && !(0..self.tabs.len()).any(|i| self.quit_asks(i)) => {
                    let Some((path, held)) = self.holding.held.clone().filter(|(path, _)| self.tab_of(path).is_some()) else {
                        return self.start_quit(ctx);
                    };
                    self.quitting = true;
                    self.ask = Some(Ask::HoldFailed { path, held });
                }
                Waiting::Quit => self.start_quit(ctx),
                Waiting::Close(path) | Waiting::SaveAndClose(path) | Waiting::Discard(path, _) if failed => self.ask_before_closing(&path),
                Waiting::Close(path) => self.tab_of(&path).into_iter().for_each(|i| self.close_tab(i)),
                Waiting::SaveAndClose(path) => self.tab_of(&path).into_iter().for_each(|i| self.save_and_close(i)),
                Waiting::Discard(path, reset) => self.tab_of(&path).into_iter().for_each(|i| self.discard_tab(i, reset)),
            }
        }
    }

    pub(crate) fn reopen_after_closing(&mut self) {
        if self.is_held() || self.picking.is_some() || self.quitting() || self.quit_confirmed {
            return;
        }
        for path in std::mem::take(&mut self.holding.reopen) {
            let ready = match self.tabs.iter().find(|t| t.path == path) {
                Some(tab) => !tab.closing(),
                None => self.opening.is_none() && self.new_project.is_none(),
            };
            if ready {
                let (shown, idle) = (self.open_error.take(), self.opening.is_none());
                let picker = self.picker_error.take();
                self.open_path(&path);
                self.picker_error = picker;
                if idle && self.opening.is_some() {
                    self.holding.reopening = Some(path);
                } else if self.open_error.is_some() {
                    self.holding.reopening = Some(path);
                    let why = self.open_error.take();
                    self.opened(why);
                }
                if self.open_error.is_none() {
                    self.open_error = shown;
                }
            } else {
                self.holding.reopen.push(path);
            }
        }
    }

    pub(crate) fn reopen_due(&self) -> bool {
        !self.holding.reopen.is_empty() && !self.quitting() && !self.quit_confirmed
    }

    pub(crate) fn opened(&mut self, why: Option<String>) {
        let reopen = self.holding.reopening.take();
        self.failures += u64::from(why.is_some());
        self.open_error = match (why, reopen) {
            (Some(why), Some(path)) => {
                let name = self.state.recent.iter().find(|r| r.path == path).map_or_else(|| path.display().to_string(), |r| r.name.clone());
                Some(crate::i18n::fmt(&crate::i18n::tr("{key}: {problem}"), &[("key", &name), ("problem", &why)]))
            }
            (None, Some(_)) => self.open_error.take(),
            (why, None) => why,
        };
    }

    fn ask_before_closing(&mut self, path: &std::path::Path) {
        let Some(i) = self.tab_of(path) else { return };
        if self.tab_unsaved(i) || self.stopped_outside(i).is_some() || self.tabs[i].close_error.is_some() {
            self.close_tab(i);
        } else {
            let held = self.holding.held.as_ref().map_or_else(|| self.tabs[i].name.clone(), |(_, name)| name.clone());
            self.ask = Some(Ask::HoldFailed { path: path.to_path_buf(), held });
        }
    }
}
