pub const SCENES: [(&str, &str); 21] = [
    ("T01", "Terminal"),
    ("E01", "Team"),
    ("DBB", "Data Bank"),
    ("SYN", "Synthesis"),
    ("INV", "Supplies"),
    ("ST01", "Store"),
    ("P31", "Pioneer Podcast"),
    ("A99", "Quests"),
    ("GB", "Guidebook"),
    ("H01", "Loading 1"),
    ("H02", "Loading 2"),
    ("H03", "Loading 3"),
    ("H04", "Loading 4"),
    ("H05", "Loading 5"),
    ("H06", "Loading 6"),
    ("H06B", "Loading 6B"),
    ("FOR", "Forte"),
    ("O1", "Overview"),
    ("W1", "Weapon"),
    ("E3", "Echo"),
    ("C3a", "Resonance Chain"),
];
pub const GLOBALS: usize = 9;
pub const IDS: [&str; 2] = ["azazel.lucy", "azazel.shorekeeper"];
// Story builds this module in its own crate, without the desktop feature.
pub const INTERNAL: bool = cfg!(any(feature = "connected", feature = "preview", not(feature = "desktop")));

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Key {
    pub owner: usize,
    pub scene: usize,
}

impl Key {
    pub fn index(self) -> usize {
        self.owner * SCENES.len() + self.scene
    }
    pub fn sample(self) -> usize {
        (self.scene + self.owner) % 3
    }
    pub fn loading(self) -> bool {
        SCENES[self.scene].0.starts_with('H')
    }
    pub fn panel(self) -> bool {
        matches!(SCENES[self.scene].0, "O1" | "W1" | "E3" | "C3a")
    }
    pub fn movable(self) -> bool {
        self.scene != 1 && !self.panel()
    }
    pub fn matches(self, query: &str, names: &[String]) -> bool {
        if query.trim().is_empty() { return true; }
        let (code, name) = SCENES[self.scene];
        format!("{name} {code} {}", names[self.owner])
            .to_lowercase()
            .contains(&query.trim().to_lowercase())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Pack(usize),
    Global(Option<usize>),
    Rotation,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Menus,
    Loading,
    Panels,
    Favorites,
    Edited,
    Active,
    Disabled,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draft {
    pub x: i32,
    pub y: i32,
    pub scale: i32,
    pub look: usize,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            x: 0,
            y: 0,
            scale: 100,
            look: 0,
        }
    }
}

impl Draft {
    pub fn adjust(&mut self, x: i32, y: i32, scale: i32) {
        self.x = x.clamp(-650, 650);
        self.y = y.clamp(-420, 180);
        self.scale = scale.clamp(45, 160);
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Work {
    pub draft: Draft,
    pub saved: Draft,
    pub previous: Option<Draft>,
    pub favorite: bool,
}

impl Work {
    pub fn dirty(self) -> bool {
        self.draft != self.saved
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reference {
    Saved,
    Look(usize),
    Other(usize),
}

#[derive(Clone, Copy)]
pub struct Review {
    pub key: Key,
    pub restore: bool,
    expected: Work,
}

pub struct Session {
    pub ids: Vec<String>,
    pub names: Vec<String>,
    pub available: Vec<[bool; SCENES.len()]>,
    pub installed: bool,
    pub disk_routes: Option<Vec<Key>>,
    pub interactive: bool,
    pub direct_sizes: [Option<(u32, u32)>; SCENES.len()],
    pub panel_route: bool,
    pub source: Source,
    pub current: Key,
    pub filter: Filter,
    pub hidden: Vec<bool>,
    pub undo_visibility: Option<Vec<bool>>,
    pub order: Vec<usize>,
    pub priority: bool,
    pub undo_order: Option<(Vec<usize>, bool)>,
    pub pins: [Option<usize>; GLOBALS],
    pub route: Option<usize>,
    pub reference: Option<Reference>,
    pub log: Vec<(Key, bool, Draft)>,
    works: Vec<Work>,
    pub seed: u64,
}

impl Session {
    pub fn direct_view(&self) -> bool {
        self.direct_sizes[self.current.scene].is_some()
    }

    pub fn read_only_art(&self) -> bool {
        self.direct_view() || (self.panel_route && self.current.panel())
    }

    pub fn can_move(&self) -> bool {
        INTERNAL && !self.direct_view() && self.current.movable()
    }

    pub fn has_drafts(&self) -> bool {
        self.works.iter().any(|work| work.dirty())
    }

    pub fn new(seed: u64) -> Self {
        Self {
            ids: vec!["Demo A".into(), "Demo B".into()],
            names: vec!["Demo A".into(), "Demo B".into()],
            installed: false,
            disk_routes: None,
            interactive: false,
            direct_sizes: [None; SCENES.len()],
            panel_route: false,
            available: vec![std::array::from_fn(|i| i < 3 || (9..12).contains(&i)); 2],
            source: Source::Pack(0),
            current: Key::default(),
            filter: Filter::All,
            hidden: vec![false; 2],
            undo_visibility: None,
            order: vec![0, 1],
            priority: false,
            undo_order: None,
            pins: [None; GLOBALS],
            route: None,
            reference: None,
            log: Vec::new(),
            works: vec![Work::default(); 2 * SCENES.len()],
            seed,
        }
    }

    pub fn connected(seed: u64) -> Self {
        Self {
            ids: IDS.map(String::from).into(),
            names: vec!["Lucy".into(), "Shorekeeper".into()],
            installed: true,
            available: vec![[false; SCENES.len()]; 2],
            ..Self::new(seed)
        }
    }

    #[cfg(not(feature = "desktop"))]
    pub fn synthetic(count: usize) -> Self {
        assert!(matches!(count, 5 | 10 | 20));
        let names: Vec<_> = (1..=count).map(|i| format!("Demo {i:02}")).collect();
        Self {
            ids: names.clone(),
            names,
            available: vec![[true; SCENES.len()]; count],
            hidden: vec![false; count],
            order: (0..count).collect(),
            works: vec![Work::default(); count * SCENES.len()],
            ..Self::new(18)
        }
    }

    // A scan can insert a new provider before an existing draft.
    pub fn reindex(&mut self, ids: Vec<String>, names: Vec<String>) {
        self.names = names;
        if self.ids == ids {
            return;
        }
        let new_index = |old: usize| ids.iter().position(|id| id == &self.ids[old]);
        let mut works = vec![Work::default(); ids.len() * SCENES.len()];
        for (old, chunk) in self.works.chunks_exact(SCENES.len()).enumerate() {
            if let Some(i) = new_index(old) {
                works[i * SCENES.len()..(i + 1) * SCENES.len()].copy_from_slice(chunk);
            }
        }
        self.log.retain_mut(|(key, _, _)| {
            let Some(owner) = new_index(key.owner) else { return false };
            key.owner = owner;
            true
        });
        self.current.owner = new_index(self.current.owner).unwrap_or(0);
        if let Source::Pack(i) = self.source {
            self.source = new_index(i).map_or(Source::Global(None), Source::Pack);
        }
        self.works = works;
        self.ids = ids;
        self.reference = None;
        self.undo_order = None;
        self.undo_visibility = None;
    }

    pub fn eligible(&self, owner: usize, scene: usize) -> bool {
        if self.disk_routes.is_some() {
            return self.available[owner][scene]
                && !self.hidden[owner]
                && !self.preview_only(Key { owner, scene });
        }
        self.available[owner][scene]
            && !self.hidden[owner]
            && !(self.installed && owner == 0 && matches!(scene, 7 | 8))
    }

    pub fn preview_only(&self, key: Key) -> bool {
        if let Some(routes) = &self.disk_routes {
            return (key.scene < GLOBALS || key.loading()) && !routes.contains(&key);
        }
        self.installed && key.owner == 0 && (SCENES[key.scene].0 == "GB"
            || (SCENES[key.scene].0 == "A99" && self.direct_sizes[key.scene].is_some()))
    }

    pub fn work(&self, key: Key) -> Work {
        self.works[key.index()]
    }
    pub fn comparison_art(&self, reference: Reference) -> (Key, Draft) {
        let key = self.current;
        match reference {
            Reference::Saved => (key, self.work(key).saved),
            Reference::Look(look) => (key, Draft { look, ..self.work(key).draft }),
            Reference::Other(owner) => {
                let other = Key { owner, ..key };
                (other, self.work(other).draft)
            }
        }
    }
    pub fn edit(&mut self) -> &mut Work {
        &mut self.works[self.current.index()]
    }

    pub fn effective(&self, scene: usize) -> Option<usize> {
        if scene >= GLOBALS { return None; }
        if let Some(routes) = &self.disk_routes {
            return routes.iter().find(|k| k.scene == scene && !self.hidden[k.owner]
                && self.available[k.owner][scene]).map(|k| k.owner);
        }
        let ids = &self.ids;
        let owner = crate::assignment::provider(
            self.seed,
            SCENES[scene].0,
            self.priority,
            self.pins[scene].map(|i| ids[i].as_str()),
            self.order.iter().map(|&i| ids[i].as_str()),
            |id| {
                ids.iter()
                    .enumerate()
                    .any(|(i, name)| name == id && self.eligible(i, scene))
            },
        )?;
        ids.iter().position(|name| name == owner)
    }

    pub fn visibility(&mut self, next: impl Into<Vec<bool>>) {
        let next = next.into();
        if self.hidden != next {
            self.undo_visibility = Some(std::mem::replace(&mut self.hidden, next));
            self.reference = None;
        }
    }

    pub fn reorder(&mut self, from: usize, to: usize) {
        if from == to || from >= self.order.len() || to >= self.order.len() {
            return;
        }
        self.undo_order = Some((self.order.clone(), self.priority));
        let owner = self.order.remove(from);
        self.order.insert(to, owner);
        if self.disk_routes.is_none() {
            self.priority = true;
        }
    }

    pub fn restore_order(&mut self) {
        if let Some((order, priority)) = self.undo_order.take() {
            self.order = order;
            self.priority = priority;
        }
    }

    pub fn restore_visibility(&mut self) {
        if let Some(hidden) = self.undo_visibility.take() {
            self.hidden = hidden;
            self.reference = None;
        }
    }

    pub fn rows(&self, source: Source) -> Vec<Key> {
        if source == Source::Rotation
            && let Some(routes) = &self.disk_routes
        {
            return routes
                .iter()
                .copied()
                .filter(|k| k.loading() && self.available[k.owner][k.scene] && !self.hidden[k.owner])
                .collect();
        }
        let mut rows = Vec::new();
        for scene in 0..SCENES.len() {
            match source {
                Source::Pack(owner) if !self.hidden[owner] && self.available[owner][scene] => {
                    rows.push(Key { owner, scene })
                }
                Source::Global(one) if scene < GLOBALS && one.is_none_or(|i| i == scene) => {
                    // Keep an editable tile even when the native game owns this menu.
                    if let Some(owner) = self.effective(scene).or_else(|| {
                        self.interactive.then(|| self.order.iter().copied()
                            .find(|&i| !self.hidden[i] && self.available[i][scene])).flatten()
                    }) {
                        rows.push(Key { owner, scene });
                    }
                }
                Source::Rotation if SCENES[scene].0.starts_with('H') => {
                    for &owner in &self.order {
                        if self.eligible(owner, scene) {
                            rows.push(Key { owner, scene });
                        }
                    }
                }
                _ => {}
            }
        }
        rows
    }

    pub fn filtered(&self) -> Vec<Key> {
        let mut rows = self.rows(self.source);
        if self.filter != Filter::All {
            rows.retain(|&key| match self.filter {
                Filter::All => true,
                Filter::Active => !self.preview_only(key),
                Filter::Menus => !key.loading() && !key.panel(),
                Filter::Loading => key.loading(),
                Filter::Favorites => self.work(key).favorite,
                Filter::Edited => self.work(key).dirty(),
                Filter::Panels => key.panel(),
                Filter::Disabled => false,
            });
        }
        rows
    }

    pub fn select_tile(&mut self, key: Key) -> Option<usize> {
        let index = self.filtered().iter().position(|&k| k == key)?;
        self.current = key;
        self.reference = None;
        Some(index)
    }

    pub fn open(&mut self, source: Source) -> bool {
        let rows = self.rows(source);
        let Some(&first) = rows.first() else {
            return false;
        };
        self.source = source;
        self.filter = Filter::All;
        self.reference = None;
        self.current = rows
            .iter()
            .copied()
            .find(|&k| k == self.current)
            .or_else(|| rows.iter().copied().find(|k| k.scene == self.current.scene))
            .unwrap_or(first);
        true
    }

    pub fn review(&self, restore: bool) -> Option<Review> {
        if self.read_only_art() { return None; }
        let expected = self.work(self.current);
        let allowed = if restore {
            expected.previous.is_some()
        } else {
            expected.dirty()
        };
        (allowed && self.filtered().contains(&self.current)).then_some(Review {
            key: self.current,
            restore,
            expected,
        })
    }

    pub fn confirm(&mut self, review: Review) -> bool {
        if self.current != review.key
            || self.work(review.key) != review.expected
            || !self.filtered().contains(&review.key)
        {
            return false;
        }
        let work = self.edit();
        let next = if review.restore {
            let Some(previous) = work.previous else {
                return false;
            };
            previous
        } else {
            work.draft
        };
        work.previous = Some(work.saved);
        work.saved = next;
        work.draft = next;
        self.reference = None;
        self.log.insert(0, (review.key, review.restore, next));
        self.log.truncate(50);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_reindexes_four_providers_without_transferring_session_work() {
        let mut s = Session::connected(1);
        let ids = ["azazel.a", "azazel.b", "azazel.c", "azazel.d"].map(String::from).to_vec();
        s.reindex(ids.clone(), ids);
        s.order = (0..4).collect();
        s.available = vec![[true; SCENES.len()]; 4];
        s.hidden = vec![false; 4];
        let third = Key { owner: 2, scene: 0 };
        let fourth = Key { owner: 3, scene: 9 };
        s.disk_routes = Some(vec![third, fourth]);
        assert_eq!(s.effective(0), Some(2));
        s.reorder(3, 0);
        assert_eq!(s.order, [3, 0, 1, 2]);
        s.visibility([false, false, true, false]);
        assert_eq!(s.effective(0), None);
        assert_eq!(s.rows(Source::Rotation), [fourth]);
        s.restore_visibility();
        assert!(s.open(Source::Pack(2)));
        s.edit().favorite = true;
        let ids = vec![s.ids[2].clone()];
        s.reindex(ids, vec!["Third".into()]);
        assert_eq!(s.current.owner, 0);
        assert_eq!(s.source, Source::Pack(0));
        assert!(s.work(s.current).favorite);
    }

    #[test]
    fn core_uses_disk_routes_without_reassigning_hidden_providers() {
        let mut s = Session::connected(1);
        s.available = vec![[true; SCENES.len()]; 2];
        let guide = Key { owner: 1, scene: 8 };
        let lucy = Key { owner: 0, scene: 15 };
        let shore = Key { owner: 1, scene: 9 };
        s.disk_routes = Some(vec![guide, lucy, shore]);
        s.reorder(0, 1);
        assert!(!s.priority, "Core ordering must not change the legacy assignment mode");
        s.pins[8] = Some(0);
        assert_eq!(s.effective(8), Some(1));
        assert_eq!(s.effective(0), None);
        assert_eq!(s.rows(Source::Rotation), [lucy, shore]);
        assert!(s.rows(Source::Pack(0)).contains(&Key { owner: 0, scene: 8 }));
        s.hidden[1] = true;
        assert_eq!(s.effective(8), None);
        assert_eq!(s.rows(Source::Rotation), [lucy]);
        assert_eq!(s.pins[8], Some(0));
    }

    #[test]
    fn panel_route_uses_personal_sources_without_layer_edits() {
        let mut s = Session::connected(1);
        s.panel_route = true;
        for scene in 17..SCENES.len() {
            s.current.scene = scene;
            assert!(!s.direct_view());
            assert!(s.read_only_art());
            s.edit().draft.look = 1;
            assert!(s.review(false).is_none());
            assert_eq!(s.effective(scene), None);
        }
    }

    #[test]
    fn direct_terminal_is_assignable_but_not_layer_editable() {
        let mut s = Session::connected(1);
        s.available = vec![[true; SCENES.len()]; 2];
        s.direct_sizes[0] = Some((3200, 1080));
        for owner in 0..2 {
            s.current = Key { owner, scene: 0 };
            assert!(s.eligible(owner, 0));
            assert!(!s.can_move());
            s.edit().draft.look = 1;
            assert!(s.review(false).is_none());
        }
        s.current.scene = 2;
        assert_eq!(s.can_move(), INTERNAL);
        s.current.scene = 0;
        s.direct_sizes[0] = None;
        assert_eq!(s.can_move(), INTERNAL);
        for scene in [5, 7] {
            s.direct_sizes[scene] = Some((1920, 1080));
            s.current = Key { owner: 0, scene };
            assert!(!s.can_move());
            assert_eq!(s.eligible(0, scene), scene == 5);
            assert_eq!(s.preview_only(s.current), scene == 7);
            assert!(s.eligible(1, scene));
        }
        let scene = SCENES.iter().position(|s| s.0 == "FOR").unwrap();
        s.direct_sizes[scene] = Some((3024, 912));
        assert_eq!(s.effective(scene), None);
        for owner in 0..2 {
            s.current = Key { owner, scene };
            assert!(s.rows(Source::Pack(owner)).contains(&s.current));
            assert!(!s.rows(Source::Global(None)).contains(&s.current));
            assert!(!s.can_move());
            assert!(s.review(false).is_none());
        }
    }

    #[test]
    fn installed_routes_never_borrow_demo_or_reserved_providers() {
        let mut s = Session::connected(42);
        assert!(s.rows(Source::Global(None)).is_empty());
        assert!(!s.open(Source::Pack(0)));
        s.available = vec![[true; SCENES.len()]; 2];
        s.priority = true;
        s.pins.fill(Some(0));
        assert_eq!(s.rows(Source::Global(None)).len(), 9);
        assert_eq!(s.effective(7), Some(1));
        assert_eq!(s.effective(8), Some(1));
        let guide = Key { owner: 0, scene: 8 };
        assert!(s.rows(Source::Pack(0)).contains(&guide));
        assert!(!s.rows(Source::Global(None)).contains(&guide));
        s.filter = Filter::Active;
        assert!(!s.filtered().contains(&guide));
        assert_eq!(s.rows(Source::Rotation).len(), 14);
        s.visibility([false, true]);
        assert_eq!(s.rows(Source::Global(None)).len(), 7);
        assert_eq!(s.effective(8), None);
        s.open(Source::Pack(0));
        s.filter = Filter::Panels;
        assert_eq!(s.filtered().len(), 4);
        assert!(s.filtered().iter().all(|k| !k.movable()));
        s.filter = Filter::Loading;
        assert_eq!(s.filtered().len(), 7);
        assert!(s.filtered().iter().all(|k| k.matches("Lucy", &s.names)));
    }

    #[test]
    fn pins_pause_and_resume_without_changing_order_or_mix() {
        let mut s = Session::new(5);
        let mix = s.rows(Source::Global(None));
        s.reorder(1, 0);
        s.pins[1] = Some(0);
        assert_eq!(s.effective(1), Some(0));
        s.visibility([true, false]);
        assert_eq!(s.effective(1), Some(1));
        assert!(!s.open(Source::Pack(0)));
        s.visibility([false; 2]);
        assert_eq!(s.undo_visibility, Some(vec![true, false]));
        assert_eq!(s.effective(1), Some(0));
        assert_eq!(s.order, [1, 0]);
        s.priority = false;
        s.pins = [None; GLOBALS];
        assert_eq!(s.rows(Source::Global(None)), mix);
        s.visibility([true; 2]);
        assert!(s.rows(Source::Rotation).is_empty());
        assert!(!s.open(Source::Global(None)));
    }

    #[test]
    fn visibility_and_order_undo_are_independent_of_pins_and_drafts() {
        let mut s = Session::new(19);
        s.pins[2] = Some(1);
        s.edit().draft.look = 1;
        s.visibility([true, false]);
        s.reorder(0, 1);
        s.visibility([false, false]);
        s.restore_visibility();
        assert_eq!(s.hidden, [true, false]);
        assert_eq!(s.order, [1, 0]);
        assert!(s.priority);
        s.restore_order();
        assert_eq!(s.order, [0, 1]);
        assert!(!s.priority);
        assert_eq!(s.pins[2], Some(1));
        assert_eq!(s.work(Key::default()).draft.look, 1);
        assert!(!s.open(Source::Pack(0)));
    }

    #[test]
    fn scoped_route_and_search_keep_identity_when_switching_sources() {
        let mut s = Session::new(11);
        s.pins[2] = Some(1);
        assert!(s.open(Source::Global(Some(2))));
        let pinned = Key { owner: 1, scene: 2 };
        assert_eq!(s.filtered(), vec![pinned]);
        s.edit().draft.look = 2;
        assert!(s.open(Source::Global(None)));
        assert_eq!(s.current, pinned);
        assert!(s.open(Source::Pack(0)));
        assert_eq!(s.current, Key { owner: 0, scene: 2 });
        assert!(s.current.matches("  dBb ", &s.names));
        assert!(!s.current.matches("demo b", &s.names));
        assert_eq!(s.effective(2), Some(1));
        s.filter = Filter::Edited;
        assert!(s.filtered().is_empty());
        assert!(s.open(Source::Pack(1)));
        assert_eq!(s.current, pinned);
        assert_eq!(s.work(pinned).draft.look, 2);
        s.filter = Filter::Disabled;
        assert!(s.review(false).is_none());
    }

    #[test]
    fn rotation_separates_equal_ids_and_rejects_stale_confirmations() {
        let mut s = Session::new(4);
        assert!(s.open(Source::Rotation));
        let rows = s.filtered();
        assert_eq!(rows.len(), 6);
        assert_eq!(rows[0].scene, rows[1].scene);
        s.edit().draft.adjust(-800, 600, 230);
        s.edit().favorite = true;
        let save = s.review(false).unwrap();
        s.current = rows[1];
        assert!(s.has_drafts(), "Closing must also detect an off-screen draft");
        assert!(!s.confirm(save));
        assert_eq!(s.work(rows[1]), Work::default());
        s.filter = Filter::Favorites;
        assert_eq!(s.filtered(), vec![rows[0]]);
        s.current = rows[0];
        assert!(s.confirm(save));
        assert!(!s.has_drafts());
        assert_eq!(
            s.work(rows[0]).saved,
            Draft {
                x: -650,
                y: 180,
                scale: 160,
                look: 0
            }
        );
        assert!(!s.confirm(save));
        for _ in 0..51 {
            let restore = s.review(true).unwrap();
            assert!(s.confirm(restore));
        }
        assert_eq!(s.log.len(), 50);
        assert_eq!(s.work(rows[0]).draft, Draft::default());
    }
}
