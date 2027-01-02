use iced::keyboard::key::Named;

use crate::app::Message;
use crate::state::{Key, State, Status, key};

#[derive(Clone, Debug, PartialEq)]
pub enum Target {
    System,
    Row(Key),
    Open(Key),
    Ask(Key),
    Stop(Key),
    ForceStop(Key),
    Copy(Key),
    StopSelected,
    ForceStopSelected,
    Quit,
}

impl Target {
    pub fn row(&self) -> Option<&Key> {
        match self {
            Self::Row(key)
            | Self::Open(key)
            | Self::Ask(key)
            | Self::Stop(key)
            | Self::ForceStop(key)
            | Self::Copy(key) => Some(key),
            _ => None,
        }
    }

    fn line(&self) -> (Option<&Key>, bool, bool) {
        (
            self.row(),
            matches!(self, Self::Copy(_)),
            *self == Self::System,
        )
    }

    pub fn message(&self, state: &State) -> Option<Message> {
        let port = |wanted: &Key| state.visible().find(|port| key(port) == *wanted);
        Some(match self {
            Self::System => Message::ShowSystem(!state.show_system),
            Self::Row(key) => Message::Activate(key.clone()),
            Self::Open(key) => Message::Open(key.0),
            Self::Ask(key) => Message::Ask(key.clone()),
            Self::Stop(key) => Message::Stop(vec![key.1], false),
            Self::ForceStop(key) => Message::Stop(vec![key.1], true),
            Self::Copy(key) => Message::Copy(port(key)?.command.clone()),
            Self::StopSelected => Message::Stop(state.selected_processes(), false),
            Self::ForceStopSelected => Message::Stop(state.selected_processes(), true),
            Self::Quit => Message::Quit,
        })
    }
}

fn targets(state: &State) -> Vec<Target> {
    let mut targets = vec![Target::System];
    if state.problem.is_none() {
        for port in state.visible() {
            let key = key(port);
            targets.push(Target::Row(key.clone()));
            match state.status(port) {
                Status::Idle => {
                    targets.push(Target::Open(key.clone()));
                    if port.stoppable() {
                        targets.push(Target::Ask(key.clone()));
                    }
                }
                Status::Asking => {
                    targets.extend([Target::Stop(key.clone()), Target::ForceStop(key.clone())]);
                }
                Status::Running => targets.push(Target::ForceStop(key.clone())),
                Status::Failed => targets.push(Target::Ask(key.clone())),
                Status::Stopping => {}
            }
            if state.opened() == Some(&key) && !port.command.is_empty() {
                targets.push(Target::Copy(key));
            }
        }
    }
    if state.selected_count() > 0 {
        targets.extend([Target::StopSelected, Target::ForceStopSelected]);
    } else {
        targets.push(Target::Quit);
    }
    targets
}

pub fn kept(state: &State, focus: Target) -> Option<Target> {
    let targets = targets(state);
    if targets.contains(&focus) {
        return Some(focus);
    }
    let row = focus.row()?;
    let mut same = targets
        .iter()
        .filter(|target| target.row() == Some(row))
        .cloned();
    let line = same.next();
    same.next().or(line)
}

pub fn moved(
    state: &State,
    focus: Option<&Target>,
    direction: Named,
    back: bool,
) -> Option<Target> {
    let targets = targets(state);
    let last = targets.len() - 1;
    let at = focus.and_then(|focus| targets.iter().position(|target| target == focus));
    let step = |at: usize, back: bool| {
        if back {
            at.checked_sub(1).unwrap_or(last)
        } else {
            (at + 1) % targets.len()
        }
    };
    let next = match (direction, at) {
        (Named::Tab, Some(at)) => step(at, back),
        (Named::Tab | Named::ArrowDown, None) => {
            if back {
                last
            } else {
                0
            }
        }
        (Named::ArrowUp, None) => last,
        (Named::ArrowLeft | Named::ArrowRight, Some(at)) => {
            let next = step(at, direction == Named::ArrowLeft);
            if targets[next].row() != targets[at].row() {
                return focus.cloned();
            }
            next
        }
        (Named::ArrowUp, Some(at)) => vertical(&targets, at, (0..at).rev()).unwrap_or(at),
        (Named::ArrowDown, Some(at)) => vertical(&targets, at, at + 1..=last).unwrap_or(at),
        _ => return focus.cloned(),
    };
    targets.into_iter().nth(next)
}

fn vertical(
    targets: &[Target],
    at: usize,
    mut ahead: impl Iterator<Item = usize>,
) -> Option<usize> {
    let line = targets[at].line();
    let next = targets[ahead.find(|index| targets[*index].line() != line)?].line();
    let kind = std::mem::discriminant(&targets[at]);
    let is_next = |index: &usize| targets[*index].line() == next;
    (0..targets.len())
        .filter(is_next)
        .find(|index| std::mem::discriminant(&targets[*index]) == kind)
        .or_else(|| (0..targets.len()).find(is_next))
}

#[cfg(test)]
mod tests {
    use super::*;
    use harbor_service::{Port, Usage};

    fn state() -> State {
        let port = |number: u16, own| Port {
            port: number,
            pid: number.into(),
            own,
            command: "node server.js".into(),
            ..Port::default()
        };
        let ports = vec![port(1, true), port(2, false), port(3, true)];
        let mut state = State::default();
        state.set_listing(Ok((ports, vec![Usage::default(); 3])));
        state.show_system = true;
        state
    }

    fn row(state: &State, index: usize) -> Key {
        key(state.visible().nth(index).unwrap())
    }

    #[test]
    fn tab_visits_everything_once_and_comes_back() {
        let mut state = state();
        let first = row(&state, 0);
        state.toggle_open(first.clone());
        let mut focus = None;
        let mut seen = Vec::new();
        loop {
            focus = moved(&state, focus.as_ref(), Named::Tab, false);
            let target = focus.clone().unwrap();
            if seen.first() == Some(&target) {
                break;
            }
            seen.push(target);
        }
        assert_eq!(seen, targets(&state));
        assert!(seen.contains(&Target::Copy(first)));
        assert!(!seen.contains(&Target::Ask(row(&state, 1))));
        let back = moved(&state, Some(&Target::System), Named::Tab, true);
        assert_eq!(back, Some(Target::Quit));
        let first = row(&state, 0);
        let copy = Target::Copy(first.clone());
        let go = |from: Target, direction| moved(&state, Some(&from), direction, false);
        assert_eq!(
            go(Target::Row(first.clone()), Named::ArrowDown),
            Some(copy.clone())
        );
        assert_eq!(go(copy, Named::ArrowUp), Some(Target::Row(first)));
    }

    #[test]
    fn arrows_keep_the_column() {
        let state = state();
        let [first, second, third] = [0, 1, 2].map(|index| row(&state, index));
        let go = |from: Target, direction| moved(&state, Some(&from), direction, false).unwrap();
        assert_eq!(
            go(Target::System, Named::ArrowDown),
            Target::Row(first.clone())
        );
        assert_eq!(
            go(Target::Open(first.clone()), Named::ArrowDown),
            Target::Open(second.clone())
        );
        assert_eq!(
            go(Target::Ask(first.clone()), Named::ArrowDown),
            Target::Row(second.clone())
        );
        assert_eq!(
            go(Target::Row(third.clone()), Named::ArrowDown),
            Target::Quit
        );
        assert_eq!(go(Target::Quit, Named::ArrowUp), Target::Row(third.clone()));
        assert_eq!(
            go(Target::Row(first.clone()), Named::ArrowUp),
            Target::System
        );
        assert_eq!(
            go(Target::Row(third.clone()), Named::ArrowLeft),
            Target::Row(third.clone())
        );
        assert_eq!(
            go(Target::Row(third.clone()), Named::ArrowRight),
            Target::Open(third)
        );
    }

    #[test]
    fn focus_follows_the_question() {
        let mut state = state();
        let first = row(&state, 0);
        state.ask(first.clone());
        assert_eq!(
            kept(&state, Target::Ask(first.clone())),
            Some(Target::Stop(first.clone()))
        );
        state.begin_stop(&[first.1]);
        assert_eq!(
            kept(&state, Target::Stop(first.clone())),
            Some(Target::Row(first.clone()))
        );
        state.finish_stop(
            &[first.1],
            Ok(vec![(
                first.1.0,
                first.1.1,
                harbor_service::Outcome::Stopped,
            )]),
        );
        assert_eq!(kept(&state, Target::Row(first)), None);
    }
}
