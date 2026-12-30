use std::collections::VecDeque;

use archforge_mof::Uuid;
use egui::Vec2;

pub(crate) const MAX_ROUTE: usize = 256;

#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub source: Uuid,
    pub destination: Uuid,
    pub source_name: String,
    pub view: Option<(Vec2, f32)>,
    pub history: u64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Return {
    pub(crate) reached: Option<Step>,
    pub(crate) skipped: Vec<Step>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Route {
    steps: VecDeque<Step>,
}

impl Route {
    pub fn push(&mut self, step: Step) {
        if step.source == step.destination {
            return;
        }
        while self.steps.len() >= MAX_ROUTE {
            self.steps.pop_front();
        }
        self.steps.push_back(step);
    }

    pub(crate) fn take_return(&mut self, history: u64, mut valid: impl FnMut(Uuid) -> bool) -> Return {
        let mut out = Return::default();
        while let Some(step) = self.steps.pop_back() {
            if step.history == history && valid(step.source) {
                out.reached = Some(step);
                break;
            }
            out.skipped.push(step);
        }
        out
    }

    #[cfg(feature = "snapshot")]
    pub fn steps(&self) -> impl DoubleEndedIterator<Item = &Step> {
        self.steps.iter()
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.steps.len()
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(n: u8) -> Uuid {
        Uuid([n; 16])
    }

    fn step(from: u8, to: u8) -> Step {
        Step { source: d(from), destination: d(to), source_name: format!("D{from}"), view: Some((Vec2::new(f32::from(from), 0.0), 1.0)), history: 1 }
    }

    fn ends(steps: &[Step]) -> Vec<(Uuid, Uuid)> {
        steps.iter().map(|s| (s.source, s.destination)).collect()
    }

    #[test]
    fn a_return_walks_back_repeated_visits_in_order() {
        let mut route = Route::default();
        for (from, to) in [(1, 2), (2, 1), (1, 2)] {
            route.push(step(from, to));
        }
        assert_eq!(route.len(), 3);
        for (left, expected, after) in [(2, 1, 2), (1, 2, 1), (2, 1, 0)] {
            let back = route.take_return(1, |_| true);
            let reached = back.reached.as_ref().map(|s| (s.destination, s.source));
            assert_eq!(reached, Some((d(left), d(expected))), "{back:?}");
            assert!(back.skipped.is_empty(), "{back:?}");
            assert_eq!(route.len(), after);
        }
        assert_eq!(route.take_return(1, |_| true), Return::default());
    }

    #[test]
    fn a_route_keeps_the_newest_steps_up_to_its_bound() {
        let mut route = Route::default();
        let entry = |n: usize| {
            let [hi, lo] = u16::try_from(n).unwrap().to_be_bytes();
            Step { source: Uuid([hi, lo, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9, 9]), ..step(1, 2) }
        };
        for n in 0..MAX_ROUTE {
            route.push(entry(n));
        }
        assert_eq!(route.len(), MAX_ROUTE);
        let full = route.clone();
        route.push(entry(MAX_ROUTE));
        assert_eq!(route.len(), MAX_ROUTE);
        let mut reached = Vec::new();
        while let Some(s) = route.take_return(1, |_| true).reached {
            reached.push(s.source);
        }
        let expected: Vec<Uuid> = (1..=MAX_ROUTE).rev().map(|n| entry(n).source).collect();
        assert_eq!(reached, expected);
        assert!(route.is_empty());
        let mut kept = full;
        assert_eq!(kept.take_return(1, |_| true).reached.map(|s| s.source), Some(entry(MAX_ROUTE - 1).source));
        let mut last = None;
        while let Some(s) = kept.take_return(1, |_| true).reached {
            last = Some(s.source);
        }
        assert_eq!(last, Some(entry(0).source));
    }

    #[test]
    fn entering_a_diagram_from_itself_records_nothing() {
        let mut route = Route::default();
        route.push(step(3, 3));
        assert!(route.is_empty());
        route.push(step(1, 2));
        route.push(step(2, 2));
        assert_eq!(route.len(), 1);
        assert_eq!(route.take_return(1, |_| true).reached, Some(step(1, 2)));
    }

    #[test]
    fn a_return_skips_one_source_that_is_gone() {
        let mut route = Route::default();
        for (from, to) in [(1, 2), (2, 3), (3, 4)] {
            route.push(step(from, to));
        }
        let back = route.take_return(1, |s| s != d(3));
        assert_eq!(back.reached, Some(step(2, 3)));
        assert_eq!(ends(&back.skipped), ends(&[step(3, 4)]));
        assert_eq!(back.skipped[0].source_name, "D3");
        assert_eq!(route.len(), 1);
    }

    #[test]
    fn a_return_skips_several_sources_that_are_gone_in_a_row() {
        let mut route = Route::default();
        for (from, to) in [(1, 2), (2, 3), (3, 4), (4, 5)] {
            route.push(step(from, to));
        }
        let back = route.take_return(1, |s| s != d(4) && s != d(3));
        assert_eq!(back.reached, Some(step(2, 3)));
        assert_eq!(ends(&back.skipped), ends(&[step(4, 5), step(3, 4)]));
        assert_eq!(route.len(), 1);
        assert_eq!(route.take_return(1, |_| true).reached, Some(step(1, 2)));
    }

    #[test]
    fn a_route_with_no_source_left_ends_empty() {
        let mut route = Route::default();
        for (from, to) in [(1, 2), (2, 3), (3, 4)] {
            route.push(step(from, to));
        }
        let back = route.take_return(1, |_| false);
        assert_eq!(back.reached, None);
        assert_eq!(ends(&back.skipped), ends(&[step(3, 4), step(2, 3), step(1, 2)]));
        assert!(route.is_empty());
    }

    #[test]
    fn a_step_of_another_history_leads_nowhere() {
        let mut route = Route::default();
        route.push(step(1, 2));
        route.push(Step { history: 7, ..step(2, 3) });
        let back = route.take_return(1, |_| true);
        assert_eq!(back.reached, Some(step(1, 2)));
        assert_eq!(ends(&back.skipped), ends(&[step(2, 3)]));
        let mut other = Route::default();
        other.push(step(1, 2));
        let back = other.take_return(7, |_| true);
        assert_eq!(back.reached, None);
        assert_eq!(back.skipped, vec![step(1, 2)]);
    }
}
