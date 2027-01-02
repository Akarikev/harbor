use std::collections::{HashMap, HashSet};

use harbor_service::{Listing, Outcome, Outcomes, Port, Process, Usage};

use crate::service::Failure;

const CPU_STEP: f64 = 0.75;

pub type Key = (u16, Process, String);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    Idle,
    Asking,
    Stopping,
    Running,
    Failed,
}

#[derive(Default)]
pub struct State {
    pub show_system: bool,
    pub problem: Option<Failure>,
    ports: Vec<Port>,
    usage: HashMap<Key, Usage>,
    stops: HashMap<Process, Status>,
    asking: Option<Key>,
    opened: Option<Key>,
    selected: HashSet<Key>,
    anchor: Option<Key>,
    reopened: bool,
}

pub fn key(port: &Port) -> Key {
    (port.port, port.process(), port.owner.clone())
}

impl State {
    pub fn visible(&self) -> impl Iterator<Item = &Port> {
        self.ports
            .iter()
            .filter(|port| port.own || self.show_system)
    }

    pub fn usage(&self, port: &Port) -> Usage {
        self.usage.get(&key(port)).copied().unwrap_or_default()
    }

    pub fn status(&self, port: &Port) -> Status {
        match self.stops.get(&port.process()).copied() {
            Some(stop @ (Status::Stopping | Status::Running)) => stop,
            _ if self.asking.as_ref() == Some(&key(port)) => Status::Asking,
            stop => stop.unwrap_or(Status::Idle),
        }
    }

    pub fn set_listing(&mut self, listing: Result<Listing, Failure>) {
        let (ports, usage) = match listing {
            Ok(listing) => listing,
            Err(problem) => {
                self.problem = Some(problem);
                return;
            }
        };
        self.problem = None;
        let reopened = std::mem::take(&mut self.reopened);
        self.usage = ports
            .iter()
            .zip(usage)
            .map(|(port, usage)| (key(port), self.steady(port, usage, reopened)))
            .collect();
        self.ports = ports;
        self.forget_gone();
    }

    pub fn opened(&self) -> Option<&Key> {
        self.opened.as_ref()
    }

    pub fn toggle_open(&mut self, port: Key) {
        let was_asking = self.asking.as_ref() == Some(&port);
        self.clear_choices();
        if was_asking {
            return;
        }
        self.anchor = Some(port.clone());
        self.opened = (self.opened.as_ref() != Some(&port)).then_some(port);
    }

    pub fn selected_count(&self) -> usize {
        self.selected_ports().count()
    }

    pub fn selected_processes(&self) -> Vec<Process> {
        let processes: HashSet<_> = self.selected_ports().map(Port::process).collect();
        processes.into_iter().collect()
    }

    pub fn is_selected(&self, port: &Port) -> bool {
        self.selected.contains(&key(port))
    }

    pub fn toggle_selected(&mut self, port: Key) {
        self.start_selecting();
        if !self.selected.remove(&port) {
            self.select(|other| *other == port);
        }
        self.anchor = Some(port);
    }

    pub fn select_to(&mut self, port: &Key) {
        self.start_selecting();
        let shown: Vec<Key> = self.visible().map(key).collect();
        let place = |wanted: &Key| shown.iter().position(|other| other == wanted);
        let Some(end) = place(port) else {
            return;
        };
        let start = self.anchor.as_ref().and_then(place).unwrap_or(end);
        self.anchor = Some(shown[start].clone());
        let range = &shown[start.min(end)..=start.max(end)];
        self.select(|other| range.contains(other));
    }

    pub fn ask(&mut self, port: Key) {
        self.asking = Some(port);
    }

    pub fn asking(&self) -> Option<&Key> {
        self.asking.as_ref()
    }

    pub fn leave_question(&mut self) {
        self.asking = None;
    }

    pub fn dismiss(&mut self) -> bool {
        let chosen = self.asking.is_some() || !self.selected.is_empty();
        self.clear_choices();
        chosen
    }

    pub fn close(&mut self) {
        self.reopened = true;
        self.clear_choices();
        self.opened = None;
        self.stops.retain(|_, stop| *stop != Status::Failed);
    }

    pub fn begin_stop(&mut self, processes: &[Process]) {
        self.clear_choices();
        for process in processes {
            self.stops.insert(*process, Status::Stopping);
        }
    }

    pub fn finish_stop(&mut self, processes: &[Process], outcomes: Result<Outcomes, Failure>) {
        let outcomes: HashMap<Process, Outcome> = outcomes
            .unwrap_or_default()
            .into_iter()
            .map(|(pid, start, outcome)| ((pid, start), outcome))
            .collect();
        for process in processes {
            let status = match outcomes.get(process) {
                Some(Outcome::Stopped | Outcome::Gone) => {
                    self.stops.remove(process);
                    self.ports.retain(|port| port.process() != *process);
                    continue;
                }
                Some(Outcome::Running) => Status::Running,
                _ => Status::Failed,
            };
            self.stops.insert(*process, status);
        }
    }

    fn selected_ports(&self) -> impl Iterator<Item = &Port> {
        self.visible().filter(|port| self.is_selected(port))
    }

    fn start_selecting(&mut self) {
        self.asking = None;
        self.opened = None;
    }

    fn select(&mut self, wanted: impl Fn(&Key) -> bool) {
        let picked: Vec<Key> = self
            .visible()
            .filter(|port| port.stoppable() && self.status(port) != Status::Stopping)
            .map(key)
            .filter(wanted)
            .collect();
        self.selected.extend(picked);
    }

    fn clear_choices(&mut self) {
        self.asking = None;
        self.anchor = None;
        self.selected.clear();
    }

    fn steady(&self, port: &Port, new: Usage, reopened: bool) -> Usage {
        let shown = self.usage(port).cpu;
        let keep =
            new.cpu < 0.0 || (shown >= 0.0 && (reopened || (new.cpu - shown).abs() < CPU_STEP));
        Usage {
            cpu: if keep { shown } else { new.cpu.round() },
            ..new
        }
    }

    fn forget_gone(&mut self) {
        let processes: HashSet<_> = self.ports.iter().map(Port::process).collect();
        self.stops
            .retain(|process, stop| processes.contains(process) || *stop == Status::Stopping);
        self.selected.retain(|port| self.usage.contains_key(port));
        for choice in [&mut self.asking, &mut self.opened, &mut self.anchor] {
            choice.take_if(|port| !self.usage.contains_key(port));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn port(number: u16, pid: u32, own: bool) -> Port {
        Port {
            port: number,
            pid,
            start_time: 7,
            own,
            ..Port::default()
        }
    }

    fn listed(ports: Vec<Port>, cpu: f64) -> State {
        let mut state = State::default();
        let usage = vec![Usage { cpu, memory: 1 }; ports.len()];
        state.set_listing(Ok((ports, usage)));
        state
    }

    #[test]
    fn hides_system_ports_until_asked() {
        let mut state = listed(vec![port(22, 1, false), port(3000, 2, true)], 0.0);
        assert_eq!(state.visible().count(), 1);
        state.show_system = true;
        assert_eq!(state.visible().count(), 2);
    }

    #[test]
    fn one_row_is_open_until_it_is_gone() {
        let (first, second) = (port(3000, 2, true), port(4000, 3, true));
        let mut state = listed(vec![first.clone(), second.clone()], 0.0);
        state.toggle_open(key(&first));
        state.toggle_open(key(&second));
        assert_eq!(state.opened(), Some(&key(&second)));
        state.toggle_open(key(&second));
        assert_eq!(state.opened(), None);
        state.toggle_open(key(&second));
        state.set_listing(Ok((vec![first], vec![Usage::default()])));
        assert_eq!(state.opened(), None);
    }

    #[test]
    fn a_click_on_the_row_answers_its_question_first() {
        let row = port(3000, 1, true);
        let mut state = listed(vec![row.clone()], 0.0);
        state.ask(key(&row));
        state.toggle_open(key(&row));
        assert_eq!(state.status(&row), Status::Idle);
        assert_eq!(state.opened(), None);
        state.toggle_open(key(&row));
        assert_eq!(state.opened(), Some(&key(&row)));
    }

    #[test]
    fn small_cpu_changes_do_not_flicker() {
        let row = port(3000, 2, true);
        let mut state = listed(vec![row.clone()], 2.0);
        for (cpu, shown) in [(2.6, 2.0), (3.0, 3.0), (-1.0, 3.0)] {
            state.set_listing(Ok((vec![row.clone()], vec![Usage { cpu, memory: 1 }])));
            assert_eq!(state.usage(&row).cpu, shown);
        }
    }

    #[test]
    fn stopping_follows_the_outcome() {
        let row = port(3000, 2, true);
        for (outcome, status, left) in [
            (Outcome::Stopped, None, 0),
            (Outcome::Running, Some(Status::Running), 1),
            (Outcome::Denied, Some(Status::Failed), 1),
        ] {
            let mut state = listed(vec![row.clone()], 0.0);
            state.ask(key(&row));
            assert_eq!(state.status(&row), Status::Asking);
            state.begin_stop(&[row.process()]);
            assert_eq!(state.status(&row), Status::Stopping);
            state.finish_stop(&[row.process()], Ok(vec![(2, 7, outcome)]));
            assert_eq!(state.visible().count(), left);
            if let Some(status) = status {
                assert_eq!(state.status(&row), status);
            }
        }
    }

    #[test]
    fn a_failed_call_is_a_failed_stop() {
        let row = port(3000, 2, true);
        let mut state = listed(vec![row.clone()], 0.0);
        state.begin_stop(&[row.process()]);
        state.finish_stop(&[row.process()], Err(Failure::Unreadable));
        assert_eq!(state.status(&row), Status::Failed);
        state.close();
        assert_eq!(state.status(&row), Status::Idle);
    }

    fn picked(state: &State) -> Vec<u16> {
        state.selected_ports().map(|port| port.port).collect()
    }

    #[test]
    fn a_range_skips_what_cannot_be_stopped() {
        let ports = [port(1, 1, true), port(2, 2, false), port(3, 3, true)];
        let mut state = listed(ports.to_vec(), 0.0);
        state.show_system = true;
        state.toggle_selected(key(&ports[0]));
        state.select_to(&key(&ports[2]));
        assert_eq!(picked(&state), [1, 3]);
        state.toggle_selected(key(&ports[0]));
        state.toggle_selected(key(&ports[1]));
        assert_eq!(picked(&state), [3]);
    }

    #[test]
    fn a_range_keeps_earlier_picks() {
        let ports: Vec<_> = (1..=5).map(|n| port(n, n.into(), true)).collect();
        let mut state = listed(ports.clone(), 0.0);
        state.toggle_selected(key(&ports[0]));
        state.toggle_selected(key(&ports[2]));
        state.select_to(&key(&ports[4]));
        assert_eq!(picked(&state), [1, 3, 4, 5]);
    }

    #[test]
    fn selecting_closes_the_open_row_and_includes_it() {
        let ports = [port(1, 1, true), port(2, 2, true)];
        let mut state = listed(ports.to_vec(), 0.0);
        state.toggle_open(key(&ports[0]));
        state.select_to(&key(&ports[1]));
        assert_eq!((state.opened(), picked(&state)), (None, vec![1, 2]));
        assert!(state.dismiss());
        assert!(!state.dismiss());
        assert_eq!(state.selected_count(), 0);
    }

    #[test]
    fn a_process_with_two_ports_is_stopped_once() {
        let ports = [port(1, 9, true), port(2, 9, true)];
        let mut state = listed(ports.to_vec(), 0.0);
        state.toggle_selected(key(&ports[0]));
        state.toggle_selected(key(&ports[1]));
        assert_eq!(state.selected_processes(), [(9, 7)]);
        state.set_listing(Ok((vec![ports[1].clone()], vec![Usage::default()])));
        assert_eq!(picked(&state), [2]);
    }

    #[test]
    fn reopening_keeps_the_first_cpu_number() {
        let row = port(3000, 2, true);
        let mut state = listed(vec![row.clone()], 20.0);
        state.close();
        let shown = [5.0, 5.0].map(|cpu| {
            state.set_listing(Ok((vec![row.clone()], vec![Usage { cpu, memory: 1 }])));
            state.usage(&row).cpu
        });
        assert_eq!(shown, [20.0, 5.0]);
    }
}
