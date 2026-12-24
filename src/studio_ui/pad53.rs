#[derive(Clone, Copy, Debug, Default)]
pub struct Frame {
    pub slot: u8,
    // Standard gamepad button indices, not the XInput bit layout.
    pub buttons: u16,
    pub sticks: [f32; 4],
    pub triggers: [f32; 2],
}

impl Frame {
    pub fn neutral(self) -> bool {
        self.buttons == 0
            && self.sticks.iter().all(|n| n.abs() < 0.27)
            && self.triggers.iter().all(|&n| n <= 0.2)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

pub fn nearest(
    from: (f32, f32),
    dir: Direction,
    points: impl Iterator<Item = (f32, f32)>,
) -> Option<usize> {
    points
        .enumerate()
        .filter_map(|(i, (x, y))| {
            let (dx, dy) = (x - from.0, y - from.1);
            let (step, offset) = match dir {
                Direction::Up => (-dy, dx),
                Direction::Down => (dy, dx),
                Direction::Left => (-dx, dy),
                Direction::Right => (dx, dy),
            };
            (step >= 3.).then_some((i, step + offset.abs() * 2.8))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Quick,
    Select,
    Back,
    Favorite,
    Compare,
    PreviousView,
    NextView,
    Focus,
    Find,
    Previous,
    Next,
    Move(Direction),
    Frame(i32),
    Browse(bool),
    Slide(i32),
    Pan(i32, i32),
}

#[derive(Clone, Copy)]
pub enum Stick {
    Browse,
    Divider,
    Subject,
}

#[derive(Default)]
pub struct Router {
    pads: [State; 4],
    owner: Option<usize>,
    pair: u16,
    pending: u16,
    consumed: bool,
    pub last_slot: Option<usize>,
}

impl Router {
    pub fn set_pair(&mut self, preset: usize) {
        let pair = [3 << 10, 3 << 4, 3 << 8, 0][preset];
        if self.pair != pair {
            *self = Self {
                pair,
                ..Default::default()
            };
        }
    }

    pub fn sample(
        &mut self,
        frames: [Option<Frame>; 4],
        now: u64,
        mode: Stick,
        sensitivity: f32,
    ) -> Vec<Action> {
        let mut actions = Vec::new();
        if let Some(i) = self.owner {
            match frames[i] {
                None => {
                    *self = Self {
                        pair: self.pair,
                        ..Default::default()
                    }
                }
                Some(frame) if frame.neutral() => {
                    // Delay a single click until release; never leak either half of a chord.
                    if !self.consumed && self.pending != 0 {
                        actions = self.pads[i].sample(
                            Frame {
                                buttons: self.pending,
                                ..frame
                            },
                            now,
                            mode,
                            sensitivity,
                        );
                    }
                    self.pending = 0;
                    self.consumed = false;
                    self.owner = None;
                }
                _ => {}
            }
        }
        for (i, frame) in frames.into_iter().enumerate() {
            let state = &mut self.pads[i];
            let Some(frame) = frame else {
                *state = State::default();
                continue;
            };
            // An idle controller owns nothing. A competing hold must return to
            // neutral before it may start a gesture on a different controller.
            if (self.owner.is_some_and(|owner| owner != i) || !actions.is_empty())
                && !frame.neutral()
            {
                *state = State::default();
                continue;
            }
            if state.ready
                && !frame.neutral()
                && (self.consumed || self.pending != 0 || frame.buttons & self.pair != 0)
            {
                let eligible = self.owner.is_none() || self.pending != 0;
                self.owner = Some(i);
                self.last_slot = Some(i);
                let masked = frame.buttons & self.pair;
                if !self.consumed
                    && eligible
                    && masked != 0
                    && (Frame {
                        buttons: frame.buttons & !self.pair,
                        ..frame
                    })
                    .neutral()
                    && (self.pending & masked) == self.pending
                {
                    if masked == self.pair {
                        self.consumed = true;
                        actions.push(Action::Quick);
                    } else {
                        self.pending = masked;
                    }
                } else {
                    self.consumed = true;
                }
                continue;
            }
            let next = state.sample(frame, now, mode, sensitivity);
            if !next.is_empty() {
                self.owner = Some(i);
                self.last_slot = Some(i);
                actions = next;
            }
        }
        actions
    }
}

#[derive(Default)]
pub struct State {
    slot: Option<u8>,
    ready: bool,
    buttons: u16,
    direction: Option<Direction>,
    repeat: u64,
    browse: Option<bool>,
    browse_at: u64,
    last: u64,
}

impl State {
    pub fn sample(&mut self, frame: Frame, now: u64, mode: Stick, sensitivity: f32) -> Vec<Action> {
        use Direction::*;
        let [lx, ly, rx, ry] = frame
            .sticks
            .map(|n| if n.abs() < 0.27 { 0. } else { n.clamp(-1., 1.) });
        let [lt, rt] = frame.triggers;
        if self.slot != Some(frame.slot) {
            *self = Self {
                slot: Some(frame.slot),
                last: now,
                ..Default::default()
            };
        }
        let dt = now.saturating_sub(self.last).min(40) as f32;
        self.last = now;
        let rising = frame.buttons & !self.buttons;
        self.buttons = frame.buttons;
        if frame.neutral() {
            self.ready = true;
            self.direction = None;
            self.browse = None;
            return Vec::new();
        }
        if !self.ready {
            return Vec::new();
        }
        let press = match rising.trailing_zeros() {
            0 => Some(Action::Select),
            1 => Some(Action::Back),
            2 => Some(Action::Favorite),
            3 => Some(Action::Compare),
            4 => Some(Action::PreviousView),
            5 => Some(Action::NextView),
            8 => Some(Action::Focus),
            9 => Some(Action::Find),
            10 => Some(Action::Previous),
            11 => Some(Action::Next),
            _ => None,
        };
        if let Some(press) = press {
            self.direction = None;
            return vec![press];
        }
        let direction = match (frame.buttons >> 12).trailing_zeros() {
            0 => Some(Up),
            1 => Some(Down),
            2 => Some(Left),
            3 => Some(Right),
            _ if lx.abs().max(ly.abs()) <= 0.56 => None,
            _ if lx.abs() > ly.abs() => Some(if lx < 0. { Left } else { Right }),
            _ => Some(if ly < 0. { Up } else { Down }),
        };
        let mut out = Vec::new();
        if let Some(dir) = direction
            && (direction != self.direction || now >= self.repeat)
        {
            out.push(Action::Move(dir));
            self.repeat = now
                + if direction == self.direction {
                    135
                } else {
                    370
                };
        }
        self.direction = direction;
        let trigger = rt - lt;
        if trigger.abs() > 0.15 {
            out.push(Action::Frame((trigger * dt * 1.1).round() as i32));
        }
        if !matches!(mode, Stick::Browse) || rx.abs() <= 0.58 || direction.is_some() {
            self.browse = None;
        }
        match mode {
            Stick::Divider if rx != 0. => out.push(Action::Slide(
                (rx.signum() * (rx.abs() * sensitivity * dt * 0.1).round().max(1.)) as i32,
            )),
            Stick::Subject if rx != 0. || ry != 0. => out.push(Action::Pan(
                (rx * sensitivity * dt * 0.4).round() as i32,
                (ry * sensitivity * dt * 0.4).round() as i32,
            )),
            Stick::Browse if direction.is_none() && rx.abs() > 0.58 => {
                let forward = rx > 0.;
                if self.browse != Some(forward) || now >= self.browse_at {
                    out.push(Action::Browse(forward));
                    self.browse = Some(forward);
                    self.browse_at = now + 380;
                }
            }
            _ => {}
        }
        out
    }
}

pub const KEYS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";
pub const SPACE: usize = 36;
pub const DELETE: usize = 37;
pub const DONE: usize = 38;

pub fn key_step(index: usize, dir: Direction) -> usize {
    use Direction::*;
    match dir {
        Left if index >= SPACE => index.saturating_sub(1).max(SPACE),
        Right if index >= SPACE => (index + 1).min(DONE),
        Left if index % 6 != 0 => index - 1,
        Right if index % 6 != 5 => index + 1,
        Up if index >= SPACE => 30 + 2 * (index - SPACE),
        Up if index >= 6 => index - 6,
        Down if index < 30 => index + 6,
        Down if index < SPACE => SPACE + (index - 30) / 2,
        _ => index,
    }
}

pub fn type_key(text: &mut String, index: usize) {
    if index == DELETE {
        text.pop();
    } else if text.chars().count() < 50 {
        if index == SPACE {
            text.push(' ');
        } else if let Some(&letter) = KEYS.as_bytes().get(index) {
            text.push(letter as char);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chords_never_merge_or_leak_a_single_click() {
        for preset in 0..3 {
            let mut router = Router::default();
            router.set_pair(preset);
            let first = [1 << 10, 1 << 4, 1 << 8][preset];
            let second = first * 2;
            let both = first | second;
            let mut tick = |a, b| {
                router.sample(
                    [
                        Some(Frame {
                            buttons: a,
                            ..Default::default()
                        }),
                        Some(Frame {
                            buttons: b,
                            slot: 1,
                            ..Default::default()
                        }),
                        None,
                        None,
                    ],
                    0,
                    Stick::Browse,
                    1.,
                )
            };
            assert!(tick(both, 0).is_empty());
            tick(0, 0);
            assert!(tick(first, second).is_empty());
            assert_eq!(tick(both, second), [Action::Quick]);
            assert!(tick(second, 0).is_empty());
            assert!(tick(both, 0).is_empty());
            assert!(tick(0, 0).is_empty());
            assert!(tick(first, 0).is_empty());
            assert_eq!(
                tick(0, 0),
                [[Action::Previous, Action::PreviousView, Action::Focus][preset]]
            );
            assert!(tick(both | 1, 0).is_empty());
            assert!(tick(0, 0).is_empty());
        }
    }

    #[test]
    fn an_idle_pad_yields_to_the_other_but_never_inherits_a_hold() {
        let a = Frame::default();
        let b = Frame { slot: 1, ..a };
        let hold = Frame { buttons: 1, ..a };
        let browse = Frame {
            sticks: [0., 0., 1., 0.],
            ..b
        };
        let mut router = Router::default();
        let mut tick = |x, y, time| router.sample([x, y, None, None], time, Stick::Browse, 1.);
        assert!(tick(Some(a), Some(b), 0).is_empty());
        assert_eq!(tick(Some(a), Some(browse), 16), [Action::Browse(true)]);
        assert!(tick(Some(hold), Some(browse), 32).is_empty());
        assert!(tick(Some(hold), None, 48).is_empty());
        assert!(tick(Some(a), Some(browse), 64).is_empty());
        assert_eq!(tick(Some(hold), Some(b), 80), [Action::Select]);
        assert_eq!(tick(Some(a), Some(browse), 96), [Action::Browse(true)]);
    }

    #[test]
    fn focus_reset_and_simultaneous_presses_do_not_merge_slots() {
        let idle = Frame::default();
        let a = Frame { buttons: 1, ..idle };
        let b = Frame {
            slot: 1,
            buttons: 2,
            ..idle
        };
        let mut router = Router::default();
        let both = [Some(a), Some(b), None, None];
        let neutral = [Some(idle), Some(Frame { slot: 1, ..idle }), None, None];
        router.sample(neutral, 0, Stick::Browse, 1.);
        assert_eq!(router.sample(both, 1, Stick::Browse, 1.), [Action::Select]);
        router = Router::default();
        assert!(router.sample(both, 2, Stick::Browse, 1.).is_empty());
        assert!(
            router
                .sample([None, Some(b), None, None], 3, Stick::Browse, 1.)
                .is_empty()
        );
        router.sample(neutral, 4, Stick::Browse, 1.);
        assert_eq!(
            router.sample([Some(idle), Some(b), None, None], 5, Stick::Browse, 1.),
            [Action::Back]
        );
    }

    #[test]
    fn directional_focus_prefers_aligned_controls_and_ignores_jitter() {
        let points = [(12., 10.), (30., 40.), (70., 10.), (10., 50.)];
        assert_eq!(
            nearest((10., 10.), Direction::Right, points.into_iter()),
            Some(2)
        );
        assert_eq!(
            nearest((10., 10.), Direction::Down, points.into_iter()),
            Some(3)
        );
        assert_eq!(nearest((10., 10.), Direction::Up, points.into_iter()), None);
    }

    #[test]
    fn reconnect_and_held_buttons_require_neutral() {
        let mut state = State::default();
        let mut frame = Frame {
            buttons: 1,
            ..Default::default()
        };
        for slot in [0, 1] {
            frame.slot = slot;
            assert!(state.sample(frame, 10, Stick::Browse, 1.).is_empty());
            frame.buttons = 0;
            state.sample(frame, 20, Stick::Browse, 1.);
            frame.buttons = 1;
            assert_eq!(state.sample(frame, 30, Stick::Browse, 1.), [Action::Select]);
            assert!(state.sample(frame, 500, Stick::Browse, 1.).is_empty());
        }
    }

    #[test]
    fn repeats_and_stick_modes_are_independent() {
        let mut s = State::default();
        let mut f = Frame::default();
        s.sample(f, 0, Stick::Browse, 1.);
        f.sticks[0] = 0.8;
        for (time, count) in [(5, 1), (374, 0), (375, 1), (509, 0), (510, 1)] {
            assert_eq!(s.sample(f, time, Stick::Browse, 1.).len(), count);
        }
        f.sticks = [0., 0., 1., -1.];
        assert_eq!(s.sample(f, 520, Stick::Browse, 1.), [Action::Browse(true)]);
        assert!(s.sample(f, 899, Stick::Browse, 1.).is_empty());
        assert_eq!(s.sample(f, 900, Stick::Browse, 1.), [Action::Browse(true)]);
        assert_eq!(s.sample(f, 1000, Stick::Subject, 0.5), [Action::Pan(8, -8)]);
        f.triggers = [1., 0.];
        assert_eq!(
            s.sample(f, 1040, Stick::Divider, 1.5),
            [Action::Frame(-44), Action::Slide(6)]
        );
    }

    #[test]
    fn keyboard_wide_keys_and_unicode_limit() {
        assert_eq!(key_step(35, Direction::Down), DONE);
        assert_eq!(key_step(DELETE, Direction::Up), 32);
        assert_eq!(key_step(SPACE, Direction::Left), SPACE);
        let mut text = "ñ".repeat(49);
        type_key(&mut text, SPACE);
        type_key(&mut text, 0);
        assert_eq!(text.chars().count(), 50);
        type_key(&mut text, DELETE);
        type_key(&mut text, DELETE);
        type_key(&mut text, 35);
        assert!(text.ends_with("ñ9"));
    }
}
