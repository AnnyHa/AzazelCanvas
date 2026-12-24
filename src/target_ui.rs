use super::*;
use azazel_canvas::terminal;

pub(super) struct TargetState {
    folder: PathBuf,
    library: Vec<Work>,
    selected: Option<Artwork>,
    draft: Project,
    saved: Option<Project>,
    status: String,
    last_export: Option<PathBuf>,
    compare: bool,
}
impl TargetState {
    fn open(folder: PathBuf, target: &'static str) -> io::Result<Self> {
        let saved = load(&folder)?;
        let portrait = target == azazel_canvas::PORTRAIT;
        let draft = saved
            .clone()
            .unwrap_or_else(|| Project::single_target(target));
        if !draft.is_single(target) {
            return Err(io::Error::other(azazel_canvas::i18n::text(
                "Unrecognized destination state; not overwritten",
                "Estado de destino desconocido. No se sobrescribió.",
            )));
        }
        let mut library = Vec::new();
        let mut status = String::new();
        for item in &draft.local {
            match item.read(&folder).and_then(|(bytes, w, h)| {
                Ok((
                    if portrait {
                        framing::portrait_preview(&bytes)?
                    } else {
                        framing::preview(&bytes)?
                    },
                    w,
                    h,
                ))
            }) {
                Ok((png, w, h)) => library.push(Work {
                    art: item.art(),
                    title: item.title.clone(),
                    image: Arc::new(Image::from_bytes(ImageFormat::Png, png)),
                    dimensions: Some((w, h)),
                }),
                Err(err) => status.push_str(&format!("{}: {err}. ", item.title)),
            }
        }
        Ok(Self {
            folder,
            library,
            selected: draft.order(target).first().cloned(),
            draft,
            saved,
            status,
            last_export: None,
            compare: false,
        })
    }
    pub fn pending(&self) -> bool {
        self.saved.as_ref() != Some(&self.draft)
            && (!(self.draft.is_terminal()
                || self.draft.is_single(azazel_canvas::PORTRAIT)
                || self.draft.is_single(azazel_canvas::TEAM_BACKGROUND))
                || !self.draft.local.is_empty())
    }
}
impl Editor {
    pub fn target(&self) -> &'static str {
        self.active_target
    }
    pub fn single(&self) -> bool {
        self.active_target != TARGET
    }
    pub fn portrait(&self) -> bool {
        self.active_target == azazel_canvas::PORTRAIT
    }
    pub fn destination_buttons(&self, cx: &mut Context<Self>) -> Div {
        let mut row = studio_ui::toolbar();
        for (id, label) in [
            (
                TARGET,
                azazel_canvas::i18n::text("Loading H02", "Carga H02"),
            ),
            (terminal::TARGET, "Terminal T01"),
            (
                azazel_canvas::TEAM_BACKGROUND,
                azazel_canvas::i18n::text("Team 2D · Background E01", "Equipo 2D · Fondo E01"),
            ),
            (
                azazel_canvas::PORTRAIT,
                azazel_canvas::i18n::text(
                    "Team 2D · Shorekeeper P01",
                    "Equipo 2D · Shorekeeper P01",
                ),
            ),
        ] {
            let active = id == self.active_target;
            let pending = if active {
                self.dirty()
            } else {
                self.others.get(id).is_some_and(|s| s.pending())
            };
            row = row.child(
                studio_ui::segment(
                    id,
                    if pending {
                        azazel_canvas::ui_format!("{label} · unsaved", "{label} · sin guardar")
                    } else {
                        label.to_owned()
                    },
                    active,
                    cx,
                )
                .disabled(self.busy)
                .on_click(cx.listener(move |e, _, _, cx| {
                    if active {
                        e.switcher = false;
                        cx.notify();
                    } else {
                        e.switch_target(id, cx);
                    }
                })),
            );
        }
        row
    }
    pub fn switch_target(&mut self, target: &'static str, cx: &mut Context<Self>) {
        if self.busy || target == self.active_target {
            return;
        }
        let mut other = match self.others.remove(target) {
            Some(t) => t,
            None => match TargetState::open(self.project_root.join(target), target) {
                Ok(t) => t,
                Err(err) => {
                    self.status = azazel_canvas::ui_format!(
                        "Cannot open {target}: {err}",
                        "No se puede abrir {target}: {err}"
                    );
                    cx.notify();
                    return;
                }
            },
        };
        macro_rules! swap{($($f:ident),*)=>{$(std::mem::swap(&mut self.$f,&mut other.$f);)*}}
        swap!(
            folder,
            library,
            selected,
            draft,
            saved,
            status,
            last_export,
            compare
        );
        self.others.insert(self.active_target, other);
        self.active_target = target;
        self.switcher = false;
        self.frame_tools = false;
        self.frame_drag = None;
        cx.notify();
    }
}
