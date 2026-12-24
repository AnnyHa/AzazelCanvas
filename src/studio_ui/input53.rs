use super::*;
use pad::{Action, Direction, Frame, Stick};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Instant,
};

type Centers = Rc<RefCell<Vec<(FocusHandle, (f32, f32))>>>;

fn rail_step(pos: usize, len: usize, forward: bool) -> Option<usize> {
    if forward { pos.checked_add(1).filter(|&i| i < len) } else { pos.checked_sub(1) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_right_presses_then_a_activate_the_focused_core_tile_once() {
        let mut model = Session::connected(1);
        model.available.fill([true; SCENES.len()]);
        let terminal = Key { owner: 1, scene: 0 };
        let team = Key { owner: 1, scene: 1 };
        let bank = Key { owner: 0, scene: 2 };
        model.disk_routes = Some(vec![terminal, team, bank]);
        assert!(model.open(Source::Global(None)));
        let rows = model.filtered();
        let mut focus = 0;
        let mut router = pad::Router::default();
        let mut tick = |buttons, time| router.sample(
            [Some(Frame { buttons, ..Frame::default() }), None, None, None],
            time, Stick::Browse, 1.);
        for t in [0, 200] {
            tick(0, t);
            assert_eq!(tick(1 << 15, t + 16), [Action::Move(Direction::Right)]);
            focus = rail_step(focus, rows.len(), true).unwrap();
            assert_eq!(model.current, terminal);
        }
        assert_eq!(rows[focus], bank);
        tick(0, 400);
        assert_eq!(tick(1, 416), [Action::Select]);
        assert!(tick(1, 576).is_empty());
        let [PlatformInput::KeyDown(down), PlatformInput::KeyUp(up)] = control_stroke("enter")
            else { panic!("GPUI clicks require the matching key release") };
        assert_eq!(down.keystroke.key, "enter");
        assert_eq!(up.keystroke, down.keystroke);
        assert!(!down.is_held);
        assert_eq!(model.select_tile(rows[focus]), Some(2));
        assert_eq!(model.current, bank);
    }
}

pub(super) trait Target: Sized {
    fn pad_target(self, controls: &Controls, handle: &FocusHandle) -> Self;
}

impl Target for gpui::component::button::Button {
    fn pad_target(self, controls: &Controls, handle: &FocusHandle) -> Self {
        self.track_focus(handle).child(controls.measure(handle))
    }
}

pub(super) struct Controls {
    #[cfg(feature = "desktop")]
    pub bridge: game_focus::Bridge,
    pub quick: bool,
    pub quick_first: FocusHandle,
    pub guarded: bool,
    pub from_game: bool,
    pub returning: bool,
    pub focus_notice: &'static str,
    pub sony: bool,
    pub active: bool,
    pub hardware: bool,
    pub synthetic: bool,
    pub menu: bool,
    pub connected: Option<bool>,
    pub tools: [FocusHandle; 4],
    pub tiles: Vec<FocusHandle>,
    pub results: Vec<FocusHandle>,
    pub layers: [FocusHandle; 3],
    pub references: Vec<FocusHandle>,
    pub end_compare: FocusHandle,
    pub keys: [FocusHandle; 39],
    pub typed: String,
    pub ranges: [FocusHandle; 9],
    pub full: FocusHandle,
    pub compare: FocusHandle,
    pub favorite: FocusHandle,
    pub guide: FocusHandle,
    pub presets: [FocusHandle; 6],
    pub looks: [FocusHandle; 3],
    pub arrows: [FocusHandle; 2],
    pub edit: FocusHandle,
    pub centers: Centers,
    pub save: FocusHandle,
    pub all: FocusHandle,
    pub mix: FocusHandle,
    pub priority: FocusHandle,
    pub cards: Vec<FocusHandle>,
    pub card_actions: Vec<[FocusHandle; 3]>,
    pub routes: [FocusHandle; GLOBALS],
    pub actions: [FocusHandle; 6],
    pub core: [FocusHandle; 32],
    pub core_scroll: Option<ScrollHandle>,
    pub providers: [FocusHandle; GLOBALS],
    pub library_controls: [FocusHandle; 5],
    pub source: FocusHandle,
    pub settings_tab: FocusHandle,
    pub reset: FocusHandle,
    pub restore: FocusHandle,
    pub discard: FocusHandle,
    pub filter: FocusHandle,
    pub state: pad::Router,
    sending: Rc<Cell<bool>>,
}

impl Controls {
    pub fn reset_input(&mut self) {
        self.state = pad::Router::default();
        self.active = false;
        self.sony = false;
        self.returning = false;
        #[cfg(feature = "desktop")]
        self.bridge.reset();
    }

    pub fn new(host: &Host, cx: &App) -> Self {
        let focus = || cx.focus_handle();
        Self {
            #[cfg(feature = "desktop")]
            bridge: Default::default(),
            quick: false,
            quick_first: focus(),
            guarded: false,
            from_game: false,
            returning: false,
            focus_notice: "",
            sony: false,
            active: false,
            hardware: host.poll.is_some(),
            synthetic: session::INTERNAL && host.synthetic,
            menu: false,
            connected: None,
            tools: std::array::from_fn(|_| focus()),
            tiles: vec![],
            results: vec![],
            layers: std::array::from_fn(|_| focus()),
            references: vec![],
            end_compare: focus(),
            keys: std::array::from_fn(|_| focus()),
            ranges: std::array::from_fn(|_| focus()),
            typed: String::new(),
            full: focus(),
            compare: focus(),
            favorite: focus(),
            guide: focus(),
            presets: std::array::from_fn(|_| focus()),
            looks: std::array::from_fn(|_| focus()),
            arrows: std::array::from_fn(|_| focus()),
            edit: focus(),
            centers: Rc::default(),
            save: focus(),
            all: focus(),
            mix: focus(),
            priority: focus(),
            cards: vec![],
            card_actions: vec![],
            routes: std::array::from_fn(|_| focus()),
            actions: std::array::from_fn(|_| focus()),
            core: std::array::from_fn(|_| focus()),
            core_scroll: None,
            providers: std::array::from_fn(|_| focus()),
            library_controls: std::array::from_fn(|_| focus()),
            source: focus(),
            settings_tab: focus(),
            reset: focus(),
            restore: focus(),
            discard: focus(),
            filter: focus(),
            state: pad::Router::default(),
            sending: Rc::default(),
        }
    }

    pub fn measure(&self, handle: &FocusHandle) -> Div {
        let targets = self.centers.clone();
        let handle = handle.clone();
        div()
            .absolute()
            .inset_0()
            .child(div().size_full())
            .on_children_prepainted(move |bounds, _, _| {
                if let Some(b) = bounds.first() {
                    let x = f32::from(b.origin.x) + f32::from(b.size.width) * 0.5;
                    let y = f32::from(b.origin.y) + f32::from(b.size.height) * 0.5;
                    let mut targets = targets.borrow_mut();
                    if let Some((_, center)) = targets.iter_mut().find(|(h, _)| h == &handle) {
                        *center = (x, y);
                    } else {
                        targets.push((handle.clone(), (x, y)));
                    }
                }
            })
    }
}

fn synthetic(key: &str) -> Option<Frame> {
    let mut f = Frame::default();
    match key {
        "minus" | "-" | "_" => f.triggers[0] = 1.,
        "equal" | "=" | "+" => f.triggers[1] = 1.,
        "a" => f.sticks[2] = -1.,
        "d" => f.sticks[2] = 1.,
        "w" => f.sticks[3] = -1.,
        "s" => f.sticks[3] = 1.,
        _ => {
            let bit = match key {
                "enter" => 0,
                "backspace" => 1,
                "x" => 2,
                "y" => 3,
                "q" => 4,
                "e" => 5,
                "f" => 8,
                "k" => 9,
                "pageup" => 10,
                "pagedown" => 11,
                "up" => 12,
                "down" => 13,
                "left" => 14,
                "right" => 15,
                _ => return None,
            };
            f.buttons = 1 << bit;
        }
    }
    Some(f)
}

impl Workspace {
    pub(super) fn sync_controls(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let n = self.model.names.len();
        let c = &mut self.controls;
        let old = c.cards.len();
        if old == n { return; }
        c.tiles.resize_with(n * SCENES.len(), || cx.focus_handle());
        c.results.resize_with(n * SCENES.len(), || cx.focus_handle());
        c.references.resize_with(n + 4, || cx.focus_handle());
        c.cards.resize_with(n, || cx.focus_handle());
        c.card_actions.resize_with(n, || std::array::from_fn(|_| cx.focus_handle()));
        for handle in c.cards.iter().skip(old).chain(c.card_actions.iter().skip(old).flatten()) {
            Self::track_library_focus(handle, w, cx);
        }
    }

    fn track_library_focus(handle: &FocusHandle, w: &mut Window, cx: &mut Context<Self>) {
            cx.on_focus(handle, w, |s, w, cx| {
                if (s.section != Section::Library && s.core().is_none()) || w.has_active_dialog(cx) {
                    return;
                }
                let scroll = &s.scroll[s.section as usize];
                let centers = s.controls.centers.borrow();
                if let Some((_, (_, y))) = centers.iter().find(|(h, _)| h.is_focused(w)) {
                    let view = scroll.bounds();
                    let pad = 55f32.min(f32::from(view.size.height) * 0.45);
                    let top = f32::from(view.top()) + pad;
                    let bottom = f32::from(view.bottom()) - pad;
                    if top <= bottom {
                        let mut offset = scroll.offset();
                        offset.y = (offset.y + px(y.clamp(top, bottom) - *y))
                            .clamp(-scroll.max_offset().y, px(0.));
                        scroll.set_offset(offset);
                        cx.notify();
                    }
                }
            })
            .detach();
    }

    pub(super) fn start_controls(&mut self, host: Host, w: &mut Window, cx: &mut Context<Self>) {
        self.sync_controls(w, cx);
        for handle in self.controls.routes.iter()
            .chain(&self.controls.providers)
            .chain(&self.controls.core)
            .chain(&self.controls.looks)
            .chain(&self.controls.layers)
            .chain(&self.controls.library_controls)
            .chain([&self.controls.mix, &self.controls.priority])
        {
            Self::track_library_focus(handle, w, cx);
        }
        let target = cx.weak_entity();
        let sending = self.controls.sending.clone();
        cx.intercept_keystrokes(move |event, w, cx| {
            if sending.get() || !w.is_window_active() {
                return;
            }
            let mods = &event.keystroke.modifiers;
            let frame =
                if session::INTERNAL && host.synthetic && mods.control && mods.shift && !mods.alt && !mods.platform {
                    synthetic(&event.keystroke.key.to_ascii_lowercase())
                } else {
                    None
                };
            if frame.is_some() {
                cx.stop_propagation();
            }
            if event.keystroke.key == "escape" && w.has_active_dialog(cx) {
                w.close_dialog(cx);
                cx.stop_propagation();
            }
            let _ = target.update(cx, |s, cx| {
                #[cfg(feature = "desktop")]
                if mods.alt && !mods.control && !mods.shift && !mods.platform
                    && s.installed.is_some() && game_focus::active(w)
                    && ["a", "m", "k"].get(s.settings.menu_key).is_some_and(|k| event.keystroke.key.eq_ignore_ascii_case(k)) {
                    cx.stop_propagation();
                    if s.controls.bridge.consume_key() {
                        s.pointer_input(cx);
                        s.toggle_quick(w, cx);
                    }
                    return;
                }
                if let Some(frame) = frame {
                    // A Story pulse includes release; continuous holds are exercised by state tests.
                    s.controls.state = pad::Router::default();
                    s.feed([Some(Frame::default()), None, None, None], 0, w, cx);
                    s.feed([Some(frame), None, None, None], 16, w, cx);
                } else {
                    s.pointer_input(cx);
                }
            });
        })
        .detach();
        cx.observe_window_activation(w, |s, w, cx| {
            if !w.is_window_active() {
                s.controls.connected = None;
                s.controls.reset_input();
                s.preview.adjusting = false;
                s.drag = None;
                s.pointer_input(cx);
                w.refresh();
            }
        })
        .detach();
        let Some(poll) = host.poll else { return };
        cx.spawn_in(w, async move |weak, w| {
            let start = Instant::now();
            let mut delay = 40;
            loop {
                w.background_executor()
                    .timer(Duration::from_millis(delay))
                    .await;
                if weak
                    .update_in(w, |s, w, cx| {
                        #[cfg(feature = "desktop")]
                        if s.installed.is_some() {
                            delay = s.desktop_tick(poll, start.elapsed().as_millis() as u64, w, cx);
                            return;
                        }
                        if !w.is_window_active() {
                            return;
                        }
                        let frames = poll();
                        let connected = frames.iter().any(Option::is_some);
                        if Some(connected) != s.controls.connected {
                            s.controls.connected = Some(connected);
                            if !connected { s.pointer_input(cx); }
                            w.refresh();
                        }
                        if s.installed.as_ref().is_some_and(|state| state.busy) {
                            s.controls.state = pad::Router::default();
                            return;
                        }
                        s.feed(frames, start.elapsed().as_millis() as u64, w, cx);
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }

    pub(super) fn pointer_input(&mut self, cx: &mut Context<Self>) {
        if self.controls.active {
            self.controls.active = false;
            self.controls.state = pad::Router::default();
            cx.notify();
        }
    }

    pub(super) fn menu_changed(&mut self, open: &bool, _: &mut Window, cx: &mut Context<Self>) {
        self.controls.menu = *open;
        cx.notify();
    }

    pub(super) fn allow_pad(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.controls.guarded = false;
        self.controls.reset_input();
        self.controls.active = true;
        if w.has_active_dialog(cx) && self.controls.quick {
            self.controls.quick_first.focus(w, cx);
        }
        w.refresh();
        cx.notify();
    }

    pub(super) fn feed(&mut self, frames: [Option<Frame>; 4], now: u64, w: &mut Window, cx: &mut Context<Self>) {
        let stick = if self.model.reference.is_some() {
            Stick::Divider
        } else if self.section == Section::Studio
            && !self.preview.focus_mode
            && self.model.can_move()
        {
            Stick::Subject
        } else {
            Stick::Browse
        };
        let sensitivity = self.settings.sensitivity.read(cx).value().start() / 100.;
        if !self.controls.synthetic {
            self.controls.state.set_pair(self.settings.menu_pad);
        }
        let actions = self.controls.state.sample(frames, now, stick, sensitivity);
        if actions.is_empty() {
            return;
        }
        #[cfg(feature = "desktop")]
        if let Some(i) = self.controls.state.last_slot {
            self.controls.sony = self.controls.bridge.sony[i];
        }
        if actions.contains(&Action::Quick) {
            if self.controls.guarded && self.controls.quick && w.has_active_dialog(cx) {
                self.allow_pad(w, cx);
            } else {
                self.controls.active = true;
                self.toggle_quick(w, cx);
            }
            return;
        }
        if self.controls.guarded { return; }
        if !self.controls.active {
            self.controls.active = true;
            if !w.has_active_dialog(cx) && !self.controls.menu {
                self.initial_focus(w, cx);
                cx.notify();
            }
            if !self.controls.synthetic {
                self.controls.state = pad::Router::default();
                cx.notify();
                return;
            }
        }
        for action in actions {
            #[cfg(feature = "desktop")]
            if !game_focus::active(w) { break; }
            self.pad_action(action, w, cx);
        }
        cx.notify();
    }

    pub(super) fn initial_focus(&self, w: &mut Window, cx: &mut Context<Self>) {
        let handle = if self.installed.as_ref().is_some_and(|s| s.catalog.is_none()) {
            &self.controls.actions[5]
        } else if self.section == Section::Library && self.model.disk_routes.is_some() {
            let first = self.model.order[0];
            if self.model.hidden[first] || !self.model.available[first].iter().any(|&v| v) {
                &self.controls.card_actions[first][0]
            } else {
                &self.controls.cards[first]
            }
        } else if self.section == Section::Library {
            &self.controls.mix
        } else if self.preview.focus_mode {
            &self.controls.full
        } else if self.model.filtered().is_empty() && self.core().is_some() && self.section == Section::Studio {
            &self.controls.core[16]
        } else if self.model.filtered().is_empty() {
            &self.controls.filter
        } else if matches!(self.model.source, Source::Global(Some(_))) {
            &self.controls.all
        } else {
            &self.controls.tiles[self.model.current.index()]
        };
        handle.focus(w, cx);
    }

    fn local_key(&self, key: &'static str, w: &Window, cx: &mut Context<Self>) {
        let sending = self.controls.sending.clone();
        let focused = w.focused(cx);
        // Dispatch only after releasing the workspace borrow: a button can re-enter it.
        w.defer(cx, move |w, cx| {
            #[cfg(feature = "desktop")]
            if !game_focus::active(w) { return; }
            if !w.is_window_active() || w.focused(cx) != focused {
                return;
            }
            sending.set(true);
            for event in control_stroke(key) {
                w.dispatch_event(event, cx);
            }
            sending.set(false);
        });
    }

    fn move_control(&mut self, dir: Direction, w: &mut Window, cx: &mut Context<Self>) {
        use Direction::*;
        let forward = matches!(dir, Down | Right);
        if let Some(i) = self.controls.keys.iter().position(|h| h.is_focused(w)) {
            self.controls.keys[pad::key_step(i, dir)].focus(w, cx);
            return;
        }
        if matches!(dir, Left | Right) {
            if let Some(i) = self
                .controls
                .ranges
                .iter()
                .position(|h| h.contains_focused(w, cx))
            {
                let step = [12, 3, 4, 4, 1, 4, 4, 4, 1][i];
                self.adjust_range(i, if forward { step } else { -step }, w, cx);
                return;
            }
            let rows = self.model.filtered();
            if let Some(pos) = rows
                .iter()
                .position(|k| self.controls.tiles[k.index()].is_focused(w))
            {
                if let Some(i) = rail_step(pos, rows.len(), forward) {
                    self.controls.tiles[rows[i].index()].focus(w, cx);
                    self.preview.rail.scroll_to_item(i);
                    return;
                }
            }
        }
        if !w.has_active_dialog(cx) {
            let targets = self.controls.centers.borrow();
            if let Some((_, from)) = targets.iter().find(|(h, _)| h.contains_focused(w, cx))
                && let Some(i) = pad::nearest(*from, dir, targets.iter().map(|(_, p)| *p))
            {
                let target = &targets[i].0;
                target.focus(w, cx);
                if let Some(pos) = self
                    .model
                    .filtered()
                    .iter()
                    .position(|k| self.controls.tiles[k.index()].is_focused(w))
                {
                    self.preview.rail.scroll_to_item(pos);
                }
                return;
            }
        }
        if forward {
            w.focus_next(cx);
        } else {
            w.focus_prev(cx);
        }
    }

    fn adjust_range(&mut self, i: usize, delta: i32, w: &mut Window, cx: &mut Context<Self>) {
        let state = match i {
            0 => &self.preview.ratio,
            1 => &self.preview.divider,
            2..=4 => &self.preview.axes[i - 2],
            5 => &self.settings.glass,
            6 => &self.settings.radius,
            8 => &self.preview.transparency,
            _ => &self.settings.sensitivity,
        };
        let range = state.read(cx);
        let old = range.value().start();
        let step = if delta == 0 {
            if old >= range.max_value() { -1 } else { 1 }
        } else {
            delta
        };
        let next = (old + step as f32).clamp(range.min_value(), range.max_value());
        if i == 0 {
            self.settings.auto = false;
        }
        state.update(cx, |r, cx| r.set_value(next, w, cx));
        if i == 8 {
            self.change_transparency(next as i32, cx);
        }
        if (2..=4).contains(&i) && self.model.can_move() {
            let d = &mut self.model.edit().draft;
            let mut values = [d.x, d.y, d.scale];
            values[i - 2] = next as i32;
            d.adjust(values[0], values[1], values[2]);
            self.reconcile(w, cx);
        }
    }

    fn pad_action(&mut self, action: Action, w: &mut Window, cx: &mut Context<Self>) {
        use Action::*;
        if let Some(state) = &self.installed {
            if state.busy { return; }
            if state.catalog.is_none() {
                if action == Select { self.refresh_installed(cx); }
                return;
            }
        }
        if self.controls.menu {
            match action {
                Back => self.local_key("escape", w, cx),
                Select => self.local_key("enter", w, cx),
                Previous | Move(Direction::Left | Direction::Up) => self.local_key("up", w, cx),
                Next | Move(_) => self.local_key("down", w, cx),
                _ => {}
            }
            return;
        }
        let dialog = w.has_active_dialog(cx);
        match action {
            Quick => return,
            Back if dialog => w.close_dialog(cx),
            PreviousView | NextView if dialog => {
                if let Some(scroll) = &self.controls.core_scroll {
                    scroll_keys_for(scroll, if action == PreviousView { "pageup" } else { "pagedown" });
                }
            }
            Previous => w.focus_prev(cx),
            Next => w.focus_next(cx),
            Move(dir) => self.move_control(dir, w, cx),
            Select if dialog && self.finder.focus_handle(cx).is_focused(w) => {
                self.dialog(Panel::Keys, w, cx)
            }
            Select => {
                if let Some(i) = self
                    .controls
                    .ranges
                    .iter()
                    .position(|h| h.contains_focused(w, cx))
                {
                    self.adjust_range(i, 0, w, cx);
                } else if self.focus.is_focused(w) || w.focused(cx).is_none() {
                    if dialog {
                        w.focus_next(cx);
                    } else {
                        self.initial_focus(w, cx);
                    }
                } else {
                    self.local_key("enter", w, cx);
                }
            }
            _ if dialog => return,
            Back if self.section == Section::Library => {
                let source = if !self.model.rows(self.model.source).is_empty() {
                    self.model.source
                } else { Source::Global(None) };
                self.open(source, Section::Immersive, w, cx);
            }
            Back if self.preview.focus_mode => self.toggle_focus_mode(w, cx),
            Back if self.model.reference.is_some() => self.compare(w, cx),
            Back if self.model.filter != Filter::All => {
                self.model.filter = Filter::All;
                self.reconcile(w, cx);
                self.initial_focus(w, cx);
            }
            Back => self.navigate(Section::Library, w, cx),
            PreviousView | NextView if !self.preview.focus_mode => {
                let next = (self.section as usize + if action == NextView { 1 } else { 2 }) % 3;
                self.navigate(
                    [Section::Immersive, Section::Library, Section::Studio][next],
                    w,
                    cx,
                );
            }
            _ if self.section == Section::Library => return,
            Find if !self.preview.focus_mode => self.dialog(Panel::Find, w, cx),
            _ if self.model.filtered().is_empty() => return,
            Focus => self.toggle_focus_mode(w, cx),
            Frame(delta) => {
                if delta != 0 {
                    self.adjust_range(0, delta, w, cx)
                }
            }
            Browse(next) => {
                self.step(next, w, cx);
                self.initial_focus(w, cx);
            }
            _ if self.preview.focus_mode => return,
            Favorite => {
                self.model.edit().favorite ^= true;
                self.reconcile(w, cx);
                self.initial_focus(w, cx);
            }
            Compare => self.compare(w, cx),
            Slide(delta) => self.adjust_range(1, delta, w, cx),
            Pan(x, y) if self.model.can_move() => {
                let d = &mut self.model.edit().draft;
                d.adjust(d.x + x, d.y + y, d.scale);
                self.reconcile(w, cx);
            }
            _ => {}
        }
        cx.notify();
    }

    pub(super) fn glyph(&self, key: &'static str) -> &'static str {
        if self.settings.glyphs != 2 && !(self.settings.glyphs == 0 && self.controls.sony) {
            return key;
        }
        match key {
            "A" => "×",
            "B" => "○",
            "X" => "□",
            "Y" => "△",
            "LB RB" => "L1 R1",
            "LT RT" => "L2 R2",
            "LS + RS" => "L3 + R3",
            "LB + RB" => "L1 + R1",
            "View + Menu" => "Share + Options",
            "LS RS" => "L3 R3",
            "Menu" => "Options",
            "View" => "Share",
            _ => key,
        }
    }

    pub(super) fn hints(&self) -> Div {
        let mut hints = vec![
            ("A", self.tr("Select", "Elegir")),
            ("B", self.tr("Back", "Volver")),
            ("D-pad", self.tr("Navigate", "Navegar")),
        ];
        if self.section == Section::Library {
            hints.push(("LB RB", self.tr("Views", "Vistas")));
            hints.push(("LS RS", self.tr("Cycle focus", "Cambiar foco")));
        } else {
            if !self.preview.focus_mode {
                hints.push(("LB RB", self.tr("Views", "Vistas")));
                if self.model.reference.is_none() {
                    hints.push(("X", self.tr("Favorite", "Favorito")));
                    hints.push(("Y", self.tr("Compare", "Comparar")));
                }
            }
            hints.push(("LT RT", self.tr("Frame", "Formato")));
            hints.push((
                "RS",
                if self.model.reference.is_some() {
                    self.tr("Divider", "Divisor")
                } else if self.section == Section::Studio
                    && self.model.can_move()
                    && !self.preview.focus_mode
                {
                    self.tr("Move", "Mover")
                } else {
                    self.tr("Browse", "Recorrer")
                },
            ));
        }
        let mut bar = h_flex()
            .w_full()
            .flex_none()
            .flex_wrap()
            .items_center()
            .justify_center()
            .gap(px(10.))
            .bg(rgb(0x101c26))
            .p_2()
            .text_size(px(13.));
        for (key, label) in hints {
            bar = bar.child(
                h_flex()
                    .gap_1()
                    .child(
                        div()
                            .font_semibold()
                            .text_color(rgb(CYAN))
                            .child(self.glyph(key)),
                    )
                    .child(label),
            );
        }
        bar
    }
}
