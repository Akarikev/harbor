use std::collections::HashMap;
use std::time::{Duration, Instant};

use iced::animation::{Animation, Easing};
use iced::mouse::ScrollDelta;

use crate::state::Key;

const EXPAND: Duration = Duration::from_millis(190);
const SWITCH: Duration = Duration::from_millis(120);
const GLIDE: f32 = 0.055;
const WHEEL_STEP: f32 = 60.0;

pub struct Motion {
    pub now: Instant,
    pub scroll: Scroll,
    system: Animation<bool>,
    rows: HashMap<Key, Animation<bool>>,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            now: Instant::now(),
            scroll: Scroll::default(),
            system: Animation::new(false)
                .duration(SWITCH)
                .easing(Easing::EaseOutCubic),
            rows: HashMap::new(),
        }
    }
}

impl Motion {
    pub fn show_system(&mut self, show: bool) {
        self.system.go_mut(show, self.now);
    }

    pub fn open(&mut self, opened: Option<&Key>) {
        let now = self.now;
        for (key, row) in &mut self.rows {
            row.go_mut(Some(key) == opened, now);
        }
        if let Some(key) = opened {
            self.rows.entry(key.clone()).or_insert_with(|| {
                Animation::new(false)
                    .duration(EXPAND)
                    .easing(Easing::EaseOutQuad)
                    .go(true, now)
            });
        }
    }

    pub fn advance(&mut self, now: Instant, longest: f32) {
        self.scroll
            .advance(now.saturating_duration_since(self.now), longest);
        self.now = now;
        self.rows
            .retain(|_, row| row.value() || row.is_animating(now));
        if !self.rows.values().any(|row| row.is_animating(now)) {
            self.scroll.target = self.scroll.target.min(longest);
        }
    }

    pub fn reset(&mut self) {
        self.rows.clear();
        self.scroll = Scroll::default();
    }

    pub fn system(&self) -> f32 {
        self.system.interpolate(0.0, 1.0, self.now)
    }

    pub fn expansion(&self, key: &Key) -> f32 {
        self.rows
            .get(key)
            .map_or(0.0, |row| row.interpolate(0.0, 1.0, self.now))
    }

    pub fn is_moving(&self) -> bool {
        self.scroll.is_moving()
            || self.system.is_animating(self.now)
            || self.rows.values().any(|row| row.is_animating(self.now))
    }
}

#[derive(Default)]
pub struct Scroll {
    pub offset: f32,
    target: f32,
}

impl Scroll {
    pub fn wheel(&mut self, delta: ScrollDelta, longest: f32) {
        match delta {
            ScrollDelta::Lines { y, .. } => {
                self.target = (self.target - y * WHEEL_STEP).clamp(0.0, longest);
            }
            ScrollDelta::Pixels { y, .. } => {
                self.jump((self.offset - y).clamp(0.0, longest));
            }
        }
    }

    pub fn jump(&mut self, offset: f32) {
        self.offset = offset;
        self.target = offset;
    }

    pub fn reveal(&mut self, top: f32, bottom: f32, height: f32) {
        self.target = self.target.max(bottom - height).min(top);
    }

    pub fn is_moving(&self) -> bool {
        self.offset != self.target
    }

    fn advance(&mut self, passed: Duration, longest: f32) {
        self.offset += (self.target - self.offset) * (1.0 - (-passed.as_secs_f32() / GLIDE).exp());
        if (self.target - self.offset).abs() < 0.5 {
            self.offset = self.target;
        }
        self.offset = self.offset.min(longest);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(port: u16) -> Key {
        (port, (1, 1), String::new())
    }

    #[test]
    fn opening_one_row_closes_the_other() {
        let mut motion = Motion::default();
        let start = motion.now;
        motion.open(Some(&key(1)));
        motion.advance(start + EXPAND * 2, 0.0);
        assert_eq!(motion.expansion(&key(1)), 1.0);
        assert!(!motion.is_moving());
        motion.open(Some(&key(2)));
        assert!(motion.is_moving());
        motion.advance(start + EXPAND * 4, 0.0);
        assert_eq!(
            (motion.expansion(&key(1)), motion.expansion(&key(2))),
            (0.0, 1.0)
        );
        assert_eq!(motion.rows.len(), 1);
        assert!(!motion.is_moving());
    }

    #[test]
    fn a_growing_row_does_not_stop_the_scroll_to_it() {
        let mut motion = Motion::default();
        let start = motion.now;
        motion.open(Some(&key(1)));
        motion.scroll.reveal(312.0, 480.0, 364.0);
        motion.advance(start + EXPAND / 4, 10.0);
        assert_eq!(motion.scroll.offset, 10.0);
        motion.advance(start + EXPAND * 8, 220.0);
        assert_eq!(motion.scroll.offset, 116.0);
        motion.open(None);
        motion.advance(start + EXPAND * 16, 104.0);
        assert_eq!(motion.scroll.offset, 104.0);
        assert!(!motion.is_moving());
    }

    #[test]
    fn the_wheel_glides_and_stays_inside_the_list() {
        let mut scroll = Scroll::default();
        scroll.wheel(ScrollDelta::Lines { x: 0.0, y: -5.0 }, 100.0);
        scroll.advance(Duration::from_millis(16), 100.0);
        assert!(scroll.offset > 0.0 && scroll.offset < 100.0);
        for _ in 0..60 {
            scroll.advance(Duration::from_millis(16), 100.0);
        }
        assert_eq!(scroll.offset, 100.0);
        assert!(!scroll.is_moving());
    }

    #[test]
    fn a_touchpad_moves_the_list_at_once() {
        let mut scroll = Scroll::default();
        scroll.wheel(ScrollDelta::Pixels { x: 0.0, y: -12.0 }, 100.0);
        assert_eq!(scroll.offset, 12.0);
        assert!(!scroll.is_moving());
    }

    #[test]
    fn an_opened_row_is_brought_into_view() {
        let mut scroll = Scroll::default();
        scroll.reveal(300.0, 480.0, 364.0);
        assert_eq!(scroll.target, 116.0);
        scroll.reveal(52.0, 230.0, 364.0);
        assert_eq!(scroll.target, 52.0);
    }
}
