use super::*;
use std::time::Duration;

#[repr(C)]
#[derive(Default)]
struct Controller {
    packet: u32,
    buttons: u16,
    left_trigger: u8,
    right_trigger: u8,
    sticks: [i16; 4],
}
#[link(name = "xinput9_1_0")]
unsafe extern "system" {
    fn XInputGetState(index: u32, state: *mut Controller) -> u32;
}

fn normalized(slot: u8, state: Controller) -> candidate::pad::Frame {
    let masks: [u16; 16] = [
        0x1000, 0x2000, 0x4000, 0x8000, 0x100, 0x200, 0, 0, 0x20, 0x10, 0x40, 0x80, 1, 2, 4, 8,
    ];
    let buttons = masks.into_iter().enumerate().fold(0u16, |bits, (i, mask)| {
        if state.buttons & mask != 0 {
            bits | (1 << i)
        } else {
            bits
        }
    });
    let [lx, ly, rx, ry] = state.sticks.map(|v| (v as f32 / 32767.).clamp(-1., 1.));
    candidate::pad::Frame {
        slot,
        buttons,
        sticks: [lx, -ly, rx, -ry],
        triggers: [
            state.left_trigger as f32 / 255.,
            state.right_trigger as f32 / 255.,
        ],
    }
}

pub fn candidate_frames() -> [Option<candidate::pad::Frame>; 4] {
    std::array::from_fn(|slot| {
        let mut state = Controller::default();
        // XInput writes a complete XINPUT_STATE to the caller-owned buffer.
        (unsafe { XInputGetState(slot as u32, &mut state) } == 0)
            .then(|| normalized(slot as u8, state))
    })
}

pub fn listen(window: &mut Window, cx: &mut Context<Editor>) {
    cx.spawn_in(window, async move |editor, cx| {
        let mut last = [None; 4];

        loop {
            cx.background_executor()
                .timer(Duration::from_millis(45))
                .await;
            if editor
                .update_in(cx, |editor, window, cx| {
                    if !window.is_window_active() || editor.busy && !window.has_active_dialog(cx) {
                        last = [None; 4];
                        return;
                    }
                    // Poll only the active editor. Never inject system input or send keys to another app.
                    let state = std::array::from_fn(|i| {
                        let mut sample = Controller::default();
                        (unsafe { XInputGetState(i as u32, &mut sample) } == 0)
                            .then_some(sample.buttons)
                    });
                    let event = next_button(&mut last, state);
                    if let Some(i) = editor.active_pad
                        && state[i].is_none()
                    {
                        editor.active_pad = None;
                        cx.notify();
                    }
                    let Some((id, buttons)) = event else { return };
                    match buttons {
                        1 | 4 => window.focus_prev(cx),
                        2 | 8 => window.focus_next(cx),
                        0x1000 | 0x2000 if buttons == 0x1000 || window.has_active_dialog(cx) => {
                            let key = if buttons == 0x1000 { "enter" } else { "escape" };
                            let focused = window.focused(cx);
                            window.defer(cx, move |w, cx| {
                                if w.is_window_active() && w.focused(cx) == focused {
                                    for event in candidate::control_stroke(key) {
                                        w.dispatch_event(event, cx);
                                    }
                                }
                            });
                        }
                        0x2000 => editor.navigate(Section::Library, window, cx),
                        _ => return,
                    }
                    if editor.active_pad != Some(id) {
                        editor.active_pad = Some(id);
                        cx.notify();
                    }
                })
                .is_err()
            {
                break;
            }
        }
    })
    .detach();
}

fn next_button(last: &mut [Option<u16>; 4], state: [Option<u16>; 4]) -> Option<(usize, u16)> {
    let old = std::mem::replace(last, state);
    state
        .into_iter()
        .enumerate()
        .find_map(|(i, b)| match (old[i], b) {
            (Some(0), Some(key @ (1 | 2 | 4 | 8 | 0x1000 | 0x2000))) => Some((i, key)),
            _ => None,
        })
}
#[cfg(test)]
mod tests {
    use super::next_button;
    #[test]
    fn candidate_maps_view_menu_and_axes_without_reading_devices() {
        let frame = super::normalized(
            2,
            super::Controller {
                buttons: 0x8024,
                sticks: [0, i16::MIN, i16::MAX, 0],
                right_trigger: 255,
                ..Default::default()
            },
        );
        assert_eq!(frame.buttons, (1 << 3) | (1 << 8) | (1 << 14));
        assert_eq!(frame.sticks, [0., 1., 1., 0.]);
        assert_eq!(frame.triggers, [0., 1.]);
    }
    #[test]
    fn no_held_activation_after_focus_change_or_connection() {
        let mut last = [None; 4];
        let sample = |a, b| [Some(a), Some(b), None, None];
        assert_eq!(next_button(&mut last, sample(0, 0x1000)), None);
        assert_eq!(next_button(&mut last, sample(0, 0)), None);
        assert_eq!(next_button(&mut last, sample(0, 0x1000)), Some((1, 0x1000)));
        assert_eq!(next_button(&mut last, sample(0, 0x1000)), None);
        assert_eq!(next_button(&mut last, sample(1, 0x1000)), Some((0, 1)));
    }
}
