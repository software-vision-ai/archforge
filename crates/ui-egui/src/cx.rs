pub(crate) use archforge_shell_api::cx::{Ctx, CtxRef, Request};

use crate::Shell;

impl Shell {
    pub(crate) fn cx<R>(&mut self, f: impl FnOnce(&mut Ctx<'_>) -> R) -> R {
        let looking_only = self.looking_only();
        let mut cx = Ctx {
            session: &mut self.session,
            panels: &mut self.panels,
            canvas: &mut self.canvas,
            registry: &mut self.registry,
            notation_uis: self.notation_uis,
            notation_states: &mut self.notation_states,
            problems: self.problems.by_element(),
            frames: self.frames,
            menu_bar: self.menu_bar.hold(),
            looking_only,
            shown_commit: self.viewing.as_deref().map(crate::viewing::Viewing::commit),
            requests: Vec::new(),
        };
        let out = f(&mut cx);
        let requests = cx.requests;
        self.carry_out(requests);
        out
    }

    pub(crate) fn cx_ref(&self) -> CtxRef<'_> {
        CtxRef {
            session: &self.session,
            canvas: &self.canvas,
            notation_uis: self.notation_uis,
            notation_states: &self.notation_states,
            looking_only: self.looking_only(),
            shown_commit: self.viewing(),
        }
    }

    fn carry_out(&mut self, requests: Vec<Request>) {
        for request in requests {
            match request {
                Request::ExpandRows(rows) => self.explorer.expanded.extend(rows),
                Request::ShowSelected => crate::explorer::reveal_again(self),
                Request::HideVersionDetails => (self.versions.details, self.versions.element) = (None, None),
                Request::ShowPanel(panel) => self.state.show_panel(panel),
                Request::ShowExplorer(explorer) => self.state.show_explorer(explorer),
                Request::NameInModels(id, name) => {
                    self.explorer.filter.clear();
                    self.explorer.rename = Some(crate::explorer::Rename::fresh(id, name));
                    self.explorer.focused = true;
                }
                Request::AskDelete(delete) => self.explorer.delete = Some(*delete),
            }
        }
    }
}
