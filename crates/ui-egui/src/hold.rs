//! The project hold (`docs/design/versioning.md`, section 6): whatever replaces the session holds
//! the project still from before its first step until it has ended, one at a time. Showing another
//! tab or Home, opening, closing and quitting wait and run when it ends; a close or a quit that
//! waited through a failed hold asks again, so it never acts on a state the person did not see.
//! An opening of a project whose tab is closing waits apart, for the closing to end, and holds
//! nothing up meanwhile (AR-748).

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use crate::close_ask::Ask;
use crate::{Opened, Shell, chat_panel};

/// The most seconds Chat may take to settle for a hold, past a turn's own grace to stop.
pub const CHAT_SETTLE_LIMIT: u64 = 30;

/// How far Chat has settled for the hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChatSettling {
    Waiting,
    Settled,
    /// There is no hold, or the time limit passed and the hold ended as failed: the operation stops.
    Refused,
}

/// Why a hold did not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HoldRefused {
    /// Another hold runs, or what waited for the last one has not run yet.
    Another,
    NoProject,
    /// A gesture runs, which would still end in a change.
    Gesture,
    /// An editor, a drawing under way, a drag or a dialog is open: finished or cancelled first.
    Editing,
    /// A description or a skill's text could not be written, and is kept for the person to see.
    Description,
    /// A Chat turn runs: the question is up, and what was asked for runs if the answer goes on.
    ChatRunning,
}

/// A hold under way: whether the session was read-only before it, and whether the latest rows have
/// gone to the host, after which no more go.
struct Hold {
    was_read_only: bool,
    handed_over: bool,
    /// When Chat began to settle for this hold, by the panel's clock.
    chat_since: Option<u64>,
    /// Whether what happened could not be told, so that only closing the project ends the hold.
    until_closed: bool,
}

/// An action that waits for the hold to end.
pub(crate) enum Waiting {
    Show(PathBuf),
    Home,
    Open(PathBuf),
    Opened(Box<Opened>),
    Close(PathBuf),
    /// Save was answered to the closing's question.
    SaveAndClose(PathBuf),
    /// Don't save (`true`) or Close without writing (`false`) was answered to it.
    Discard(PathBuf, bool),
    Quit,
}

/// The hold under way, what waits for it, and whether the hold just ended failed.
#[derive(Default)]
pub(crate) struct Holding {
    hold: Option<Hold>,
    waiting: VecDeque<Waiting>,
    failed: bool,
    /// The path and name of the project the failed hold held, which the question after it names.
    held: Option<(PathBuf, String)>,
    /// The hold of a project held until closed, while its closing is under way, with its path.
    closing: Option<(PathBuf, Hold)>,
    /// The projects asked to open while their tabs were closing, once each, in the order asked
    /// (AR-748). They are no change under way: a hold in another tab starts meanwhile.
    pub(crate) reopen: Vec<PathBuf>,
    /// The project of the one waiting that the opening under way reopens.
    reopening: Option<PathBuf>,
}

impl Holding {
    /// Keeps the hold until its project is closed.
    pub(crate) fn keep_until_closed(&mut self) {
        if let Some(hold) = self.hold.as_mut() {
            hold.until_closed = true;
        }
    }

    /// Whether the hold lasts until its project is closed.
    pub(crate) fn until_closed(&self) -> bool {
        self.hold.as_ref().is_some_and(|h| h.until_closed)
    }

    /// The project at `path`, held until closed, is closing: nothing holds meanwhile, and what
    /// waited asks again, as after any hold that failed. The hold is kept for a closing refused.
    pub(crate) fn let_go(&mut self, path: &Path) {
        if self.until_closed() {
            self.closing = self.hold.take().map(|hold| (path.to_path_buf(), hold));
            self.failed = true;
        }
    }

    /// The closing of the project at `path` was refused or lost: if it was held until closed it is
    /// held again, what happened still not being known, and a quit that waited for it is off.
    pub(crate) fn hold_again(&mut self, path: &Path) {
        if self.closing.as_ref().is_some_and(|(held, _)| held == path) {
            self.hold = self.closing.take().map(|(_, hold)| hold);
            self.forget_quit();
        }
    }

    /// The project at `path`, `shown` or not, has really closed. Gives whether that ended a hold
    /// kept until closed, whether its closing went through the host or there is no host to ask.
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

    /// Keep open was answered while held until closed: a quit that waited for that closing is off.
    pub(crate) fn forget_quit(&mut self) {
        if self.until_closed() {
            self.waiting.retain(|w| !matches!(w, Waiting::Quit));
        }
    }

    /// Whether a quit waits for the hold.
    pub(crate) fn quit_waits(&self) -> bool {
        self.waiting.iter().any(|w| matches!(w, Waiting::Quit))
    }

    /// Whether a hold runs or something still waits for one.
    pub(crate) fn pending(&self) -> bool {
        self.hold.is_some() || self.closing.is_some() || !self.waiting.is_empty()
    }

    /// Whether the latest rows have gone over, so that no more may.
    pub(crate) fn writes_stopped(&self) -> bool {
        self.hold.as_ref().is_some_and(|h| h.handed_over)
    }
}

impl Shell {
    /// Whether an opening, or a project opened, waits for the hold to end: either takes a tab.
    pub(crate) fn open_waits(&self) -> bool {
        self.holding.waiting.iter().any(|w| matches!(w, Waiting::Open(_) | Waiting::Opened(_)))
    }

    /// Whether the project shown is held still.
    pub fn is_held(&self) -> bool {
        self.holding.hold.is_some()
    }

    /// Starts the hold: the session shown becomes read-only.
    pub fn begin_hold(&mut self) -> Result<(), HoldRefused> {
        if self.holding.pending() {
            return Err(HoldRefused::Another);
        }
        let session = self.session.as_mut().ok_or(HoldRefused::NoProject)?;
        let was_read_only = session.read_only();
        session.set_read_only(true).map_err(|_| HoldRefused::Gesture)?;
        self.holding.hold = Some(Hold { was_read_only, handed_over: false, chat_since: None, until_closed: false });
        // Whatever follows replaces what shows, so no step may land on it.
        self.loads.call_off();
        Ok(())
    }

    /// One look at Chat for the hold, once per frame until it answers: the first ends the turn
    /// running, as leaving the tab does. Settled once the turn's end is written and the held
    /// project's questions, writes, deletions and restorations have been answered. Past
    /// [`CHAT_SETTLE_LIMIT`] the hold ends as failed.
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

    /// Hands the latest model to the host and stops handing any over for the rest of the hold. False,
    /// with handing over left on, without a hold or when nothing could be handed over (a drag still
    /// runs, or a version is in view); the host's writer says when what it was handed is not written.
    ///
    /// Whatever takes the place of current work comes by here first, once a save under way has answered. So this
    /// is where unsaved work goes over whole, though the host had it before: a save or a closing that was refused
    /// may have left the project without it. Where it is there, the host writes the mark of unsaved work and no more.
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

    /// Ends the hold: the session shown is as read-only as before it, and what waited runs from the
    /// next frame. A replacement that took the session's place sets its own state after this.
    pub fn end_hold(&mut self) {
        let Some(hold) = self.holding.hold.take() else { return };
        self.holding.failed = false;
        if let Some(session) = self.session.as_mut()
            && let Err(e) = session.set_read_only(hold.was_read_only)
        {
            log::warn!("the session's read-only state could not be put back: {e}");
        }
    }

    /// [`Shell::end_hold`] for a hold that failed: a close or a quit that waited asks again.
    pub fn fail_hold(&mut self) {
        if self.is_held() {
            self.holding.held = self.project.as_ref().map(|p| (p.path.clone(), p.name.clone()));
            self.end_hold();
            self.holding.failed = true;
        }
    }

    /// While held, keeps `action` for when the hold ends (a quit once) and gives true; an opening
    /// of a project whose tab is closing is kept, once, for [`Shell::reopen_after_closing`].
    pub(crate) fn remember(&mut self, action: Waiting) -> bool {
        // Shown now, the tab would go with its closing, and the opening asked for with it (AR-748).
        // One already waiting takes it too, its tab closed meanwhile (AR-748).
        if let Waiting::Open(path) = &action
            && (self.tabs.iter().any(|t| t.path == *path && t.closing()) || self.holding.reopen.contains(path))
        {
            if !self.holding.reopen.contains(path) {
                self.holding.reopen.push(path.clone());
            }
            return true;
        }
        // Closing is what ends a hold kept until closed, and only without writing anything back.
        // A quit waits for a held project's closing too: a refusal must find the window still there.
        let behind_closing = matches!(action, Waiting::Quit) && self.holding.closing.is_some();
        if !(self.is_held() || behind_closing) || (self.holding.until_closed() && matches!(action, Waiting::Close(_) | Waiting::Discard(_, false))) {
            return false;
        }
        if !(matches!(action, Waiting::Quit) && self.holding.waiting.iter().any(|w| matches!(w, Waiting::Quit))) {
            self.holding.waiting.push_back(action);
        }
        true
    }

    /// Runs what waited for the hold, each action once the question or quit before it is answered.
    pub(crate) fn run_after_hold(&mut self, ctx: &egui::Context) {
        while !self.is_held() && self.holding.closing.is_none() && self.ask.is_none() && !self.quitting() {
            let Some(action) = self.holding.waiting.pop_front() else { return };
            let failed = self.holding.failed;
            match action {
                Waiting::Show(path) => self.tab_of(&path).into_iter().for_each(|i| self.activate(i)),
                Waiting::Home => self.go_home(),
                Waiting::Open(path) => self.open_path(&path),
                Waiting::Opened(opened) => self.open_project(*opened),
                Waiting::Quit if failed && !(0..self.tabs.len()).any(|i| self.quit_question(i).is_some()) => {
                    // The held project, not the one shown: what waited before may have moved on.
                    let Some((path, held)) = self.holding.held.clone().filter(|(path, _)| self.tab_of(path).is_some()) else {
                        return self.start_quit(ctx);
                    };
                    (self.quitting, self.quit_waits) = (true, None);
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

    /// Opens, in the order asked, each project that waited for its tab's closing once it can: the
    /// tab kept by a refused closing shows at once; a project closed opens afresh when no other
    /// opening or New project dialog is under way, past which [`Shell::open_path`] would drop it.
    /// Nothing opens while a hold runs, nor once a quit is asked for, until it is called off.
    pub(crate) fn reopen_after_closing(&mut self) {
        // Kept here, not queued behind the hold, where an opening queued before it would drop it,
        // and kept while a folder pick waits, which `open_path` would let no opening pass (AR-737).
        if self.is_held() || self.picking.is_some() || self.quitting() || self.quit_confirmed {
            return;
        }
        // Each looked at once a frame, so nothing put back meanwhile can keep the frame going.
        for path in std::mem::take(&mut self.holding.reopen) {
            let ready = match self.tabs.iter().find(|t| t.path == path) {
                Some(tab) => !tab.closing(),
                None => self.opening.is_none() && self.new_project.is_none(),
            };
            if ready {
                // Not asked for just now, so the failure of one before it stays shown.
                let (shown, idle) = (self.open_error.take(), self.opening.is_none());
                let picker = self.picker_error.take();
                self.open_path(&path);
                self.picker_error = picker;
                if idle && self.opening.is_some() {
                    self.holding.reopening = Some(path);
                } else if self.open_error.is_some() {
                    // Refused at once, no tab being free: said as the host's refusal would be.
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

    /// Whether a reopen waits on something other than the person: not on a quit asked for, which
    /// only the person's answer moves on, so the window looks again only for what it waits on.
    pub(crate) fn reopen_due(&self) -> bool {
        !self.holding.reopen.is_empty() && !self.quitting() && !self.quit_confirmed
    }

    /// Takes the opening's answer from the host: a reopen's failure is said with its project's
    /// name, and keeps shown the failure of a reopen before it until it opens (AR-748); any other
    /// opening's answer replaces what was shown, as before. `None` is a success.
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

    /// After a failed hold: the question a closing asks, or, with nothing unsaved, whether to close.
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
