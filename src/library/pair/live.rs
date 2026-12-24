use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    Standard,
    Live,
    Restore,
}

const MASTER: &str = "63FF0368A44AA1FE18C5845A89EA5BAC03C4A1C5FFCE7B8D072441323B5DF387";
const MARK: &str = "; Azazel Canvas Live v1\n";
const KEYS: [u8; 7] = [1, 2, 3, 4, 7, 8, 9];
// The verified predicates alternate polarity. Both packs read the very same variable.
const LUCY_ON_ONE: [bool; 7] = [false, true, true, false, false, true, false];

pub fn bindings() -> impl Iterator<Item = (&'static str, u8)> {
    MENUS.into_iter().zip(KEYS)
}

pub fn guide() -> &'static str {
    tr(
        "Press F10 once after verification. In the game use Ctrl + Shift without Alt to toggle one screen. F10 resets all seven to their startup values. Canvas cannot observe the active choice.",
        "Pulsa F10 una vez tras verificar. En el juego usa Ctrl + Mayús sin Alt para alternar una pantalla. F10 restablece los siete valores iniciales. Canvas no puede leer la selección activa.",
    )
}

fn symbol(index: usize) -> String {
    format!(
        r"$\Azazel_lucy\canvas_{}",
        MENUS[index].to_ascii_lowercase()
    )
}

pub(super) fn gates(original: &[u8], slots: &[usize]) -> io::Result<Vec<u8>> {
    let mut split = std::str::from_utf8(original)
        .map_err(|_| conflict())?
        .split("z214");
    let mut out = split.next().ok_or_else(conflict)?.to_owned();
    for &i in slots {
        out.push_str(&symbol(i));
        out.push_str(split.next().ok_or_else(conflict)?);
    }
    if split.next().is_some() {
        return Err(conflict());
    }
    Ok(out.into_bytes())
}

pub(super) fn normalize(input: &[u8], slots: &[usize]) -> io::Result<Option<Vec<u8>>> {
    let mut s = std::str::from_utf8(input)
        .map_err(|_| conflict())?
        .to_owned();
    if !s.contains(r"$\Azazel_lucy\canvas_") {
        return Ok(None);
    }
    for i in 0..MENUS.len() {
        s = s.replace(&symbol(i), "z214");
    }
    if gates(s.as_bytes(), slots)? != input {
        return Err(conflict());
    }
    Ok(Some(s.into_bytes()))
}

pub(super) fn master(original: &[u8], owners: Choices) -> io::Result<Vec<u8>> {
    let text = std::str::from_utf8(original).map_err(|_| conflict())?;
    let (start, rest) = text.split_once("[Constants]\n").ok_or_else(conflict)?;
    let mut out = format!("{start}[Constants]\n{MARK}");
    let mut keys = String::new();
    for (i, (menu, key)) in bindings().enumerate() {
        let initial = u8::from(owners[i].ok_or_else(conflict)? == LUCY_ON_ONE[i]);
        let var = format!("$canvas_{}", menu.to_ascii_lowercase());
        out.push_str(&format!("global {var} = {initial}\n"));
        keys.push_str(&format!("\n[KeyCanvas{menu}]\nkey = ctrl shift no_alt VK_F{key}\ntype = cycle\nsmart = true\n{var} = 0, 1\n"));
    }
    out.push_str(rest);
    out.push_str(&keys);
    Ok(out.into_bytes())
}

pub(super) fn parse_master(input: &[u8]) -> io::Result<(Vec<u8>, Option<Choices>)> {
    if hash(input) == MASTER {
        return Ok((input.to_vec(), None));
    }
    let text = std::str::from_utf8(input).map_err(|_| conflict())?;
    let (start, mut rest) = text.split_once(MARK).ok_or_else(conflict)?;
    let mut owners = [None; 7];
    for (i, id) in MENUS.iter().enumerate() {
        let (line, tail) = rest.split_once('\n').ok_or_else(conflict)?;
        let bit = match line.strip_prefix(&format!("global $canvas_{} = ", id.to_ascii_lowercase()))
        {
            Some("0") => false,
            Some("1") => true,
            _ => return Err(conflict()),
        };
        owners[i] = Some(bit == LUCY_ON_ONE[i]);
        rest = tail;
    }
    let (body, _) = rest.split_once("\n[KeyCanvasT01]\n").ok_or_else(conflict)?;
    let original = format!("{start}{body}").into_bytes();
    if hash(&original) != MASTER || master(&original, owners)? != input {
        return Err(conflict());
    }
    Ok((original, Some(owners)))
}

fn overlaps(value: &str) -> bool {
    let upper = value.to_ascii_uppercase();
    let parts: Vec<_> = upper.split_whitespace().collect();
    if parts.iter().any(|s| {
        matches!(
            *s,
            "NO_MODIFIERS" | "NO_CTRL" | "NO_CONTROL" | "NO_SHIFT" | "ALT" | "VK_MENU" | "MENU"
        )
    }) {
        return false;
    }
    parts.iter().any(|s| {
        let key = s.strip_prefix("VK_").unwrap_or(s);
        let f = key
            .strip_prefix('F')
            .and_then(|n| n.parse::<u8>().ok())
            .or_else(|| {
                key.strip_prefix("0X")
                    .and_then(|n| u8::from_str_radix(n, 16).ok())?
                    .checked_sub(0x6f)
            });
        f.is_some_and(|n| KEYS.contains(&n))
    })
}

pub(super) fn check_loader(root: &Path) -> io::Result<String> {
    let text = ini(&root.parent().ok_or_else(conflict)?.join("d3dx.ini"))?;
    let mut foreground = Vec::new();
    let mut reload = Vec::new();
    for line in text.lines() {
        let Some((key, value)) = line.split(';').next().unwrap_or("").split_once('=') else {
            continue;
        };
        match key.trim().to_ascii_lowercase().as_str() {
            "check_foreground_window" => foreground.push(value.trim()),
            "reload_config" => reload.push(value.trim().to_ascii_uppercase()),
            _ => {}
        }
        if overlaps(value) {
            return Err(io::Error::other(crate::ui_format!(
                "Live key conflict: {line}",
                "Conflicto de tecla Live: {line}"
            )));
        }
    }
    if foreground != ["1"]
        || reload.len() != 1
        || !matches!(
            reload[0].as_str(),
            "NO_MODIFIERS VK_F10" | "NO_MODIFIERS F10"
        )
    {
        return Err(io::Error::other(tr(
            "Live requires foreground-only input and unmodified F10.",
            "Live requiere entrada solo en primer plano y F10 sin modificadores.",
        )));
    }
    Ok(hash(text.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_startup_split_and_its_inverse_have_one_owner_per_gate() {
        let groups = [
            ("!= 1)", "== 1)"),
            ("== 1)", "!= 1)"),
            ("== 1)", "!= 1)"),
            ("!= 1)", "== 1)"),
            ("!= 1)", "== 1)"),
            ("== 1)", "!= 1)"),
            ("!= 1)", "== 1)"),
        ];
        for mask in 0..128 {
            let owners = std::array::from_fn(|i| Some(mask & (1 << i) != 0));
            let body =
                String::from_utf8(master(b"[Constants]\nx214 = 1\n", owners).unwrap()).unwrap();
            for (i, (menu, key)) in bindings().enumerate() {
                let name = format!("$canvas_{}", menu.to_ascii_lowercase());
                let start = body
                    .lines()
                    .find_map(|line| line.strip_prefix(&format!("global {name} = ")))
                    .unwrap();
                assert!(body.contains(&format!(
                    "key = ctrl shift no_alt VK_F{key}\ntype = cycle\nsmart = true\n{name} = 0, 1\n"
                )));
                for flip in [false, true] {
                    let bit = if (start == "1") ^ flip { "1" } else { "0" };
                    for left in [true, false] {
                        let (a, b) = groups[i];
                        let gate = if left {
                            format!("(y214 != 1 || z214 {a}")
                        } else {
                            format!("(x214 != 1 || z214 {b}")
                        };
                        let live =
                            String::from_utf8(gates(gate.as_bytes(), &[i]).unwrap()).unwrap();
                        let resolved = live.replace(&symbol(i), bit);
                        let (_, active) =
                            transform(resolved.as_bytes(), &[i], left, [None; 7]).unwrap();
                        assert_eq!(active[i], Some((owners[i].unwrap() ^ flip) == left));
                    }
                }
            }
        }
    }
    #[test]
    fn rejects_aliases_but_not_excluded_modifiers() {
        for key in ["F1", "VK_F4", "ctrl SHIFT f9", "0x76", "no_alt VK_F8"] {
            assert!(overlaps(key));
        }
        for key in [
            "NO_MODIFIERS VK_F1",
            "no_ctrl F9",
            "ctrl no_shift f9",
            "alt F4",
            "F10",
            "VK_F12",
        ] {
            assert!(!overlaps(key));
        }
    }
    #[test]
    fn refuses_a_swapped_or_partial_live_predicate() {
        let raw = b"z214 == 1 || z214 != 1";
        let live = gates(raw, &[1, 2]).unwrap();
        assert_eq!(normalize(&live, &[1, 2]).unwrap().unwrap(), raw);
        assert!(normalize(&live, &[2, 1]).is_err());
        assert!(normalize(&live, &[1]).is_err());
    }
}
