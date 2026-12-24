#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

extern crate gpui_kit as gpui;
mod adaptive_ui;
#[path = "studio_ui\\candidate.rs"]
mod candidate;
mod collection_ui;
mod connected53;
#[cfg(feature = "connected")]
mod team_lab_ui;
#[path = "studio_ui\\web53.rs"]
mod frame53;
mod library_ui;
mod pad;
mod studio_ui;
use azazel_canvas::i18n::{self, text as tr};
use azazel_canvas::library;
use azazel_canvas::library::assignment;
use gpui::component::{button::*, *};
use gpui::prelude::FluentBuilder;
use gpui::*;
use std::{io, path::PathBuf, sync::Arc};
use studio_ui::Section;

const LEGACY_EDITING: bool = cfg!(all(feature = "authoring", not(feature = "connected")));

struct Editor {
    scrolls: std::collections::BTreeMap<&'static str, ScrollHandle>,
    adaptive: adaptive_ui::Workspace,
    project_root: PathBuf,
    echo_focus: FocusHandle,
    busy: bool,
    active_pad: Option<usize>,
    manager: library_ui::Manager,
}

fn main() -> std::process::ExitCode {
    #[cfg(not(feature = "connected"))]
    if std::env::args_os().nth(1).is_some_and(|a| a == "--diagnose") {
        let args: Vec<_> = std::env::args_os().skip(2).collect();
        let [root] = args.as_slice() else { return std::process::ExitCode::from(2) };
        let report = library::diagnose(std::path::Path::new(root));
        if serde_json::to_writer_pretty(io::stdout().lock(), &report).is_err() {
            return std::process::ExitCode::FAILURE;
        }
        return std::process::ExitCode::from(if report["status"] == "consistent" { 0 } else { 1 });
    }
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            #[cfg(all(windows, not(debug_assertions)))]
            {
                #[link(name = "user32")]
                unsafe extern "system" {
                    fn MessageBoxW(
                        owner: *mut std::ffi::c_void,
                        text: *const u16,
                        caption: *const u16,
                        flags: u32,
                    ) -> i32;
                }
                let message: Vec<_> = format!(
                    "{}\n\n{error}\0",
                    tr(
                        "Azazel Canvas could not start.",
                        "No se pudo iniciar Azazel Canvas."
                    )
                )
                .encode_utf16()
                .collect();
                let title: Vec<_> = "Azazel Canvas\0".encode_utf16().collect();
                // Both NUL-terminated buffers remain live for the duration of this synchronous call.
                unsafe {
                    MessageBoxW(std::ptr::null_mut(), message.as_ptr(), title.as_ptr(), 0x10);
                }
            }
            #[cfg(any(not(windows), debug_assertions))]
            eprintln!("Azazel Canvas could not start: {error}");
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> io::Result<()> {
    let args = std::env::args_os().skip(1).collect::<Vec<_>>();
    #[cfg(feature = "connected")]
    if args.first().is_some_and(|arg| arg == "--dev") {
        let options = args[1..].iter().map(|arg| arg.to_str().map(str::to_owned)
            .ok_or_else(|| io::Error::other("Invalid Unicode"))).collect::<io::Result<Vec<_>>>()?;
        return team_lab_ui::run(library::team_lab::parse(&options).map_err(io::Error::other)?);
    }
    #[cfg(feature = "preview")]
    if args.first().is_some_and(|arg| arg == "--web53") {
        if args[1..].iter().any(|arg| {
            arg != "--es" && arg != "--compact" && arg != "--controller" && arg != "--demo-settings"
        }) {
            return Err(io::Error::other(
                "Usage: AzazelCanvas --web53 [--compact] [--es] [--controller] [--demo-settings]",
            ));
        }
        let width = if args.iter().any(|arg| arg == "--compact") {
            572
        } else {
            1122
        };
        let mut host = candidate::Host::default();
        if args.iter().any(|arg| arg == "--controller") {
            host.poll = Some(pad::candidate_frames);
        }
        if args.iter().any(|arg| arg == "--demo-settings") {
            host.preferences = Some(candidate::Preferences::load(
                library::preview_preferences::load()?,
                library::preview_preferences::save,
            )?);
        }
        return candidate::run(
            width,
            args.iter().any(|arg| arg == "--es"),
            "Azazel Canvas · Demo A / B",
            host,
        );
    }
    let (compact, initial) = match args.as_slice() {
        [] => (false, None),
        [flag] if flag == "--compact" => (true, None),
        #[cfg(not(feature = "connected"))]
        [flag] if flag == "--library" => (false, None),
        #[cfg(feature = "connected")]
        [flag, folder] if flag == "--connected" => {
            (false, Some(PathBuf::from(folder)))
        }
        #[cfg(not(feature = "connected"))]
        [flag, folder] if flag == "--mods" => (false, Some(PathBuf::from(folder))),
        _ => {
            return Err(io::Error::other(
                if cfg!(feature = "connected") {
                    "Usage: AzazelCanvas [--compact | --connected <WWMI\\Mods>]"
                } else {
                    "Usage: AzazelCanvas [--compact | --library | --mods <WWMI\\Mods>]"
                },
            ));
        }
    };
    let app_data = PathBuf::from(
        std::env::var_os("LOCALAPPDATA")
            .ok_or_else(|| io::Error::other("LOCALAPPDATA is unavailable"))?,
    );
    let data = app_data.join(if cfg!(feature = "connected") {
        "AzazelCanvas-Connected"
    } else {
        "AzazelCanvas"
    });
    #[cfg(feature = "connected")]
    if let Some(root) = &initial {
        return connected53::run(root.clone(), data, false, true);
    }
    let language = i18n::load_language(&data);
    i18n::set_spanish(
        matches!(language, Ok(Some(true)))
            || (cfg!(feature = "connected") && matches!(language, Ok(None))),
    );
    #[cfg(not(feature = "connected"))]
    {
        let root = if args.first().is_some_and(|a| a == "--library") {
            None
        } else if let Some(path) = &initial {
            Some(path.clone())
        } else {
            library::core_folder(&data)?
        };
        if let Some(root) = root {
            return connected53::run(root, data, compact, language?.unwrap_or(false));
        }
    }
    let folder = data.join("projects").join("starter");
    let startup_error = std::rc::Rc::new(std::cell::RefCell::new(None));
    let window_error = startup_error.clone();
    gpui::application()
        .with_assets(gpui::assets::Assets)
        .run(move |cx| {
            gpui::init(cx);
            gpui::component::set_locale(if i18n::spanish() { "es" } else { "en" });
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            cx.intercept_keystrokes(|event, w, cx| {
                if event.keystroke.key == "escape" && cx.stop_active_drag(w) {
                    cx.stop_propagation();
                }
            })
            .detach();
            let options = WindowOptions {
                titlebar: Some(TitlebarOptions {
                    title: Some(
                        if cfg!(feature = "connected") {
                            "Azazel Canvas - Conectado"
                        } else {
                            "Azazel Canvas"
                        }
                        .into(),
                    ),
                    ..Default::default()
                }),
                window_bounds: Some(WindowBounds::centered(
                    None,
                    size(px(if compact { 572. } else { 1120. }), px(800.)),
                    cx,
                )),
                window_min_size: Some(size(px(400.), px(340.))),
                ..Default::default()
            };
            let opening = gpui::open_window(options, cx, move |window, cx| {
                Theme::change(ThemeMode::Dark, Some(window), cx);
                let editor = cx.new(|cx| {
                    if !cfg!(feature = "connected") {
                        pad::listen(window, cx);
                    }
                    let manager = library_ui::Manager::new(data, language, window, cx);
                    Editor {
                        scrolls: Default::default(),
                        adaptive: Default::default(),
                        project_root: folder,
                        echo_focus: cx.focus_handle(),
                        busy: false,
                        active_pad: None,
                        manager,
                    }
                });
                editor.update(cx, |e, cx| e.start_manager(initial, window, cx));
                editor
            });
            cx.spawn(async move |cx| {
                if let Err(error) = opening.await {
                    *window_error.borrow_mut() = Some(io::Error::other(azazel_canvas::ui_format!(
                        "Cannot open the editor window: {error:#}",
                        "No se puede abrir la ventana del editor: {error:#}"
                    )));
                    cx.update(|cx| cx.quit());
                }
            })
            .detach();
        });
    startup_error.borrow_mut().take().map_or(Ok(()), Err)
}
