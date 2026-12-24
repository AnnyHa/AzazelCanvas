use super::*;
use serde_json::json;

type Rect = [f32; 4];
const CASES: usize = 40;
const TOLERANCE: f32 = 1.1;

#[derive(Clone, Default)]
pub struct Measurements(Rc<Cell<[Option<Rect>; 5]>>);

impl Measurements {
    pub fn record(&self, section: Section, children: &[Bounds<Pixels>]) {
        let mut cells = self.0.get();
        cells[section as usize] = match children {
            [b] => Some(rect(*b)),
            _ => None,
        };
        self.0.set(cells);
    }
}

fn rect(b: Bounds<Pixels>) -> Rect {
    [
        b.origin.x.into(),
        b.origin.y.into(),
        b.size.width.into(),
        b.size.height.into(),
    ]
}

pub struct Run {
    pub case: usize,
    width: u32,
    success: Rc<Cell<bool>>,
    baseline: Option<[Rect; 5]>,
}
impl Run {
    pub fn new(width: u32, success: Rc<Cell<bool>>) -> Self {
        Self {
            case: 0,
            width,
            success,
            baseline: None,
        }
    }
}

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= TOLERANCE
}

impl Story {
    pub fn advance(&mut self, measured: Measurements, w: &mut Window, cx: &mut Context<Self>) {
        let run = self.audit.as_mut().expect("audit mode");
        let width = f32::from(w.viewport_size().width);
        let height = f32::from(w.viewport_size().height);
        let offset = f32::from(self.scroll.offset().y);
        let scroll = rect(self.scroll.bounds());
        let cells = measured.0.get();
        let mut errors = Vec::new();
        if !near(width, run.width as f32) {
            errors.push("viewport width differs from request");
        }
        if cells.iter().any(Option::is_none) {
            errors.push("missing tab measurement");
        }
        let tabs = cells.map(|v| v.unwrap_or_default());
        // Freeze the RC4 contract independently of the shared implementation.
        let cols = if width >= 608. { 5 } else { 3 };
        let cell_width = (width - 32. - 4. * (cols - 1) as f32) / cols as f32;
        for (i, tab) in tabs.iter().enumerate() {
            let expected = [
                16. + (i % cols) as f32 * (cell_width + 4.),
                16. + (i / cols) as f32 * 40.,
                cell_width,
                36.,
            ];
            if !tab.iter().zip(expected).all(|(&a, b)| near(a, b)) {
                errors.push("tab size or position changed");
            }
        }
        if let Some(reference) = run.baseline {
            if !tabs
                .iter()
                .flatten()
                .zip(reference.iter().flatten())
                .all(|(&a, &b)| near(a, b))
            {
                errors.push("header moved between sections, languages, loading or scroll states");
            }
        } else {
            run.baseline = Some(tabs);
        }
        let top = if cols == 5 { 56. } else { 96. };
        if !near(scroll[0], 0.)
            || !near(scroll[1], top)
            || !near(scroll[2], width)
            || !near(scroll[3], height - top)
        {
            errors.push("scroll viewport moved or overlaps the header");
        }
        if run.case >= 20 && offset >= -1. {
            errors.push("scroll state was not reached");
        }
        if run.case < 20 && !near(offset, 0.) {
            errors.push("unexpected initial scroll");
        }
        if self.section != ui::SECTIONS[run.case % 5]
            || self.busy != (run.case / 5 % 2 == 1)
            || self.spanish != (run.case / 10 % 2 == 1)
        {
            errors.push("unexpected story state");
        }
        println!(
            "{}",
            json!({"case":run.case,"viewport":[width,height],"scale":w.scale_factor(),
            "section":format!("{:?}",self.section),"language":if self.spanish{"es"}else{"en"},
            "loading":self.busy,"scroll_y":offset,"tabs":tabs,"body":scroll,"errors":errors})
        );
        if !errors.is_empty() {
            cx.quit();
            return;
        }
        run.case += 1;
        if run.case == CASES {
            run.success.set(true);
            cx.quit();
            return;
        }
        self.section = ui::SECTIONS[run.case % 5];
        self.busy = run.case / 5 % 2 == 1;
        self.spanish = run.case / 10 % 2 == 1;
        if run.case >= 20 {
            self.scroll.set_offset(point(px(0.), px(-80.)));
        }
        cx.notify();
    }
}
