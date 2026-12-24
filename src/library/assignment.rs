use std::hash::{DefaultHasher, Hash, Hasher};

/// Resolve one screen without changing its pin, including when the pin is suspended.
pub fn provider<'a>(
    session: u64,
    screen: &str,
    priority: bool,
    pin: Option<&'a str>,
    order: impl Iterator<Item = &'a str>,
    eligible: impl Fn(&str) -> bool,
) -> Option<&'a str> {
    if let Some(id) = pin.filter(|id| eligible(id)) {
        return Some(id);
    }
    let mut candidates = order.filter(|id| eligible(id));
    if priority {
        return candidates.next();
    }
    candidates.max_by_key(|id| {
        let mut hash = DefaultHasher::new();
        (session, screen, id).hash(&mut hash);
        hash.finish()
    })
}
