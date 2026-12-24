#![cfg_attr(windows, windows_subsystem = "windows")]

extern crate gpui_kit as gpui;
#[path = "library\\assignment.rs"]
mod assignment;
#[path = "studio_ui\\candidate.rs"]
#[allow(dead_code)]
mod candidate;
#[path = "studio_ui\\web53.rs"]
mod frame53;
#[allow(dead_code)]
mod studio_ui;

fn main() -> std::process::ExitCode {
    let mut spanish = false;
    let mut width = 1122;
    for arg in std::env::args_os().skip(1) {
        if arg == "--es" {
            spanish = true;
        } else if arg == "--compact" {
            width = 572;
        } else if arg != "--web53" {
            return std::process::ExitCode::FAILURE;
        }
    }
    match candidate::run(
        width,
        spanish,
        "Azazel Canvas - Preview 5.3.6 · Demo A / B",
        candidate::Host {
            synthetic: true,
            ..Default::default()
        },
    ) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            std::process::ExitCode::FAILURE
        }
    }
}
