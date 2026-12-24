use super::*;
use image::{Rgba, RgbaImage};
use std::time::Instant;

// A headless walk of the same image preparation and eviction paths. No App or renderer.
pub(crate) fn cache_report(count: usize) -> serde_json::Value {
    let mut session = Session::synthetic(count);
    let globals = session.rows(Source::Global(None));
    let slides = session.rows(Source::Rotation);
    assert_eq!(globals.len(), GLOBALS);
    assert_eq!(slides.len(), count * 7);
    let mut hidden = session.hidden.clone();
    hidden[0] = true;
    session.visibility(hidden);
    assert_eq!(session.rows(Source::Rotation).len(), slides.len() - 7);
    session.restore_visibility();
    assert_eq!(session.rows(Source::Rotation), slides);
    let mut full = BTreeMap::new();
    let mut tiles = BTreeMap::new();
    let mut hits = 0;
    let mut promotions = 0;
    let mut peak = 0;
    let bytes = |l: &Layers| {
        std::iter::once(&l.base)
            .chain(l.subject.iter())
            .map(|image| image.as_bytes(0).unwrap().len())
            .sum::<usize>()
    };
    let start = Instant::now();
    for (i, &key) in slides.iter().enumerate() {
        let request = |key, full| Request { key, look: 0, full };
        let mut wanted = vec![
            request(key, true),
            request(slides[(i + 1) % slides.len()], true),
        ];
        wanted.extend(slides.iter().skip(i).take(9).map(|&k| request(k, false)));
        for &r in &wanted {
            if full.contains_key(&r.id()) || (!r.full && tiles.contains_key(&r.id())) {
                hits += 1;
                continue;
            }
            let make_tile = !tiles.contains_key(&r.id());
            if !make_tile {
                promotions += 1;
            }
            let raw = (
                RgbaImage::from_pixel(1280, 360, Rgba([r.key.owner as u8, 80, 120, 255])),
                Some(RgbaImage::from_pixel(
                    640,
                    360,
                    Rgba([r.key.scene as u8, 120, 210, 128]),
                )),
                None,
            );
            let (large, tile) = prepare(raw, r, None, make_tile);
            if let Some(l) = large {
                insert_bounded(&mut full, r, l, &wanted, true);
            }
            if let Some(t) = tile {
                insert_bounded(&mut tiles, r, t, &wanted, false);
            }
        }
        assert!(full.len() <= FULL_LIMIT && tiles.len() <= TILE_LIMIT);
        let current = &full[&request(key, true).id()];
        assert_eq!(
            &current.base.as_bytes(0).unwrap()[..4],
            &[120, 80, key.owner as u8, 255]
        );
        assert_eq!(
            &current.subject.as_ref().unwrap().as_bytes(0).unwrap()[..4],
            &[210, 120, key.scene as u8, 128]
        );
        peak = peak.max(
            full.values()
                .chain(tiles.values())
                .map(bytes)
                .sum::<usize>(),
        );
    }
    serde_json::json!({
        "synthetic": true, "collections": count, "scenes": session.names.len() * SCENES.len(),
        "slides": slides.len(), "hits": hits, "reused_tiles": promotions,
        "full": full.len(), "tiles": tiles.len(), "peak_cached_pixel_bytes": peak,
        "walk_ms": start.elapsed().as_millis()
    })
}
