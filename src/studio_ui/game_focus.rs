use super::*;
use pad::{Action, Frame, Router, Stick};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::time::Instant;
use windows::Gaming::Input::{Gamepad, RawGameController};
use windows_sys::Win32::{
    Foundation::CloseHandle,
    System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
    },
    UI::{Input::KeyboardAndMouse::GetAsyncKeyState, WindowsAndMessaging::*},
};

type Frames = [Option<Frame>; 4];

#[derive(Clone, Copy, Default, PartialEq)]
struct Target {
    hwnd: isize,
    pid: u32,
}

impl Target {
    fn foreground() -> Self {
        let mut pid = 0;
        // Window identity can change between polls. Check again before each handoff.
        let hwnd = unsafe { GetForegroundWindow() };
        if !hwnd.is_null() {
            unsafe { GetWindowThreadProcessId(hwnd, &mut pid) };
        }
        Self {
            hwnd: hwnd as isize,
            pid,
        }
    }

    fn wuwa(self) -> bool {
        if self.pid == 0 || self.hwnd == 0 {
            return false;
        }
        let mut pid = 0;
        unsafe { GetWindowThreadProcessId(self.hwnd as _, &mut pid) };
        if pid != self.pid {
            return false;
        }
        // Query only the executable path; never keep a process handle or read game memory.
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if process.is_null() {
            return false;
        }
        let mut path = [0u16; 1024];
        let mut count = path.len() as u32;
        let ok = unsafe { QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut count) };
        unsafe { CloseHandle(process) };
        ok != 0
            && String::from_utf16_lossy(&path[..count as usize])
                .to_ascii_lowercase()
                .ends_with(r"\wuthering waves\client\binaries\win64\client-win64-shipping.exe")
    }
}

fn canvas(w: &Window) -> Option<isize> {
    let RawWindowHandle::Win32(handle) = HasWindowHandle::window_handle(w).ok()?.as_raw() else {
        return None;
    };
    Some(handle.hwnd.get())
}

pub(super) fn active(w: &Window) -> bool {
    w.is_window_active() && canvas(w) == Some(unsafe { GetForegroundWindow() } as isize)
}

fn down(key: i32) -> bool {
    unsafe { GetAsyncKeyState(key) < 0 }
}

fn keys(preset: usize) -> (bool, bool) {
    let Some(key) = b"AMK".get(preset) else {
        return (true, false);
    };
    let (alt, letter) = (down(0x12), down(*key as i32));
    (
        !alt && !letter,
        alt && letter && ![0x10, 0x11, 0x5b, 0x5c].into_iter().any(down),
    )
}

#[derive(Default)]
pub(super) struct Bridge {
    foreground: Target,
    game: Option<Target>,
    pending: Option<Instant>,
    neutral_since: Option<Instant>,
    key_ready: bool,
    router: Router,
    devices: [Option<Gamepad>; 4],
    pub(super) sony: [bool; 4],
    last_motion: Option<Instant>,
    next_probe: Option<Instant>,
}

impl Bridge {
    pub(super) fn consume_key(&mut self) -> bool {
        std::mem::take(&mut self.key_ready)
    }

    pub(super) fn reset(&mut self) {
        self.key_ready = false;
        self.router = Router::default();
        self.neutral_since = None;
        self.devices = Default::default();
        self.sony = [false; 4];
        self.last_motion = None;
        self.next_probe = None;
    }

    // Never merge WGI and XInput readings. WGI may suspend input in the background.
    fn sample_pads(&mut self, poll: fn() -> Frames, local: bool) -> (Frames, bool) {
        if self.next_probe.is_some_and(|t| Instant::now() < t) {
            return ([None; 4], false);
        }
        let input = if local { [None; 4] } else { poll() };
        let mut pads = [const { None }; 4];
        if input.iter().all(Option::is_none)
            && let Ok(list) = Gamepad::Gamepads()
        {
            for (slot, device) in pads.iter_mut().zip(list) {
                *slot = Some(device);
            }
        }
        let changed = self.devices != pads;
        if changed {
            self.devices = pads;
            self.sony = std::array::from_fn(|i| {
                self.devices[i].as_ref().is_some_and(|pad| {
                    RawGameController::FromGameController(pad)
                        .and_then(|raw| raw.HardwareVendorId())
                        .is_ok_and(|vendor| vendor == 0x054c)
                })
            });
        }
        if self.devices[0].is_none() {
            let frames = if local { poll() } else { input };
            self.next_probe = frames
                .iter()
                .all(Option::is_none)
                .then(|| Instant::now() + Duration::from_millis(900));
            return (frames, changed);
        }
        let frames = std::array::from_fn(|i| {
            let r = self.devices[i].as_ref()?.GetCurrentReading().ok()?;
            let b = r.Buttons.0;
            let masks = [
                4, 8, 16, 32, 1024, 2048, 0, 0, 2, 1, 4096, 8192, 64, 128, 256, 512,
            ];
            let buttons = masks
                .into_iter()
                .enumerate()
                .fold(0, |bits, (index, mask)| {
                    bits | (u16::from(b & mask != 0) << index)
                });
            Some(Frame {
                slot: i as u8,
                buttons,
                sticks: [
                    r.LeftThumbstickX,
                    -r.LeftThumbstickY,
                    r.RightThumbstickX,
                    -r.RightThumbstickY,
                ]
                .map(|v| v as f32),
                triggers: [r.LeftTrigger as f32, r.RightTrigger as f32],
            })
        });
        (frames, changed)
    }
}

impl Workspace {
    pub(super) fn desktop_tick(
        &mut self,
        poll: fn() -> Frames,
        now: u64,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> u64 {
        let target = Target::foreground();
        let Some(own) = canvas(w) else { return 500 };
        let local = target.hwnd == own;
        let bridge = &mut self.controls.bridge;
        if target != bridge.foreground {
            bridge.reset();
            bridge.foreground = target;
            self.controls.state = Router::default();
            self.controls.sony = false;
            self.controls.returning = false;
            if !local {
                bridge.game = target.wuwa().then_some(target);
                bridge.pending = None;
                self.controls.guarded = false;
                self.controls.from_game = false;
                self.controls.focus_notice = "";
            } else if bridge.game.is_some_and(Target::wuwa) {
                self.controls.guarded = true;
                self.controls.from_game = true;
                cx.notify();
            } else {
                bridge.game = None;
            }
        }
        if !local && bridge.game != Some(target) {
            return 350;
        }
        if self.confirming_close
            || self
                .installed
                .as_ref()
                .is_some_and(|s| s.busy || s.catalog.is_none())
        {
            bridge.reset();
            self.controls.state = Router::default();
            return 200;
        }
        let (neutral, key_pressed) = keys(self.settings.menu_key);
        let trigger = key_pressed && bridge.key_ready;
        if neutral || key_pressed {
            bridge.key_ready = neutral;
        }
        if !local {
            if bridge
                .pending
                .is_some_and(|t| t.elapsed() > Duration::from_secs(8))
            {
                bridge.pending = None;
            }
            let pair = self.settings.menu_pad;
            let chord = if pair == 3 {
                false
            } else {
                let (frames, changed) = bridge.sample_pads(poll, false);
                if changed {
                    bridge.router = Router::default();
                }
                bridge.router.set_pair(pair);
                bridge
                    .router
                    .sample(frames, now, Stick::Browse, 1.)
                    .contains(&Action::Quick)
            };
            let sleep = (pair == 3 || bridge.next_probe.is_some()) && self.settings.menu_key == 3;
            if (trigger || chord) && target.wuwa() && Target::foreground() == target {
                bridge.pending = Some(Instant::now());
                if unsafe { IsIconic(own as _) } != 0 {
                    unsafe { ShowWindow(own as _, SW_RESTORE) };
                }
                if Target::foreground() == target {
                    unsafe { SetForegroundWindow(own as _) };
                }
                if Target::foreground().hwnd != own {
                    self.controls.focus_notice = self.tr(
                        "Waiting for focus. Switch to Canvas with Alt+Tab. Navigation is paused.",
                        "Esperando foco. Cambia a Canvas con Alt+Tab. Navegación en pausa.",
                    );
                    cx.notify();
                    w.refresh();
                }
            }
            return if sleep { 350 } else { 45 };
        }
        if !active(w) {
            bridge.reset();
            return 60;
        }
        if let Some(start) = bridge.pending.take() {
            self.controls.focus_notice = "";
            if start.elapsed() <= Duration::from_secs(8) && !w.has_active_dialog(cx) {
                self.toggle_quick(w, cx);
            }
            w.refresh();
            return 40;
        }
        let (frames, changed) = bridge.sample_pads(poll, true);
        let connected = frames.iter().any(Option::is_some);
        if changed || self.controls.connected != Some(connected) {
            self.controls.connected = Some(connected);
            self.controls.state = Router::default();
            if !connected {
                self.controls.active = false;
            }
            self.controls.sony = bridge.sony[0] && bridge.devices[1].is_none();
            if !connected && self.controls.from_game {
                self.controls.guarded = true;
            }
            w.refresh();
            cx.notify();
        }
        let idle = frames.iter().flatten().all(|f| f.neutral());
        if self.controls.returning {
            if changed || down(0x1b) || w.has_active_dialog(cx) {
                self.controls.returning = false;
                bridge.neutral_since = None;
                self.controls.focus_notice = self.tr("Return cancelled.", "Regreso cancelado.");
                cx.notify();
                return 60;
            }
            if !neutral
                || !idle
                || [0x01, 0x0d, 0x20, 0x1b, 0x12].into_iter().any(down)
                || !poll().into_iter().flatten().all(Frame::neutral)
            {
                bridge.neutral_since = None;
                return 40;
            }
            if bridge
                .neutral_since
                .get_or_insert_with(Instant::now)
                .elapsed()
                < Duration::from_millis(250)
            {
                return 40;
            }
            self.controls.returning = false;
            self.controls.state = Router::default();
            bridge.neutral_since = None;
            let success = bridge.game.is_some_and(|game| {
                if !game.wuwa() || !active(w) {
                    return false;
                }
                unsafe { SetForegroundWindow(game.hwnd as _) };
                Target::foreground() == game
            });
            self.controls.focus_notice = if success {
                ""
            } else {
                self.tr(
                    "Could not confirm WuWa focus. Switch manually with Alt+Tab.",
                    "No se confirmó el foco de WuWa. Cambia con Alt+Tab.",
                )
            };
            cx.notify();
            return 60;
        }
        if !idle {
            bridge.last_motion = Some(Instant::now());
        }
        let fast = bridge
            .last_motion
            .is_some_and(|t| t.elapsed() < Duration::from_millis(750));
        if active(w) {
            if trigger {
                self.toggle_quick(w, cx);
            } else {
                self.feed(frames, now, w, cx);
            }
        }
        if fast {
            16
        } else if connected || !neutral {
            45
        } else {
            220
        }
    }
}
