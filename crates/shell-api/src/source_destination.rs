use archforge_mof::Uuid;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin<R> {
    pub tab: Uuid,
    pub read: R,
    pub shown: R,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SourceAt {
    pub current: bool,
    pub default: Option<Uuid>,
    pub appearances: Vec<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Destination {
    Focus(Uuid),
    Open(Uuid),
    Choose(Vec<Uuid>),
    Reveal { leave: bool },
    OtherRevision,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub tab: Uuid,
    pub source: Uuid,
    pub diagrams: Vec<Uuid>,
    pub dropped: bool,
    pub room: bool,
}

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

    fn d(n: u8) -> Uuid {
        Uuid::v7(0, [n; 10])
    }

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
