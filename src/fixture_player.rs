use crate::practice::Art;
#[derive(Default)]
pub struct Player {
    pub loading: bool,
    pub pos: usize,
    pub hide_bar: bool,
    pub hide_text: bool,
    pub ultra: bool,
    pub phase: u8,
}
impl Player {
    pub fn tick(&mut self, playable: bool) -> bool {
        if self.loading && playable {
            self.phase = (self.phase + 1) % 3;
            true
        } else {
            let changed = self.phase != 0;
            self.phase = 0;
            changed
        }
    }
    pub fn enter(&mut self) {
        self.loading = true;
        self.pos = 0;
        self.phase = 0;
    }
    pub fn leave(&mut self) {
        self.loading = false;
        self.hide_bar = false;
        self.hide_text = false;
        self.phase = 0;
        self.pos = 0;
    }
    pub fn art(&self, order: &[Art]) -> Option<Art> {
        if self.loading {
            order.get(self.pos).copied()
        } else {
            None
        }
    }
    pub fn step(&mut self, order: &[Art], delta: isize) {
        if self.loading && order.len() > 1 {
            self.pos = (self.pos as isize + delta).rem_euclid(order.len() as isize) as usize;
            self.phase = 0;
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn loading_controls_do_not_escape_or_capture_single_image() {
        let mut p = Player::default();
        let list = [Art::Mist, Art::Copper];
        p.step(&list, 1);
        assert_eq!(p.art(&list), None);
        p.enter();
        p.step(&list, -1);
        assert_eq!(p.art(&list), Some(Art::Copper));
        p.step(&list, 1);
        assert_eq!(p.art(&list), Some(Art::Mist));
        p.hide_bar = true;
        p.leave();
        assert!(!p.hide_bar);
        p.enter();
        p.step(&list[..1], 1);
        assert_eq!(p.pos, 0);
    }
}
