use crate::{Artwork, Project, TARGET};

pub fn differences(
    previous: Option<&Project>,
    draft: &Project,
    title: impl Fn(&Artwork) -> String,
) -> Vec<String> {
    let target = if draft.is_single(crate::PORTRAIT) {
        crate::PORTRAIT
    } else if draft.is_single(crate::TEAM_BACKGROUND) {
        crate::TEAM_BACKGROUND
    } else if draft.is_terminal() {
        crate::terminal::TARGET
    } else {
        TARGET
    };
    let order = draft.order(target);
    let mut changes = Vec::new();
    if let Some(previous) = previous {
        let before = previous.order(target);
        for (i, art) in before.iter().enumerate() {
            if !order.contains(art) {
                changes.push(crate::ui_format!(
                    "Remove {} from position {}",
                    "Quitar {} de la posición {}",
                    title(art),
                    i + 1
                ));
            }
        }
        for (i, art) in order.iter().enumerate() {
            if !before.contains(art) {
                changes.push(crate::ui_format!(
                    "Add {} at position {}",
                    "Agregar {} en la posición {}",
                    title(art),
                    i + 1
                ));
            }
        }

        // Compare only survivors so insertions and removals never count as moves.
        let mut retained: Vec<_> = before.iter().filter(|art| order.contains(art)).collect();
        for (i, art) in order.iter().filter(|art| before.contains(art)).enumerate() {
            if art != retained[i] {
                let offset = retained[i..].iter().position(|&a| a == art).unwrap();
                changes.push(crate::ui_format!(
                    "Move {} before {}",
                    "Mover {} antes de {}",
                    title(art),
                    title(retained[i])
                ));
                retained[i..=i + offset].rotate_right(1);
            }
        }
    } else if order.is_empty() {
        changes.push(
            crate::i18n::text(
                "Create project with no backgrounds",
                "Crear proyecto sin fondos",
            )
            .into(),
        );
    } else {
        let names = order.iter().map(&title).collect::<Vec<_>>().join(" / ");
        changes.push(crate::ui_format!(
            "Initial order: {names}",
            "Orden inicial: {names}"
        ));
    }

    for item in &draft.local {
        let old = previous.and_then(|p| p.local.iter().find(|work| work.hash == item.hash));
        if old.is_none() && !order.contains(&item.art()) {
            changes.push(crate::ui_format!(
                "Add PNG to library only: {}",
                "Agregar PNG solo a la biblioteca: {}",
                item.title
            ));
        }
        let before = old.map(|work| work.frame).unwrap_or_default();
        let mut axes = Vec::new();
        for (label, from, to) in [
            ("Horizontal", before.x, item.frame.x),
            ("Vertical", before.y, item.frame.y),
            (
                crate::i18n::text("Zoom", "Ampliación"),
                before.zoom,
                item.frame.zoom,
            ),
        ] {
            if from != to {
                axes.push(crate::ui_format!(
                    "{label}: {from}% to {to}%",
                    "{label}: de {from} % a {to} %"
                ));
            }
        }
        if !axes.is_empty() {
            changes.push(format!("{} / {}", item.title, axes.join(", ")));
        }
    }
    changes
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::framing::{Frame, LocalWork};

    fn project(names: &[&str]) -> Project {
        Project::from_order(
            names
                .iter()
                .map(|&name| Artwork {
                    pack_id: "test".into(),
                    asset_id: name.into(),
                    pack_version: "1".into(),
                })
                .collect(),
        )
        .unwrap()
    }

    fn name(art: &Artwork) -> String {
        art.asset_id.clone()
    }

    fn local() -> LocalWork {
        LocalWork {
            hash: "a".repeat(64),
            title: "Dawn".into(),
            frame: Frame::default(),
        }
    }

    #[test]
    fn appended_png_only_names_the_seventh_background() {
        let saved = project(&["A", "B", "C", "D", "E", "F"]);
        let mut draft = saved.clone();
        draft.add_local(local());
        assert_eq!(
            differences(Some(&saved), &draft, |art| {
                assert_eq!(art, &local().art());
                "Dawn".into()
            }),
            ["Add Dawn at position 7"]
        );
    }

    #[test]
    fn removal_and_insertion_only_report_moves_between_survivors() {
        let saved = project(&["A", "B", "C", "D"]);
        let draft = project(&["X", "C", "B", "D"]);
        assert_eq!(
            differences(Some(&saved), &draft, name),
            [
                "Remove A from position 1",
                "Add X at position 1",
                "Move C before B"
            ]
        );
        assert_eq!(
            differences(Some(&saved), &project(&["B", "C", "D"]), name),
            ["Remove A from position 1"]
        );
    }

    #[test]
    fn excluded_import_and_changed_frame_axes_are_visible() {
        let empty = project(&[]);
        let mut saved = empty.clone();
        saved.add_local(local());
        saved.remove(&local().art());
        assert_eq!(
            differences(Some(&empty), &saved, name),
            ["Add PNG to library only: Dawn"]
        );
        saved.local[0].frame.x = 40;
        let mut draft = saved.clone();
        draft.local[0].frame.x = 65;
        draft.local[0].frame.zoom = 150;
        assert_eq!(
            differences(Some(&saved), &draft, name),
            ["Dawn / Horizontal: 40% to 65%, Zoom: 100% to 150%"]
        );
        assert!(differences(Some(&draft), &draft, name).is_empty());
    }
}
