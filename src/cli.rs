use azazel_canvas::library::{
    Preferences,
    pair::{self, MENUS, Mode},
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, env, io, path::PathBuf, process::ExitCode};

const VERSION: &str = "5.3.16";
const HELP: &str = "azazel help | version | capabilities | status | inventory | plan | apply | restore | dev\n\
azazel dev help [--es]: Team 2D P01 preview only, no game input.\n\
status, inventory, plan, apply and restore require --mods <absolute WWMI\\Mods>.\n\
Azazel Core supports status and inventory only. Owners and loading describe disk configuration.\n\
plan and apply: --mode standard|live --all lucy|shorekeeper [--set T01=lucy ...].\n\
Instead of --all, specify each of the seven menus with --set. No implicit owners.\n\
apply and restore are previews unless --confirm <plan_id> is supplied. A matching ID opens a local confirmation dialog. Only Yes writes rules.\n\
All responses are JSON. No automated inputs or game-state access.";

fn capabilities() -> Value {
    let keys = pair::bindings()
        .map(|(id, key)| (id, format!("Ctrl+Shift+F{key}")))
        .collect::<BTreeMap<_, _>>();
    json!({"modes":["standard","live","restore"],"menus":MENUS,"owners":["lucy","shorekeeper"],
        "read_only_profiles":["azazel-core-v1"],
        "manual_keys":keys,"initial_reload":"F10","game_verified":false,"external_transport":false,
        "terminal_profiles":["classic","direct-3200x1080-v1","menus-direct-v1","forte-direct-v1","echo-direct-v1","panel-route-v1","combined-route-v1"],"terminal_dds_editable":false,
        "runtime_state":false,"live_framing":false,"requires_gui_confirmation":true,
        "dev":{"team_p01":true,"resolution":[1920,1080],"reference_resolution":[1920,1080],"manual_only":true,"default_enabled":false,
            "viewport_source":"user","v2":{"language":"en","min_width":960,"min_height":540,"aspect_range":["1:2","4:1"],"full_range_verified":false}},
        "reserved":{"A99":"shorekeeper","GB":"shorekeeper"},"unchanged":["personal","P01","loading","DDS"]})
}

fn owner(value: &str) -> Result<String, String> {
    match value {
        "lucy" | "shorekeeper" => Ok(format!("azazel.{value}")),
        _ => Err(format!("Unknown provider: {value}")),
    }
}

struct Request {
    command: String,
    mods: PathBuf,
    mode: Mode,
    overrides: BTreeMap<String, String>,
    confirm: Option<String>,
}

fn parse(args: Vec<String>) -> Result<Request, String> {
    let mut args = args.into_iter();
    let command = args.next().ok_or("Missing command")?;
    let writing = matches!(command.as_str(), "apply" | "restore");
    let choosing = matches!(command.as_str(), "apply" | "plan");
    if !choosing && !writing && !matches!(command.as_str(), "status" | "inventory") {
        return Err("Unknown command".into());
    }
    let mut mods = None;
    let mut mode = None;
    let mut all = None;
    let mut confirm = None;
    let mut overrides = BTreeMap::new();
    while let Some(flag) = args.next() {
        let value = args
            .next()
            .ok_or_else(|| format!("Missing value for {flag}"))?;
        match flag.as_str() {
            "--mods" if mods.is_none() => mods = Some(PathBuf::from(value)),
            "--mode" if choosing && mode.is_none() => {
                mode = Some(match value.as_str() {
                    "live" => Mode::Live,
                    "standard" => Mode::Standard,
                    _ => return Err("Expected standard or live".into()),
                })
            }
            "--all" if choosing && all.is_none() => all = Some(owner(&value)?),
            "--set" if choosing => {
                let (key, name) = value.split_once('=').ok_or("Expected MENU=provider")?;
                if !MENUS.contains(&key)
                    || overrides.insert(key.to_string(), owner(name)?).is_some()
                {
                    return Err(format!("Unsupported or repeated menu: {key}"));
                }
            }
            "--confirm"
                if writing
                    && confirm.is_none()
                    && value.len() == 64
                    && value.bytes().all(|c| c.is_ascii_hexdigit()) =>
            {
                confirm = Some(value)
            }
            _ => return Err(format!("Invalid or repeated option: {flag}")),
        }
    }
    let mods = mods.ok_or("Missing --mods")?;
    if !mods.is_absolute()
        || mods.to_str().is_none_or(|s| s.starts_with(r"\\"))
        || mods
            .components()
            .any(|part| matches!(part, std::path::Component::ParentDir))
    {
        return Err("Expected a local absolute Mods path without traversal".into());
    }
    if choosing {
        for key in MENUS {
            if !overrides.contains_key(key) {
                overrides.insert(
                    key.into(),
                    all.clone()
                        .ok_or("Specify --all or all seven assignments")?,
                );
            }
        }
    }
    let mode = if command == "restore" {
        Mode::Restore
    } else {
        mode.unwrap_or(Mode::Standard)
    };
    Ok(Request {
        command,
        mods,
        mode,
        overrides,
        confirm,
    })
}

fn confirm(plan: &pair::Review) -> io::Result<bool> {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn MessageBoxW(
            owner: *mut std::ffi::c_void,
            text: *const u16,
            title: *const u16,
            flags: u32,
        ) -> i32;
    }
    let title: Vec<_> = format!("Azazel Canvas · {:?} · Confirmar cambios\0", plan.mode)
        .encode_utf16()
        .collect();
    let text:Vec<_>=format!("{}\n\n¿Escribir las reglas indicadas? No pulses F10 hasta completar la verificación. No se envían teclas al juego.\0",plan.summary).encode_utf16().collect();
    // Yes/No with No as default. No console flag bypasses this local decision.
    match unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            0x04 | 0x30 | 0x100,
        )
    } {
        6 => Ok(true),
        7 => Ok(false),
        _ => Err(io::Error::last_os_error()),
    }
}

type Failure = (&'static str, String);
fn run() -> Result<Value, Failure> {
    let mut args = env::args_os()
        .skip(1)
        .map(|a| {
            a.into_string()
                .map_err(|_| ("usage", "Invalid Unicode".into()))
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    if let Some(i) = args.iter().position(|s| s == "--json") {
        args.remove(i);
    }
    if args.first().is_some_and(|s| s == "dev") {
        return azazel_canvas::library::team_lab::cli(&args[1..]).map_err(|e| ("dev",e));
    }
    if args.len() <= 1 {
        match args.first().map(String::as_str).unwrap_or("help") {
            "help" | "--help" | "-h" => {
                return Ok(json!({"help":HELP,"capabilities":capabilities()}));
            }
            "version" | "--version" | "-V" => {
                return Ok(json!({"version":VERSION,"package":env!("CARGO_PKG_VERSION")}));
            }
            "capabilities" => return Ok(capabilities()),
            _ => {}
        }
    }
    let request = parse(args).map_err(|e| ("usage", e))?;
    if matches!(request.command.as_str(), "status" | "inventory") {
        return pair::inventory_document(&request.mods).map_err(|e| ("inventory", e.to_string()));
    }
    let data = PathBuf::from(
        env::var_os("LOCALAPPDATA").ok_or(("profile", "LOCALAPPDATA unavailable".into()))?,
    )
    .join("AzazelCanvas-Connected");
    let prefs = Preferences {
        folder: Some(request.mods),
        overrides: request.overrides,
        ..Default::default()
    };
    let plan =
        pair::review(&data, &prefs, 0, request.mode).map_err(|e| ("review", e.to_string()))?;
    let mut doc = plan.document().map_err(|e| ("review", e.to_string()))?;
    doc["written"] = false.into();
    doc["capabilities"] = capabilities();
    if let Some(id) = request.confirm {
        if doc["plan_id"] != id.to_ascii_uppercase() {
            return Err(("plan_mismatch", "Plan changed. Review again.".into()));
        }
        if !confirm(&plan).map_err(|e| ("confirmation", e.to_string()))? {
            return Err(("cancelled", "No files changed.".into()));
        }
        pair::commit(&data, &prefs, 0, &plan)
            .map_err(|e| ("commit", format!("Do not reload. {e}")))?;
        doc["written"] = true.into();
        doc["reload_required"] = true.into();
    }
    Ok(doc)
}

fn main() -> ExitCode {
    let (response, code) = match run() {
        Ok(result) => (
            json!({"schema":1,"version":VERSION,"ok":true,"result":result}),
            0,
        ),
        Err((code, message)) => (
            json!({"schema":1,"version":VERSION,"ok":false,"error":{"code":code,"message":message}}),
            match code {
                "usage" => 2,
                "plan_mismatch" => 4,
                "cancelled" => 5,
                "commit" => 6,
                _ => 3,
            },
        ),
    };
    println!("{response}");
    ExitCode::from(code)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn request(line: &str) -> Result<Request, String> {
        parse(line.split_whitespace().map(str::to_owned).collect())
    }

    #[test]
    fn applying_without_a_fingerprint_only_builds_a_preview() {
        let r = request(r"apply --mods C:\WWMI\Mods --mode live --set E01=lucy --all shorekeeper")
            .unwrap();
        assert_eq!(r.mode, Mode::Live);
        assert_eq!(r.overrides.len(), 7);
        assert_eq!(r.overrides["E01"], "azazel.lucy");
        assert_eq!(r.overrides["INV"], "azazel.shorekeeper");
        assert!(r.confirm.is_none());
        assert!(
            request(r"restore --mods C:\WWMI\Mods")
                .unwrap()
                .confirm
                .is_none()
        );
    }

    #[test]
    fn unknown_or_ambiguous_input_cannot_reach_review() {
        for bad in [
            "--all lucy --all shorekeeper",
            "--all lucy --set GB=lucy",
            "--set P01=lucy",
            "--set H06=lucy",
            "--set T01=lucy",
            "--all unknown",
            "--all lucy --confirm 123",
            "--all lucy --set E01=lucy --set E01=shorekeeper",
            "--all lucy --command anything",
            "--all lucy --mode live --mode standard",
        ] {
            assert!(request(&format!(r"apply --mods C:\WWMI\Mods {bad}")).is_err());
        }
    }
}
