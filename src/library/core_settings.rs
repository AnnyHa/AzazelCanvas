//! The order here is the Canvas.ini ABI, not the viewer's tile order.
pub const MENUS: [&str; 9] = [
    "T01", "E01", "DBB", "SYN", "INV", "GB", "ST01", "P31", "A99",
];
pub const PROVIDERS: [&str; 2] = ["azazel.shorekeeper", "azazel.lucy"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub version: u8,
    pub transparency: i32,
    pub enabled: i32,
    pub brightness: i32,
    pub contrast: i32,
    pub layers: i32,
    pub priority: i32,
    pub rotation: i32,
    pub autoplay: i32,
    pub start: i32,
    pub menus: [i32; 9],
}

impl Settings {
    pub fn count(self) -> i32 {
        if self.rotation == 0 { 14 } else { 7 }
    }

    pub fn valid(self) -> bool {
        matches!((self.version, self.transparency), (2, 0) | (3, 0..=100))
            && (0..=1).contains(&self.enabled)
            && (0..=2).contains(&self.autoplay)
            && (self.autoplay != 2 || self.start == 0)
            && (0..=3).contains(&self.priority)
            && [self.brightness, self.contrast]
                .iter()
                .all(|n| (50..=150).contains(n))
            && [self.layers, self.rotation]
                .iter()
                .all(|n| (0..=2).contains(n))
            && (0..self.count()).contains(&self.start)
            && self.menus.iter().all(|n| (-1..=2).contains(n))
    }

    pub fn encode(self) -> String {
        let mut text = format!(
            "namespace = AzazelProfile\n; Azazel Canvas settings v{}\n[Constants]\n",
            self.version
        );
        for (key, value) in [
            ("enabled", self.enabled),
            ("brightness", self.brightness),
            ("contrast", self.contrast),
            ("layers", self.layers),
            ("priority", self.priority),
            ("rotation", self.rotation),
            ("autoplay", self.autoplay),
            ("start", self.start),
        ]
        .into_iter()
        .chain(MENUS.into_iter().zip(self.menus))
        .chain((self.version == 3).then_some(("transparency", self.transparency)))
        {
            text.push_str(&format!("global ${} = {value}\n", key.to_ascii_lowercase()));
        }
        text
    }

    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let mut values = std::str::from_utf8(bytes)
            .ok()?
            .lines()
            .skip(3)
            .map(|line| line.split_once(" = ")?.1.parse::<i32>().ok());
        let version =
            if bytes.starts_with(b"namespace = AzazelProfile\n; Azazel Canvas settings v3\n") {
                3
            } else {
                2
            };
        let mut s = Self {
            version,
            transparency: 0,
            enabled: values.next()??,
            brightness: values.next()??,
            contrast: values.next()??,
            layers: values.next()??,
            priority: values.next()??,
            rotation: values.next()??,
            autoplay: values.next()??,
            start: values.next()??,
            menus: values
                .by_ref()
                .take(MENUS.len())
                .collect::<Option<Vec<_>>>()?
                .try_into()
                .ok()?,
        };
        if version == 3 {
            s.transparency = values.next()??;
        }
        (s.valid() && s.encode().as_bytes() == bytes).then_some(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_data_only_wire_format_and_filtered_start() {
        let input = b"namespace = AzazelProfile\n; Azazel Canvas settings v2\n[Constants]\nglobal $enabled = 1\nglobal $brightness = 50\nglobal $contrast = 150\nglobal $layers = 2\nglobal $priority = 1\nglobal $rotation = 0\nglobal $autoplay = 0\nglobal $start = 13\nglobal $t01 = 0\nglobal $e01 = -1\nglobal $dbb = 1\nglobal $syn = 2\nglobal $inv = 0\nglobal $gb = 2\nglobal $st01 = 1\nglobal $p31 = -1\nglobal $a99 = 0\n";
        let mut config = Settings::parse(input).unwrap();
        assert_eq!(config.menus[5..], [2, 1, -1, 0]);
        let text = config.encode();
        for invalid in [
            text.replace("settings v2", "settings v1"),
            text.replace("$priority = 1", "$priority = 4"),
            text.replace("$autoplay = 0", "$autoplay = 2"),
            text.replace('\n', "\r\n"),
            text.trim_end().to_string(),
            text.replace("$gb", "$inv"),
            text.replace(" = 0\n", " = +0\n"),
            text.replace(" = 50", " = 49"),
            text.replace(" = 150", " = 151"),
            text.replace(" = -1", " = -2"),
            format!("{text}[Present]\n"),
        ] {
            assert!(Settings::parse(invalid.as_bytes()).is_none());
        }
        config.rotation = 2;
        assert!(!config.valid());
        config.start = 6;
        assert!(config.valid());
        config.start = 7;
        assert!(!config.valid());
        config.start = 0;
        config.priority = 3;
        config.autoplay = 2;
        assert_eq!(Settings::parse(config.encode().as_bytes()), Some(config));
        config.version = 3;
        for n in [-1, 0, 37, 100, 101] {
            config.transparency = n;
            assert_eq!(
                Settings::parse(config.encode().as_bytes()),
                (0..=100).contains(&n).then_some(config)
            );
        }
    }
}
