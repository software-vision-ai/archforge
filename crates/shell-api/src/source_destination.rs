//! Where a source action on Effective contents goes (Decision 23, "Choosing a source diagram";
//! 399-G): to the open tab of a diagram that shows the source, the most recently active of them,
//! else to the default diagram of the source's owning package where it shows the source, else to
//! the one diagram that does, else to a choice among several, else to Models and Properties. The
//! tab the action is taken on is never a destination, though its diagram shows the source: a
//! diagram never has two tabs. It is decided from plain data that names no notation, all of it read
//! when the action is taken, so the shell decides and a notation reads only its own model: the
//! diagrams that show the source and its package's default.

use archforge_mof::Uuid;

/// The Effective contents tab a source action is taken on, with where its result read the source
/// and where the window is as the action is taken: each a model and a revision in the notation's
/// own terms (UML's project and `Inspected`), only ever compared whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin<R> {
    /// The tab, by its diagram.
    pub tab: Uuid,
    /// Where the result read the source.
    pub read: R,
    /// Where the window is now, which the tabs, the default and the diagrams that show the source
    /// were read from.
    pub shown: R,
}

/// What a notation reads of an authored source of its published result as a source action on it
/// is taken (399-H), from its own model as the window shows it now: what [`source_destination`]
/// goes by besides the tabs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SourceAt {
    /// Whether the window shows the model and revision the result read the source in: the
    /// notation compares the two whole, as [`Origin`]'s `read` and `shown`.
    pub current: bool,
    /// The default diagram of the package that owns the source; none without a sound one.
    pub default: Option<Uuid>,
    /// The diagrams that show the source: its own figure, or the card of the element it is a
    /// member of. None once the model no longer has it.
    pub appearances: Vec<Uuid>,
}

/// Where a source action goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    /// This diagram's tab, the most recently active of the open tabs whose diagram shows the
    /// source: it is shown.
    Focus(Uuid),
    /// This diagram shows the source and has no tab: it opens in one.
    Open(Uuid),
    /// These diagrams show the source, none of them open or the default: the user chooses one, or
    /// none. In the order given.
    Choose(Vec<Uuid>),
    /// No diagram to go to: the source is revealed in Models and Properties, and no appearance is
    /// made for it. `leave` when the diagram of the tab the action was taken on is the only one
    /// that shows the source, so leaving Effective contents is offered, which shows it there.
    Reveal { leave: bool },
    /// The result read the source in another model or revision than the window shows (a change
    /// since, or a version left): it goes nowhere, as the source may have changed or gone.
    OtherRevision,
}

/// The choice among several diagrams that show a source (399-I), while it is open over the
/// Effective contents tab the source action was taken on: what [`Destination::Choose`] gave, then
/// what [`offered`] reads anew as it is drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// The tab, by its diagram.
    pub tab: Uuid,
    pub source: Uuid,
    /// The diagrams last offered, in the order given.
    pub diagrams: Vec<Uuid>,
    /// Whether a diagram offered since the choice opened no longer shows the source, and so is
    /// offered no more.
    pub dropped: bool,
    /// Whether the scene has moved its selected card out from under the chooser, which it does
    /// once, as this choice first shows (FigCraft E12).
    pub room: bool,
}

/// Where a source action taken on `origin` goes, from what is read as it is taken: the tabs open,
/// the most recently active first ([`crate::canvas::State::tabs_by_recency`]), the default diagram
/// of the source's owning package, none without a sound one, and the diagrams that show the source.
/// A diagram is a destination only while it shows the source: a tab, a default or a diagram that
/// showed it when the result was read and no longer does is passed over. A choice offers what
/// [`offered`] reads anew, never what the action read.
pub fn source_destination<R: PartialEq>(origin: &Origin<R>, tabs_by_recency: &[Uuid], default: Option<Uuid>, appearances: &[Uuid]) -> Destination {
    if origin.read != origin.shown {
        return Destination::OtherRevision;
    }
    let matches = offered(origin.tab, appearances);
    if let Some(tab) = tabs_by_recency.iter().find(|t| matches.contains(t)) {
        return Destination::Focus(*tab);
    }
    if let Some(d) = default.filter(|d| matches.contains(d)) {
        return Destination::Open(d);
    }
    match matches[..] {
        [] => Destination::Reveal { leave: appearances.contains(&origin.tab) },
        [d] => Destination::Open(d),
        _ => Destination::Choose(matches),
    }
}

/// The diagrams of `appearances` a source action on `tab` may go to, each once, in the order given:
/// all but the tab's own. A choice open on `tab` offers these, read anew from the diagrams that show
/// the source as the window shows it (Decision 23): a diagram that no longer shows it is offered no
/// more, and one picked goes where [`source_destination`] sends it alone.
pub fn offered(tab: Uuid, appearances: &[Uuid]) -> Vec<Uuid> {
    let mut matches: Vec<Uuid> = Vec::new();
    for d in appearances {
        if *d != tab && !matches.contains(d) {
            matches.push(*d);
        }
    }
    matches
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A diagram's id, told apart by `n`.
    fn d(n: u8) -> Uuid {
        Uuid::v7(0, [n; 10])
    }

    /// Every case of Decision 23 and of a source on the originating diagram, the tab `o` showing
    /// Effective contents and always open: the tabs by recency, the default, the diagrams that show
    /// the source, whether the window still shows the revision the result read, and where it goes.
    #[test]
    fn a_source_goes_where_decision_23_says() {
        use Destination::*;
        let (o, a, b, c, x) = (d(0), d(1), d(2), d(3), d(9));
        #[rustfmt::skip]
        let cases: [(&str, &[Uuid], Option<Uuid>, &[Uuid], bool, Destination); 16] = [
            ("several open tabs show it: the most recently active", &[o, b, a], None, &[a, b, o], true, Focus(b)),
            ("an open tab comes before the default", &[o, b], Some(a), &[a, b], true, Focus(b)),
            ("a default that shows it opens before the others", &[o, c], Some(a), &[b, a], true, Open(a)),
            ("an unsuitable default is skipped and not offered", &[o], Some(x), &[a, b], true, Choose(vec![a, b])),
            ("the originating diagram as the default is skipped", &[o], Some(o), &[o, a], true, Open(a)),
            ("a sole match opens", &[o, b], None, &[a], true, Open(a)),
            ("a sole match, the default unsuitable, opens", &[o], Some(x), &[a], true, Open(a)),
            ("several matches prompt, in the order given, without the origin", &[o, c], None, &[b, o, a], true, Choose(vec![b, a])),
            ("a diagram given twice is one match", &[o], None, &[a, a], true, Open(a)),
            ("none: Models and Properties", &[o, a], Some(a), &[], true, Reveal { leave: false }),
            ("only on the originating diagram: Leave Effective contents is offered", &[o, a], None, &[o], true, Reveal { leave: true }),
            ("only on the originating diagram, its default too", &[a, o], Some(o), &[o], true, Reveal { leave: true }),
            ("the most recent tab no longer shows it: the next that does", &[o, b, a], None, &[a], true, Focus(a)),
            ("a tab closed since opens anew, never as the stale tab", &[o, a], None, &[c], true, Open(c)),
            ("a default gone since is skipped", &[o], Some(x), &[], true, Reveal { leave: false }),
            ("a revision boundary goes nowhere", &[o, a], Some(a), &[a], false, OtherRevision),
        ];
        for (case, tabs, default, appearances, same, goes) in cases {
            let origin = Origin { tab: o, read: 7_u64, shown: if same { 7 } else { 8 } };
            assert_eq!(source_destination(&origin, tabs, default, appearances), goes, "{case}");
        }
    }
}
