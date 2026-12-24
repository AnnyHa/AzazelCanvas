//! The two 1.0 packs share a session bit. Only replace its operands, never a draw or resource.
use super::*;
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::{Read, Seek},
    os::windows::fs::OpenOptionsExt,
};
use windows_sys::Win32::Storage::FileSystem::{
    DELETE, FILE_FLAG_OPEN_REPARSE_POINT, FILE_GENERIC_READ, FILE_GENERIC_WRITE,
    FILE_SHARE_DELETE, FILE_SHARE_READ,
};

const LUCY: &str = "azazel.lucy";
pub const MENUS: [&str; 7] = ["T01", "E01", "DBB", "SYN", "INV", "ST01", "P31"];
mod live;
pub use live::{Mode, bindings, guide};
const LEFT: &str = "Azazel-Lucy";
const RIGHT: &str = r"Azazel-Shorekeeper\Modules";
const DIRECT_RULES: [&str; 2] = [
    "EE58B39DF40DBAABB8B0FAF2A9695D8AF444B249390C45AE504CBDCCB7DCD015",
    "7DF28251FB5969591415CACA9BCDF46546E36FC4DA54B4666381CBFAC9BBECEC",
];
const DIRECT_DDS: [&str; 2] = [
    "B8DCC4447C016EA8A70485F39488D0CF4C48ECF22D6CF37286DA9E094F5422A0",
    "AFD9CD1FF8D7E3C354CF37990B4B0AB82A7BD0359882335BE1835D42D9EC941E",
];

const ATLAS_GROUP: usize = 2;
const TEAM_GROUP: usize = 1;
const PODCAST_GROUP: usize = 4;
const ROUTED_ATLAS: [&str; 2] = [
    "804A819667CC803157BC36F627A42218BC416F8D67F57D62BDF474994D74190C",
    "2421B23159D4F4733C84D02BE5369768204C80318449AF721A64F9AC545A743E",
];
const ROUTED_TEAM: [&str; 2] = [
    "7F285ADB8B15BA2A871A23FE377CC4F1E62300F6B30F780DDF245C805F26AA35",
    "6686DC949058ED69C41A9103EF932E75BC7309558511CDF2524FB4E77BAF47E8",
];
const ROUTED_PODCAST: [&str; 2] = [
    "88B41FB37258B8C6416EE0EE61150B311400CB0D846CCDFA9D979BC4D33F03B1",
    "38E244191A5515843CD2D26D6E86314EC794CCB81FB9BF723E5B3587708F2EE7",
];
const COMBINED_PANEL_SHADER: &str =
    "A2FB71DF2BBF072D37F7D158DA2A89A59F9737ADFB91D0C94534572688CB07E2";
const MENU_SHADER: &str = "3610ECB3C892A6EF9D8FCC9308BD426199D91E0E4FB9618A453BD4A3612982C0";
const MENU_SHADERS: [&str; 2] = [
    r"Azazel-Lucy\MenuRoute.hlsl",
    r"Azazel-Shorekeeper\Modules\Azazel-E01-Equipo\MenuRoute.hlsl",
];
const ROUTED_MENUS: [&str; 6] = ["E01", "DBB", "SYN", "GB", "INV", "P31"];
const PANEL_RULES: [&str; 2] = [
    "9A3E321EC82A2B8ED8C6274E7DCE114751361C162D44C809F428699A8DD8B710",
    "BB46C379A650585E6AB99F57CC643FB2113CA81930D76DDE2587D9EBD09A998B",
];
const PANEL_SHADER: &str = "0D8296026CBBCE2FDD329679997BDAA952D4B0B1759352DB0FB983252CA8EA13";
const PANEL_SHADERS: [&str; 2] = [
    r"Azazel-Lucy\PanelRoute.hlsl",
    r"Azazel-Shorekeeper\Modules\Shorekeeper-1.0\PanelRoute.hlsl",
];
pub const PANELS: [&str; 4] = ["O1", "W1", "E3", "C3a"];
const ECHO_RULES: [&str; 2] = [
    "8BD35B2B2A105DD61ED545D3FE481652888F9C523D79E8FF6962360EC3F705B5",
    "C33425D6E44C6ED7816B036FBA25DB644B3DB07715F5E60823EF6FF07C2617CD",
];
const FORTE_RULES: [&str; 2] = [
    "899CB3980050B850E49E71BA8487BD3D8A363912025B96D1C851F62A39B87950",
    "D6EE4CDBBA5ECE5BB48B5DC0624AE95352D0805CACE4911FA5FAB868602C54F2",
];
const STORE: usize = 3;
const STORE_RULES: [&str; 2] = [
    "BE2077B3A2514E7B491A2DDC0E1F6DCABE3B2C6B50D068E5AD7D6BDC2B86DC58",
    "847F0BDA70BD0BEB40F6FC1174E05B39575BCA8115F9B02E0FA6D152D8D391F8",
];
const FOCUS_RULES: [&str; 2] = [
    "46BED2C40389F106C8AA35F1592BAD3C17AEACEDAE9507A6EEA2F48474834535",
    "469DA008FA617C6BDC065680BC708FD0BDD5BE52684EF5FF40BC819DEB4AAE95",
];
const FOCUS_PATHS: [&str; 2] = [
    r"Azazel-Lucy\Focus.ini",
    r"Azazel-Shorekeeper\Modules\Azazel-Focus-16\Focus.ini",
];

struct Direct {
    key: &'static str,
    width: u32,
    height: u32,
    shore: &'static str,
    hashes: [&'static str; 2],
}

const DIRECT: [Direct; 5] = [
    Direct {
        key: "T01",
        width: 3200,
        height: 1080,
        shore: GROUPS[0].shore,
        hashes: DIRECT_DDS,
    },
    Direct {
        key: "ST01",
        width: 1920,
        height: 1080,
        shore: GROUPS[STORE].shore,
        hashes: [
            "44B6B6570A3FD998CFDE96D533FB3CED7B0D0F9487614E48456149C332BF118A",
            "CDCD3C05C89E6A1F02EEAF80327C3537E99EA01ADFA3656812354BC4B7FD61E6",
        ],
    },
    Direct {
        key: "A99",
        width: 1920,
        height: 1080,
        shore: r"Azazel-Focus-16\Focus.ini",
        hashes: [
            "F7383F1CC9F90732E827F0D4A6E1515ACD9606AAB9D1E7D679B1BFCDA5853156",
            "EA07A7EAE9A8EF86E9AA018F4EFE30FAD627479DEB53CBDC6FBCDBF7A02E0724",
        ],
    },
    Direct {
        key: "FOR",
        width: 3024,
        height: 912,
        shore: GROUPS[ATLAS_GROUP].shore,
        hashes: [
            "D4FBB51E7077423F13D13EC2E212E674FDDAD8101A32620E4F09C21B237D73B1",
            "D6BF2B4AAEB3126165194E375DDC24414E01DB7E30C26263694EA89484892A0D",
        ],
    },
    Direct {
        key: "E3",
        width: 2040,
        height: 1440,
        shore: GROUPS[ATLAS_GROUP].shore,
        hashes: [
            "579890B09512AA5679B553E522B6AA73E27A817132AC1F185AA2EF0C84A5A5C1",
            "08692F084E0C36F4A6A71AB68741B7A778031496A6CF57DFD14A51E56B9BBF7B",
        ],
    },
];

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub enum Profile {
    #[serde(rename = "classic")]
    Classic,
    #[serde(rename = "direct-3200x1080-v1")]
    Terminal,
    #[serde(rename = "menus-direct-v1")]
    Menus,
    #[serde(rename = "forte-direct-v1")]
    Forte,
    #[serde(rename = "echo-direct-v1")]
    Echo,
    #[serde(rename = "panel-route-v1")]
    Panels,
    #[serde(rename = "combined-route-v1")]
    Combined,
}

impl Profile {
    pub fn has_panels(self) -> bool {
        matches!(self, Self::Panels | Self::Combined)
    }

    fn panel_shader(self) -> &'static str {
        if self == Self::Combined {
            COMBINED_PANEL_SHADER
        } else {
            PANEL_SHADER
        }
    }

    fn shaders(self) -> impl Iterator<Item = (&'static str, &'static str)> {
        PANEL_SHADERS
            .into_iter()
            .filter(move |_| self.has_panels())
            .map(move |path| (path, self.panel_shader()))
            .chain(
                MENU_SHADERS
                    .into_iter()
                    .filter(move |_| self == Self::Combined)
                    .map(|path| (path, MENU_SHADER)),
            )
    }

    fn screens(self) -> &'static [Direct] {
        match self {
            Self::Classic => &[],
            Self::Terminal => &DIRECT[..1],
            Self::Menus => &DIRECT[..3],
            Self::Forte => &DIRECT[..4],
            Self::Echo | Self::Panels | Self::Combined => &DIRECT,
        }
    }

    pub fn dimensions(self, key: &str) -> Option<(u32, u32)> {
        if self.has_panels() && key == "E3" {
            return None;
        }
        self.screens()
            .iter()
            .find(|d| d.key == key)
            .map(|d| (d.width, d.height))
    }
}

fn panel_sources(root: &Path) -> impl Iterator<Item = (&'static str, PathBuf)> + '_ {
    PANELS.into_iter().flat_map(move |key| {
        [
            (key, root.join(LEFT).join(format!("{key}.dds"))),
            (key, root.join(RIGHT).join(deployment::texture(key))),
        ]
    })
}

fn panel_digests(root: &Path) -> io::Result<Vec<String>> {
    panel_sources(root)
        .map(|(key, path)| {
            let _pin = pin(path.parent().ok_or_else(conflict)?)?;
            let bytes = safe_read(&path, 30_933_140)?;
            artwork::layout(key, &bytes).map_err(|e| at(key, &path, e))?;
            Ok(hash(&bytes))
        })
        .collect()
}

fn direct_paths(root: &Path, screen: &Direct) -> [PathBuf; 2] {
    let name = format!("{}-Direct.dds", screen.key);
    [
        root.join(LEFT).join(&name),
        root.join(RIGHT).join(screen.shore).with_file_name(name),
    ]
}

fn direct_bytes(root: &Path, screen: &Direct, side: usize) -> io::Result<Vec<u8>> {
    let path = &direct_paths(root, screen)[side];
    let _pin = pin(path.parent().ok_or_else(conflict)?)?;
    let size = 148 + screen.width as usize * screen.height as usize * 4;
    let bytes = safe_read(path, size as u64).map_err(|e| at(screen.key, path, e))?;
    if bytes.len() != size
        || &bytes[..4] != b"DDS "
        || &bytes[84..88] != b"DX10"
        || [
            (4, 124u32),
            (12, screen.height),
            (16, screen.width),
            (20, screen.width * 4),
            (28, 1),
            (76, 32),
            (80, 4),
            (128, 91),
            (132, 3),
            (136, 0),
            (140, 1),
        ]
        .into_iter()
        .any(|(i, v)| bytes[i..i + 4] != v.to_le_bytes())
        || hash(&bytes) != screen.hashes[side]
    {
        return Err(at(screen.key, path, conflict()));
    }
    Ok(bytes)
}

fn verify_direct(root: &Path, revision: Profile) -> io::Result<()> {
    for screen in revision.screens() {
        for side in 0..2 {
            direct_bytes(root, screen, side)?;
        }
    }
    Ok(())
}

pub fn direct_preview(
    root: &Path,
    side: usize,
    key: &str,
    revision: Profile,
) -> io::Result<image::RgbaImage> {
    let _guard = validate(root).map_err(io::Error::other)?;
    runtime::require_legacy(root)?;
    let (base, ..) = originals(&inspect(root, &paths())?)?;
    if side >= 2 || profile(&base) != revision || revision.dimensions(key).is_none() {
        return Err(conflict());
    }
    let screen = revision
        .screens()
        .iter()
        .find(|d| d.key == key)
        .ok_or_else(conflict)?;
    let mut bytes = direct_bytes(root, screen, side)?;
    bytes.drain(..148);
    for pixel in bytes.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    let image =
        image::RgbaImage::from_raw(screen.width, screen.height, bytes).ok_or_else(conflict)?;
    Ok(image::imageops::thumbnail(
        &image,
        screen.width.div_ceil(3),
        screen.height.div_ceil(3),
    ))
}

fn normalized_shore_hash(input: &[u8], group: usize) -> io::Result<String> {
    let slots = GROUPS[group].slots;
    let plain = live::normalize(input, slots)?;
    let (base, _) = transform(plain.as_deref().unwrap_or(input), slots, false, [None; 7])?;
    Ok(hash(&base))
}

pub(super) fn panel_shore_rule(input: &[u8]) -> bool {
    normalized_shore_hash(input, ATLAS_GROUP)
        .is_ok_and(|digest| digest == PANEL_RULES[1] || digest == ROUTED_ATLAS[1])
}

pub(super) fn direct_shore_rule(key: &str, input: &[u8]) -> bool {
    let (group, expected) = match key {
        "T01" => (0, DIRECT_RULES[1]),
        "ST01" => (STORE, STORE_RULES[1]),
        "FOR" => (ATLAS_GROUP, FORTE_RULES[1]),
        "E3" => (ATLAS_GROUP, ECHO_RULES[1]),
        "A99" => return hash(input) == FOCUS_RULES[1],
        _ => return false,
    };
    normalized_shore_hash(input, group).is_ok_and(|digest| {
        digest == expected
            || (key == "FOR"
                && [ECHO_RULES[1], PANEL_RULES[1], ROUTED_ATLAS[1]].contains(&digest.as_str()))
    })
}

fn matches_revision(group: usize, digests: [&str; 2], combined: bool) -> bool {
    if combined {
        return digests
            == match group {
                TEAM_GROUP => ROUTED_TEAM,
                ATLAS_GROUP => ROUTED_ATLAS,
                PODCAST_GROUP => ROUTED_PODCAST,
                STORE => STORE_RULES,
                0 => DIRECT_RULES,
                _ => return false,
            };
    }
    supported_pair(group, digests)
}

fn supported_pair(group: usize, digests: [&str; 2]) -> bool {
    digests == GROUPS[group].hashes
        || (group == 0 && digests == DIRECT_RULES)
        || (group == STORE && digests == STORE_RULES)
        || (group == ATLAS_GROUP && [FORTE_RULES, ECHO_RULES, PANEL_RULES].contains(&digests))
}

fn profile(base: &Rules) -> Profile {
    let atlas = hash(&base[ATLAS_GROUP * 2]);
    if atlas == ROUTED_ATLAS[0] {
        Profile::Combined
    } else if atlas == PANEL_RULES[0] {
        Profile::Panels
    } else if atlas == ECHO_RULES[0] {
        Profile::Echo
    } else if atlas == FORTE_RULES[0] {
        Profile::Forte
    } else if hash(&base[STORE * 2]) == STORE_RULES[0] {
        Profile::Menus
    } else if hash(&base[0]) == DIRECT_RULES[0] {
        Profile::Terminal
    } else {
        Profile::Classic
    }
}

fn history_path(data: &Path, root: &Path, direct: Profile) -> PathBuf {
    let id = hash(root.to_string_lossy().as_bytes());
    data.join("pair-backups").join(match direct {
        Profile::Combined => format!("{id}-combined-route-v1"),
        Profile::Panels => format!("{id}-panel-route-v1"),
        Profile::Echo => format!("{id}-echo-direct-v1"),
        Profile::Forte => format!("{id}-forte-direct-v1"),
        Profile::Menus => format!("{id}-menus-direct-v1"),
        Profile::Terminal => format!("{id}-T01-direct-v1"),
        Profile::Classic => id,
    })
}

struct Group {
    lucy: &'static str,
    shore: &'static str,
    slots: &'static [usize],
    hashes: [&'static str; 2],
}

// The team predicate visits Data Bank, Synthesis and Team, in that order, twice.
const GROUPS: [Group; 5] = [
    Group {
        lucy: "Terminal-T01.ini",
        shore: r"Azazel-T01-Terminal\Terminal-T01.ini",
        slots: &[0, 0],
        hashes: [
            "8D93DB084E1DADA778A8E54BBA477D01176BE3039B74768EF25249C02B75DD15",
            "B28C29C930B444066D6EBEA4F2D29F62346031F26575A0A4A6C0057B51172724",
        ],
    },
    Group {
        lucy: "E01.ini",
        shore: r"Azazel-E01-Equipo\E01.ini",
        slots: &[2, 3, 1, 2, 3, 1],
        hashes: [
            "357FBF687D23DBA71EA648CC701B1C3AA99A8DC700B16FD98FFD42FDE3DB9205",
            "EAF3A5325031563CF6186EBA13B1E82A794FEBC02297FDE112309E5F1D3DA98A",
        ],
    },
    Group {
        lucy: "Atlas.ini",
        shore: r"Shorekeeper-1.0\Atlas.ini",
        slots: &[4, 4],
        hashes: [
            "ABA4359165FB85D7AEB3346E82BB46BD78CDCF9524BF12298D6BEF8770B45DA4",
            "19E39A41BED9ABF02BE22670000BACA86755A2F46D80D36D77CE20896A5A6D83",
        ],
    },
    Group {
        lucy: "Store.ini",
        shore: r"Azazel-Store-ST01\Store.ini",
        slots: &[5],
        hashes: [
            "A536D806AC0C50113D70B0307A20CEA8A0FCA82833FBA88D1BAA06723EAFCF8E",
            "81683642844F66CA7A47A102F1114D428854236B2E37B83D92B768D020CDABE3",
        ],
    },
    Group {
        lucy: "Podcast.ini",
        shore: r"Azazel-Podcast-P31\Podcast.ini",
        slots: &[6; 7],
        hashes: [
            "833D10A45E17E72F48AD0CB2ED70652B8B97447657C0C86D98EA9A7A3F7DF1CE",
            "A1ECD5C1F6C15A5359CEA49E016340EE3751CEAE73B049060DD0B55EC2CB353F",
        ],
    },
];

const LUCY_DESCRIPTOR: &str = "5E340036E9FC3FE08D650BB87ACC085E85D4E67AABF6DD8E1BDB7EA94612E563";
const FIXED: &[(&str, &str)] = &[
    (
        r"Azazel-Shorekeeper\Modules\Shorekeeper-1.0\AzazelCollection\catalog.json",
        "C6311046EA8A12629342091578D9D1CE6173B9B44FC9330417BAAD26AB725C62",
    ),
    (r"Azazel-Lucy\azazel.collection.json", LUCY_DESCRIPTOR),
    (
        FOCUS_PATHS[0],
        "E08D4ED79794F425D621963E029D5A9C471A3C71E5414F02B49CA812F8B53734",
    ),
    (
        r"Azazel-Lucy\Portrait.ini",
        "5304E4B6794BF1CEB30E99847E48173A55672F3E8020F8A4B603DA74754862DE",
    ),
    (
        r"Azazel-Lucy\Playlist.ini",
        "DF73731A7600AACD0880011899EAF7D604033DD402A8F9CDBA44027997B036B0",
    ),
    (
        r"Azazel-Lucy\Loading.ini",
        "F3306940E7101AA389F70843485ADFE00A2FA54FA7AC19210DBA721B7B165590",
    ),
    (
        r"Azazel-Lucy\Adaptive.hlsl",
        "1DB1755ADAB6F29558FA434F0AF7AC3C68B304AA6140956E4CA9AE09BDDEA9F5",
    ),
    (
        r"Azazel-Lucy\Vertical.hlsl",
        "A34E7C784CD34DE25402C5265411A5AA18E4153DB81A4168B5841A0D400AD86A",
    ),
    (
        r"Azazel-Lucy\draw_2d_portrait.hlsl",
        "282BBD2F0769460C4A0DF4DF47414D5DC5D494C7FC52B23A427EA5C2577BE7AA",
    ),
    (
        r"Azazel-Shorekeeper\azazel.pack",
        "A86DDDD28E2A87DDAE4A6C33D891201EE98D7793B8D6F34CF35044E600C252A9",
    ),
    (
        r"Azazel-Shorekeeper\Modules\Shorekeeper-1.0\azazel.pack",
        "A86DDDD28E2A87DDAE4A6C33D891201EE98D7793B8D6F34CF35044E600C252A9",
    ),
    (
        FOCUS_PATHS[1],
        "6186CCA54157CE4C4CA1AD76E880220F13693DEC44EFBBEF86FB750FAEE6A05F",
    ),
    (
        r"Azazel-Shorekeeper\Modules\Azazel-Focus-16\Adaptive.hlsl",
        "1DB1755ADAB6F29558FA434F0AF7AC3C68B304AA6140956E4CA9AE09BDDEA9F5",
    ),
    (
        r"Azazel-Shorekeeper\Modules\Shorekeeper-1.0\Vertical.hlsl",
        "7F9544987BBC05568CE2B3A7262F4896418D5D21D9B291B60E7BCE129CB624D6",
    ),
    (
        r"Azazel-Shorekeeper\Modules\Azazel-T01-Terminal\draw_2d_CustomUI.hlsl",
        "729A23C91F29C0F8897D353732AED19C23DF3C990549275CBBAE7511601209B1",
    ),
    (
        r"Azazel-Shorekeeper\Modules\Azazel-GuideButtons\Buttons.ini",
        "3D49C45489C3AACE362077B77A89C57F35BE71A93A16BEDB31266F5F7D1167BD",
    ),
    (
        r"Azazel-Shorekeeper\Modules\Azazel-GuideButtons\Anchors.hlsl",
        "402E6842D3BA3DC990AF9F41765F00A64418B7C3F9DB43AABE20ABD32369BA86",
    ),
    (
        r"Azazel-Shorekeeper\Modules\Azazel-P01-Shorekeeper\P01.ini",
        "22EE88C3284177F7F8D150B8D1BA17652B2644D18C1490A67C223C34AC19232D",
    ),
    (
        r"Azazel-Shorekeeper\Modules\Azazel-P01-Shorekeeper\draw_2d_portrait.hlsl",
        "282BBD2F0769460C4A0DF4DF47414D5DC5D494C7FC52B23A427EA5C2577BE7AA",
    ),
    (
        r"Azazel-Shorekeeper\Modules\WuWaUI-H02-Fondos\Playlist.ini",
        "B78A3923410BD49F3E42C95E301B83B941345F9BD7F86F73F87C909396842048",
    ),
    (
        r"Azazel-Shorekeeper\Modules\WuWaUI-H02-Fondos\DriverState.ini",
        "12219E2579499409A293C70AD8793738A8039D9E7168D4967D5508FCC796C3F7",
    ),
    (
        r"Azazel-Shorekeeper\Modules\WuWaUI-H02-Fondos\LoadingScreenHashes.ini",
        "6E8E7CB99BEE63FE0CAF73FBBFC2CE92B80FAB0241435B885ACBE13D2A1EBA97",
    ),
    (
        r"Azazel-Shorekeeper\Modules\WuWaUI-H02-Fondos\draw_2d_LoadingScreen.hlsl",
        "20450A7639DB83688A214E5551206FFFDA8A2D7B2F2A6ED3AB9658633A1A8443",
    ),
];

fn conflict() -> io::Error {
    io::Error::other(tr(
        "The pair is incomplete, unsupported or changed. Review again.",
        "El par está incompleto, no es compatible o cambió. Revisa de nuevo.",
    ))
}
fn hash(bytes: &[u8]) -> String {
    format!("{:X}", Sha256::digest(bytes))
}

type Choices = [Option<bool>; 7];
type Rules = Vec<Vec<u8>>;

fn paths() -> Vec<PathBuf> {
    GROUPS
        .iter()
        .flat_map(|g| [Path::new(LEFT).join(g.lucy), Path::new(RIGHT).join(g.shore)])
        .chain([PathBuf::from(r"Azazel-Lucy\Azazel.ini")])
        .collect()
}

// Preserve standalone fallback, the comparison operator and every byte outside the session operand.
fn transform(
    input: &[u8],
    slots: &[usize],
    lucy: bool,
    wanted: Choices,
) -> io::Result<(Vec<u8>, Choices)> {
    let prefix = if lucy {
        "(y214 != 1 || "
    } else {
        "(x214 != 1 || "
    };
    let text = std::str::from_utf8(input).map_err(|_| conflict())?;
    let mut pieces = text.split(prefix);
    let mut result = pieces.next().ok_or_else(conflict)?.to_owned();
    let mut current = [None; 7];
    for (n, &i) in slots.iter().enumerate() {
        let part = pieces.next().ok_or_else(conflict)?;
        let (value, tail) = part.split_once(' ').ok_or_else(conflict)?;
        let equal = if tail.starts_with("== 1)") {
            true
        } else if tail.starts_with("!= 1)") {
            false
        } else {
            return Err(conflict());
        };
        let enabled = match value {
            "z214" => None,
            "0" => Some(!equal),
            "1" => Some(equal),
            _ => return Err(conflict()),
        };
        if slots[..n].contains(&i) && current[i] != enabled {
            return Err(conflict());
        }
        current[i] = enabled;
        let replacement = match wanted[i] {
            None => "z214",
            Some(on) if on == equal => "1",
            Some(_) => "0",
        };
        result.push_str(prefix);
        result.push_str(replacement);
        result.push(' ');
        result.push_str(tail);
    }
    if pieces.next().is_some() {
        return Err(conflict());
    }
    Ok((result.into_bytes(), current))
}

fn originals(rules: &Rules) -> io::Result<(Rules, Choices, bool, bool)> {
    let combined =
        normalized_shore_hash(&rules[ATLAS_GROUP * 2 + 1], ATLAS_GROUP)? == ROUTED_ATLAS[1];
    let (master, live_defaults) = live::parse_master(&rules[GROUPS.len() * 2])?;
    let mut base = Vec::new();
    let mut owners = [None; 7];
    let mut incomplete = false;
    for (n, g) in GROUPS.iter().enumerate() {
        let mut sides = [[None; 7]; 2];
        let mut manual = [false; 2];
        for (side, state) in sides.iter_mut().enumerate() {
            let input = &rules[2 * n + side];
            let normalized = live::normalize(input, g.slots)?;
            manual[side] = normalized.is_some();
            let (original, active) = transform(
                normalized.as_deref().unwrap_or(input),
                g.slots,
                side == 0,
                [None; 7],
            )?;
            *state = active;
            base.push(original);
        }
        if !matches_revision(n, [&hash(&base[2 * n]), &hash(&base[2 * n + 1])], combined) {
            return Err(io::Error::other(format!(
                "{} / {}: {}",
                g.lucy,
                g.shore,
                conflict()
            )));
        }
        if manual != [live_defaults.is_some(); 2] {
            incomplete = true;
        }
        for &i in g.slots {
            if manual == [true; 2] {
                owners[i] = live_defaults.ok_or_else(conflict)?[i];
                continue;
            }
            if manual[0] || (manual[1] && sides[0][i] != Some(false)) {
                return Err(conflict());
            }
            owners[i] = match (sides[0][i], sides[1][i]) {
                (None, None) => None,
                (Some(a), Some(b)) if a != b => Some(a),
                (Some(false), _) => {
                    incomplete = true;
                    None
                }
                _ => return Err(conflict()),
            };
        }
    }
    base.push(master);
    let direct_store = hash(&base[STORE * 2]) == STORE_RULES[0];
    if (direct_store && hash(&base[0]) != DIRECT_RULES[0])
        || (profile(&base).dimensions("FOR").is_some() && !direct_store)
    {
        return Err(conflict());
    }
    Ok((base, owners, incomplete, live_defaults.is_some()))
}

fn desired(base: &Rules, owners: Choices, mode: Mode) -> io::Result<Rules> {
    base.iter()
        .enumerate()
        .map(|(i, bytes)| {
            if i == GROUPS.len() * 2 {
                return if mode == Mode::Live {
                    live::master(bytes, owners)
                } else {
                    Ok(bytes.clone())
                };
            }
            if mode == Mode::Live {
                return live::gates(bytes, GROUPS[i / 2].slots);
            }
            let left = i % 2 == 0;
            let want = owners.map(|v| v.map(|lucy| lucy == left));
            Ok(transform(bytes, GROUPS[i / 2].slots, left, want)?.0)
        })
        .collect()
}

fn inspect(root: &Path, files: &[PathBuf]) -> io::Result<Rules> {
    let mut dirs = BTreeSet::new();
    for path in files
        .iter()
        .cloned()
        .chain(FIXED.iter().map(|(p, _)| PathBuf::from(p)))
    {
        for dir in path
            .ancestors()
            .skip(1)
            .filter(|d| !d.as_os_str().is_empty())
        {
            dirs.insert(dir.to_owned());
        }
    }
    for dir in &dirs {
        let location = root.join(dir);
        let _guard = pin(&location)?;
        for item in fs::read_dir(&location)? {
            let item = item?;
            let key = dir.join(item.file_name());
            if item.file_type()?.is_dir() && dirs.contains(&key) {
                continue;
            }
            if !item.file_type()?.is_file() {
                return Err(conflict());
            }
            if key
                .extension()
                .is_some_and(|v| v.eq_ignore_ascii_case("ini"))
                && !files.contains(&key)
                && !FIXED.iter().any(|(p, _)| key == Path::new(p))
            {
                return Err(io::Error::other(format!(
                    "{}: {}",
                    key.display(),
                    conflict()
                )));
            }
        }
    }
    let rules: Rules = files
        .iter()
        .map(|p| {
            let path = root.join(p);
            let _pin = pin(path.parent().ok_or_else(conflict)?)?;
            safe_read(&path, MAX)
        })
        .collect::<io::Result<_>>()?;
    // Gate operands may be in transition. Identify Store independently of those operands.
    let menus = direct_shore_rule("ST01", &rules[STORE * 2 + 1]);
    let atlas = normalized_shore_hash(&rules[ATLAS_GROUP * 2 + 1], ATLAS_GROUP)?;
    let shader_profile = if atlas == ROUTED_ATLAS[1] {
        Profile::Combined
    } else if atlas == PANEL_RULES[1] {
        Profile::Panels
    } else {
        Profile::Classic
    };
    for (key, expected) in FIXED.iter().copied().chain(shader_profile.shaders()) {
        let expected = match FOCUS_PATHS.iter().position(|&p| p == key) {
            Some(side) if menus => FOCUS_RULES[side],
            _ => expected,
        };
        let path = root.join(key);
        let _pin = pin(path.parent().ok_or_else(conflict)?)?;
        if hash(&safe_read(&path, MAX)?) != expected {
            return Err(io::Error::other(format!("{key}: {}", conflict())));
        }
    }
    Ok(rules)
}

fn menu_sources(root: &Path, revision: Profile) -> impl Iterator<Item = (PathBuf, u32, u32)> + '_ {
    MENUS
        .into_iter()
        .flat_map(move |key| {
            [
                (root.join(LEFT).join(format!("{key}.dds")), 3840, 1080),
                (root.join(RIGHT).join(deployment::texture(key)), 3840, 1080),
            ]
        })
        .chain(
            [
                (root.join(RIGHT).join(deployment::texture("GB")), 7680, 2160),
                (
                    root.join(RIGHT).join(r"Azazel-GuideButtons\Nav.dds"),
                    1920,
                    1080,
                ),
                (
                    root.join(RIGHT).join(r"Azazel-GuideButtons\Daily.dds"),
                    1920,
                    1080,
                ),
                (
                    root.join(RIGHT).join(r"Azazel-GuideButtons\Weekly.dds"),
                    1920,
                    1080,
                ),
            ]
            .into_iter()
            .filter(move |_| revision == Profile::Combined),
        )
}

fn textures(root: &Path, direct: Profile) -> io::Result<Vec<String>> {
    let mut digests = Vec::new();
    for (path, width, height) in menu_sources(root, direct) {
        let _pin = pin(path.parent().ok_or_else(conflict)?)?;
        let (mut file, meta) = regular(&path)?;
        let mut header = [0u8; 148];
        file.read_exact(&mut header)?;
        if meta.len() != 148 + u64::from(width) * u64::from(height) * 8
            || &header[..4] != b"DDS "
            || &header[84..88] != b"DX10"
            || [
                (4, 124u32),
                (12, height),
                (16, width),
                (28, 1),
                (76, 32),
                (128, 91),
                (132, 3),
                (136, 0),
                (140, 2),
            ]
            .into_iter()
            .any(|(i, v)| header[i..i + 4] != v.to_le_bytes())
        {
            return Err(conflict());
        }
        let mut digest = Sha256::new();
        digest.update(header);
        if io::copy(&mut file.take(meta.len()), &mut digest)? != meta.len() - 148 {
            return Err(conflict());
        }
        digests.push(format!("{:X}", digest.finalize()));
    }
    verify_direct(root, direct)?;
    for screen in direct.screens() {
        digests.extend(screen.hashes.map(str::to_owned));
    }
    if direct.has_panels() {
        digests.extend(panel_digests(root)?);
    }
    Ok(digests)
}

#[derive(PartialEq, Eq)]
pub struct Review {
    root: PathBuf,
    history: PathBuf,
    before: Rules,
    after: Rules,
    base: Rules,
    assets: Vec<String>,
    pub saved: Option<Preferences>,
    pub mode: Mode,
    pub hotkeys: Option<String>,
    pub summary: String,
}

impl Review {
    pub fn revision(&self) -> Profile {
        profile(&self.base)
    }

    pub fn changed_count(&self) -> usize {
        self.before
            .iter()
            .zip(&self.after)
            .filter(|(before, after)| before != after)
            .count()
    }

    pub fn document(&self) -> io::Result<serde_json::Value> {
        let (_, current, partial, was_live) = originals(&self.before)?;
        let (_, target, _, _) = originals(&self.after)?;
        let names = |values: Choices| {
            MENUS
                .into_iter()
                .zip(values.map(|v| v.map(|lucy| if lucy { "lucy" } else { "shorekeeper" })))
                .collect::<BTreeMap<_, _>>()
        };
        let files=paths().into_iter().enumerate().map(|(i,path)|serde_json::json!({
            "path":path,"before":hash(&self.before[i]),"after":hash(&self.after[i]),"changed":self.before[i]!=self.after[i]
        })).collect::<Vec<_>>();
        let mut doc = serde_json::json!({"schema":1,"mode":self.mode,"mods":self.root,"history":self.history,
            "before":names(current),"previous_live":was_live,"partial":partial,"assignments":names(target),
            "terminal_profile":profile(&self.base),"terminal_dds_editable":false,
            "direct_dds":direct_document(profile(&self.base)),
            "panel_route":panel_document(profile(&self.base)),
            "menu_route":menu_document(profile(&self.base)),
            "assets_sha256":self.assets,"loader_sha256":self.hotkeys,"files":files,
            "saved_preferences_sha256":hash(&serde_json::to_vec(&self.saved)?),"game_verified":false});
        let id = hash(&serde_json::to_vec(&doc)?);
        doc["plan_id"] = id.into();
        Ok(doc)
    }
}

fn menu_document(revision: Profile) -> serde_json::Value {
    if revision != Profile::Combined {
        return serde_json::Value::Null;
    }
    serde_json::json!({"shaders":MENU_SHADERS,"sha256":MENU_SHADER,"menus":ROUTED_MENUS,
        "width":1920,"height":1080,"other_resolutions_verified":false})
}

fn panel_document(revision: Profile) -> serde_json::Value {
    if !revision.has_panels() {
        return serde_json::Value::Null;
    }
    let anchors = PANELS.map(|key| {
        serde_json::json!({
            "screen":key, "lucy":artwork::anchor(key,true), "shorekeeper":artwork::anchor(key,false)
        })
    });
    serde_json::json!({"shaders":PANEL_SHADERS,"sha256":revision.panel_shader(),"x":160,"width":512,
        "height":944,"bottom_quarter_pixels":anchors,"editable":false,"fallback":"E3-Direct.dds"})
}

fn direct_document(revision: Profile) -> serde_json::Value {
    serde_json::Value::Array(
        revision
            .screens()
            .iter()
            .filter(|d| revision.dimensions(d.key).is_some())
            .map(|d| {
                serde_json::json!({
                    "menu":d.key,"width":d.width,"height":d.height,"editable":false,"sha256":d.hashes,
                    "personal":matches!(d.key, "FOR" | "E3"),
                    "reserved_provider":if d.key=="A99" { Some("shorekeeper") } else { None }
                })
            })
            .collect(),
    )
}

pub fn inventory_document(root: &Path) -> io::Result<serde_json::Value> {
    let _guard = validate(root).map_err(io::Error::other)?;
    let inv = inventory(root, true).map_err(io::Error::other)?;
    if let Some(core) = &inv.core {
        let collections = inv.packs.iter().map(|p| serde_json::json!({
            "id":p.id, "name":p.name, "character":p.character, "version":p.version,
            "folder":p.folder.file_name().and_then(|s| s.to_str()), "duplicate":p.duplicate,
            "available":p.destinations.keys().collect::<Vec<_>>(), "assignable":[],
            "anchors":p.core.as_ref().map(|c| &c.anchors),
        })).collect::<Vec<_>>();
        return Ok(serde_json::json!({
            "mods":root, "profile":runtime::PROFILE, "disk_mode":"read-only", "read_only":true,
            "collections":collections, "issues":inv.issues, "owners":core.owners,
            "loading":core.loading, "game_verified":false, "active_provider":null,
        }));
    }
    let packs = inv
        .packs
        .iter()
        .map(|p| {
            serde_json::json!({
                "id":p.id,"name":p.name,"version":p.version,"duplicate":p.duplicate,
                "available":p.destinations.keys().filter(|k|p.available(k)).collect::<Vec<_>>(),
                "assignable":MENUS.iter().filter(|k|p.assignable(k)).collect::<Vec<_>>()
            })
        })
        .collect::<Vec<_>>();
    let (base, current, incomplete, manual) = originals(&inspect(root, &paths())?)?;
    verify_direct(root, profile(&base))?;
    if profile(&base).has_panels() {
        panel_digests(root)?;
    }
    let mode = if incomplete {
        "partial"
    } else if manual {
        "live"
    } else if current.iter().all(Option::is_none) {
        "original"
    } else {
        "standard"
    };
    let assignments = MENUS
        .into_iter()
        .zip(current.map(|v| v.map(|yes| if yes { "lucy" } else { "shorekeeper" })))
        .collect::<BTreeMap<_, _>>();
    let loader = live::check_loader(root);
    Ok(
        serde_json::json!({"mods":root,"collections":packs,"issues":inv.issues,"disk_mode":mode,
        "terminal_profile":profile(&base),"terminal_dds_editable":false,"direct_dds":direct_document(profile(&base)),
        "panel_route":panel_document(profile(&base)),
        "menu_route":menu_document(profile(&base)),
        "startup":assignments,"live_loader_check":loader.is_ok(),"loader_error":loader.err().map(|e|e.to_string()),
        "game_verified":false,"active_provider":null}),
    )
}

pub fn scan_cards(root: &Path, previous: Option<&Inventory>) -> Result<Inventory, Problem> {
    cards(root, previous, true)
}

// The verified Lucy 1.0 descriptor omits GB. This path never extends Pack::destinations.
pub fn lucy_guide_preview(pack: &Pack) -> io::Result<bool> {
    if pack.id != LUCY
        || pack.core.is_some()
        || pack.version != "1.0"
        || pack.legacy
        || pack.duplicate
        || pack.destinations.contains_key("GB")
        || !pack.folder.ends_with(LEFT)
    {
        return Ok(false);
    }
    let _pin = pin(&pack.folder)?;
    if hash(&safe_read(&pack.folder.join(INDEX), 32 * 1024)?) != LUCY_DESCRIPTOR {
        return Ok(false);
    }
    let master = safe_read(&pack.folder.join("Azazel.ini"), MAX)?;
    let (original, _) = live::parse_master(&master)?;
    if !bound(
        std::str::from_utf8(&original).map_err(|_| conflict())?,
        "GB",
        "GB.dds",
    ) {
        return Ok(false);
    }
    let (mut file, meta) = regular(&pack.folder.join("GB.dds"))?;
    let mut header = [0u8; 148];
    file.read_exact(&mut header)?;
    Ok(meta.len() == 132_710_548
        && &header[..4] == b"DDS "
        && &header[84..88] == b"DX10"
        && [
            (4, 124u32),
            (12, 2160),
            (16, 7680),
            (28, 1),
            (76, 32),
            (128, 91),
            (132, 3),
            (136, 0),
            (140, 2),
        ]
        .into_iter()
        .all(|(i, v)| header[i..i + 4] == v.to_le_bytes()))
}

fn owner(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "Lucy",
        Some(false) => "Shorekeeper",
        None => tr("WWMI session", "Sesión WWMI"),
    }
}

pub fn status(root: &Path) -> io::Result<String> {
    connection_status(root).map(|(label, _)| label)
}

pub fn connection_status(root: &Path) -> io::Result<(String, Profile)> {
    let _pin = pin(root)?;
    runtime::require_legacy(root)?;
    let (base, current, partial, manual) = originals(&inspect(root, &paths())?)?;
    let direct = profile(&base);
    verify_direct(root, direct)?;
    let mut label = status_label(current, partial, manual);
    if direct.has_panels() {
        panel_digests(root)?;
        if direct == Profile::Combined {
            label.push_str(tr(
                " · MenuRoute: six backgrounds at 1920 × 1080 only.",
                " · MenuRoute: seis fondos solo a 1920 × 1080.",
            ));
        }
        label.push_str(tr(
            " · PanelRoute: Overview, Weapon, Echo and Resonance Chain (read-only).",
            " · PanelRoute: Overview, Weapon, Echo y Resonance Chain (solo lectura).",
        ));
    } else if direct == Profile::Echo {
        label.push_str(tr(
            " · Direct DDS: Terminal, Store, Quests (Shorekeeper only), Forte and Echo (per character).",
            " · DDS directos: Terminal, Store, Quests (solo Shorekeeper), Forte y Echo (por personaje).",
        ));
    } else if direct == Profile::Forte {
        label.push_str(tr(
            " · Direct DDS: Terminal, Store, Quests (Shorekeeper only), Forte (per character).",
            " · DDS directos: Terminal, Store, Quests (solo Shorekeeper) y Forte (por personaje).",
        ));
    } else if direct == Profile::Menus {
        label.push_str(tr(
            " · Direct DDS: Terminal, Store, Quests (Shorekeeper only).",
            " · DDS directos: Terminal, Store y Quests (solo Shorekeeper).",
        ));
    } else if direct == Profile::Terminal {
        label.push_str(tr(
            " · Terminal: direct DDS (read-only)",
            " · Terminal: DDS directo (solo lectura)",
        ));
    }
    Ok((label, direct))
}

fn status_label(current: Choices, partial: bool, manual: bool) -> String {
    if partial {
        return tr(
            "Partial write. Do not reload. Review restoration.",
            "Escritura parcial. No recargues. Revisa la restauración.",
        )
        .into();
    }
    if current.iter().all(Option::is_none) {
        return tr(
            "On disk: original WWMI session split.",
            "En disco: reparto original por sesión de WWMI.",
        )
        .into();
    }
    let mut labels = Vec::new();
    for (i, key) in MENUS.iter().enumerate() {
        labels.push(format!("{key}: {}", owner(current[i])));
    }
    format!(
        "{} {}",
        if manual {
            tr(
                "Live · startup values, not observed:",
                "Live · valores iniciales, sin lectura del juego:",
            )
        } else {
            tr("On disk:", "En disco:")
        },
        labels.join(" · ")
    )
}

pub fn review(data: &Path, prefs: &Preferences, session: u64, mode: Mode) -> io::Result<Review> {
    let restore = mode == Mode::Restore;
    let root = prefs.folder.as_deref().ok_or_else(conflict)?;
    let _guard = validate(root).map_err(io::Error::other)?;
    runtime::require_legacy(root)?;
    if root.starts_with(data) || data.starts_with(root) {
        return Err(conflict());
    }
    let inv = inventory(root, true).map_err(io::Error::other)?;
    if !inv.issues.is_empty() {
        return Err(io::Error::other(inv.issues.join("; ")));
    }
    if inv.packs.len() != 2
        || !inv
            .packs
            .iter()
            .any(|p| p.id == LUCY && p.folder == root.join(LEFT))
        || !inv
            .packs
            .iter()
            .any(|p| p.id == LEGACY && p.consolidated && p.folder == root.join(PACKAGE))
        || inv
            .packs
            .iter()
            .any(|p| p.duplicate || p.version != "1.0" || MENUS.iter().any(|key| !p.available(key)))
    {
        return Err(conflict());
    }
    let files = paths();
    let before = inspect(root, &files)?;
    let (base, current, incomplete, was_live) = originals(&before)?;
    let hotkeys = if mode == Mode::Live {
        Some(live::check_loader(root)?)
    } else {
        None
    };
    let direct = profile(&base);
    let history = history_path(data, root, direct);
    if direct.dimensions("A99").is_some()
        && !inv
            .packs
            .iter()
            .any(|p| p.id == LEGACY && p.available("A99"))
    {
        return Err(at("Quests", &root.join(FOCUS_PATHS[1]), conflict()));
    }
    if direct.dimensions("FOR").is_some()
        && inv.packs.iter().any(|p| {
            !p.available("FOR")
                || (p.id == LEGACY && !p.available("GB"))
                || (direct == Profile::Echo && !p.available("E3"))
                || (direct.has_panels() && PANELS.iter().any(|key| !p.available(key)))
        })
    {
        return Err(at("Atlas", root, conflict()));
    }
    let mut target = [None; 7];
    if restore {
        if before == base {
            return Err(io::Error::other(tr(
                "Original rules are already installed.",
                "Ya están instaladas las reglas originales.",
            )));
        }
        let _guard = pin(&history)?;
        for (original, installed) in base.iter().zip(&before) {
            if installed == original {
                continue;
            }
            if safe_read(&history.join(format!("{}.bak", hash(original))), MAX)? != *original {
                return Err(conflict());
            }
        }
    } else {
        if incomplete {
            return Err(io::Error::other(tr(
                "Restore the original pair first.",
                "Restaura el par original antes de aplicar.",
            )));
        }
        let assignments = prefs.providers(&inv, session);
        for (i, key) in MENUS.iter().enumerate() {
            target[i] = Some(match assignments.get(key).map(String::as_str) {
                Some(LUCY) => true,
                Some(LEGACY) => false,
                _ => {
                    return Err(io::Error::other(tr(
                        "Show at least one compatible collection.",
                        "Muestra al menos una colección compatible.",
                    )));
                }
            });
        }
    }
    let after = desired(&base, target, mode)?;
    if after == before {
        return Err(io::Error::other(tr(
            "The rules already match. No files changed.",
            "Las reglas ya coinciden. No se modificó ningún archivo.",
        )));
    }
    let (restored, observed, partial, manual) = originals(&after)?;
    if restored != base || partial || observed != target || manual != (mode == Mode::Live) {
        return Err(conflict());
    }
    let mut lines = vec![root.display().to_string()];
    if direct == Profile::Combined {
        lines.push(tr("MenuRoute: six backgrounds at 1920 × 1080 only. Restore keeps both routing shaders and original panel sizes.",
            "MenuRoute: seis fondos solo a 1920 × 1080. Restaurar conserva ambos shaders y el tamaño original de los paneles.").into());
    } else if direct == Profile::Panels {
        lines.push(tr("Restore preserves PanelRoute and all personal panels. Only Supplies selectors change in Atlas.",
            "Restaurar conserva PanelRoute y los paneles personales. En Atlas solo cambia la selección de Supplies.").into());
    } else if direct == Profile::Echo {
        lines.push(tr("Restore preserves all five direct bindings. Atlas switches only Supplies. Echo uses direct ECO0 and classic ECO1.",
            "Restaurar conserva los cinco enlaces directos. En Atlas solo cambia Supplies. Echo usa ECO0 directo y ECO1 clásico.").into());
    } else if direct == Profile::Forte {
        lines.push(tr("Restore keeps all four direct bindings. Atlas changes only the Supplies gates, never Forte or Guidebook.",
            "Restaurar conserva los cuatro enlaces directos. En Atlas solo cambia la selección de Supplies, nunca Forte ni Guidebook.").into());
    } else if direct == Profile::Menus {
        lines.push(tr("Restore keeps direct Terminal, Store and Quests. Quests stays with Shorekeeper.",
            "Restaurar conserva Terminal, Store y Quests directos. Quests sigue en Shorekeeper.").into());
    } else if direct == Profile::Terminal {
        lines.push(
            tr(
                "Terminal: keep direct DDS. Restore preserves this fix.",
                "Terminal: se conserva el DDS directo, también al restaurar.",
            )
            .into(),
        );
    }
    if was_live {
        lines.push(
            tr(
                "Live defaults on disk, not the current game state.",
                "Valores Live en disco, no el estado actual del juego.",
            )
            .into(),
        );
    }
    if mode == Mode::Live {
        lines.push(live::guide().to_owned());
    }
    for (i, key) in MENUS.iter().enumerate() {
        let name = GLOBALS
            .iter()
            .find(|(id, _)| id == key)
            .ok_or_else(conflict)?
            .1;
        let from = if incomplete {
            tr("Partial", "Parcial")
        } else {
            owner(current[i])
        };
        let shortcut = if mode == Mode::Live {
            format!(" · F{}", bindings().nth(i).ok_or_else(conflict)?.1)
        } else {
            String::new()
        };
        lines.push(format!("{name}: {from} → {}{shortcut}", owner(target[i])));
    }
    lines.push(
        tr(
            "Guidebook and Quests: Shorekeeper. Personal screens, P01, loading and DDS unchanged.",
            "Guidebook y Quests: Shorekeeper. Sin cambios en personales, P01, cargas ni DDS.",
        )
        .into(),
    );
    for (i, path) in files.iter().enumerate() {
        if before[i] != after[i] {
            lines.push(path.display().to_string());
        }
    }
    lines.push(format!(
        "{}: {}",
        tr("Backup", "Respaldo"),
        history.display()
    ));
    Ok(Review {
        root: root.into(),
        history,
        before,
        after,
        base,
        assets: textures(root, direct)?,
        saved: load(data)?,
        mode,
        hotkeys,
        summary: lines.join("\n"),
    })
}

fn backup(dir: &Path, bytes: &[u8]) -> io::Result<()> {
    let path = dir.join(format!("{}.bak", hash(bytes)));
    if !entry_exists(&path)? {
        let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
        tmp.write_all(bytes)?;
        tmp.as_file().sync_all()?;
        tmp.persist_noclobber(&path)?;
    }
    if safe_read(&path, MAX)? != bytes {
        return Err(conflict());
    }
    Ok(())
}

fn at(stage: &str, path: &Path, err: io::Error) -> io::Error {
    io::Error::new(err.kind(), format!("{stage} [{}]: {err}", path.display()))
}

fn replace(path: &Path, expected: &[u8], next: &[u8]) -> io::Result<()> {
    let parent = path.parent().ok_or_else(conflict)?;
    let _guard = pin(parent).map_err(|e| at(tr("Pin directory", "Fijar directorio"), parent, e))?;
    let _held = fs::OpenOptions::new()
        .read(true)
        .share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(path)
        .map_err(|e| at(tr("Lock target", "Bloquear destino"), path, e))?;
    let tmp = tempfile::Builder::new()
        .prefix(".azazel-")
        .suffix(".tmp")
        .make_in(parent, |p| {
            fs::OpenOptions::new()
                .create_new(true)
                .read(true)
                .write(true)
                .access_mode(FILE_GENERIC_READ | FILE_GENERIC_WRITE | DELETE)
                .share_mode(FILE_SHARE_READ)
                .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
                .open(p)
        })
        .map_err(|e| at(tr("Create stage", "Crear temporal"), path, e))?;
    let mut staged = Vec::new();
    // Close the non-delete-sharing handle before TempPath cleans up on error.
    let (handle, mut temp_path) = tmp.into_parts();
    let mut file = handle;
    file.write_all(next)
        .and_then(|_| file.sync_all())
        .and_then(|_| file.rewind())
        .and_then(|_| (&mut file).take(MAX + 1).read_to_end(&mut staged))
        .map_err(|e| at(tr("Stage and flush", "Preparar y sincronizar"), path, e))?;
    if staged != next
        || safe_read(path, MAX).map_err(|e| at(tr("Recheck target", "Releer destino"), path, e))?
            != expected
    {
        return Err(at(
            tr("Compare before swap", "Comparar antes del reemplazo"),
            path,
            conflict(),
        ));
    }
    installed::rename_held(&file, path).map_err(|e| at(tr("Replace INI", "Reemplazar INI"), path, e))?;
    temp_path.disable_cleanup(true);
    Ok(())
}

type Change = (usize, Vec<u8>, Vec<u8>);

fn verify_file(path: &Path, expected: &[u8], stage: &str) -> io::Result<()> {
    let bytes = safe_read(path, MAX).map_err(|e| at(stage, path, e))?;
    if bytes != expected {
        return Err(at(stage, path, conflict()));
    }
    Ok(())
}

fn rollback(root: &Path, files: &[PathBuf], changes: &[Change]) -> io::Result<()> {
    for (i, old, new) in changes.iter().rev() {
        let path = root.join(&files[*i]);
        // Stop on conflict: later reversals can depend on the gate just restored.
        replace(&path, new, old).map_err(|e| at(tr("Rollback", "Reversión"), &path, e))?;
        verify_file(&path, old, tr("Verify rollback", "Verificar reversión"))?;
    }
    Ok(())
}

pub fn commit(data: &Path, prefs: &Preferences, session: u64, plan: &Review) -> io::Result<()> {
    let root = &plan.root;
    let mut guards = validate(root).map_err(|e| {
        at(
            tr("Validate installation", "Validar instalación"),
            root,
            io::Error::other(e),
        )
    })?;
    runtime::require_legacy(root)?;
    if data.starts_with(root) || root.starts_with(data) || !plan.history.starts_with(data) {
        return Err(conflict());
    }
    let parent = data.parent().ok_or_else(conflict)?;
    guards.extend(pin(parent).map_err(|e| {
        at(
            tr("Pin data directory", "Fijar directorio de datos"),
            parent,
            e,
        )
    })?);
    for dir in [
        data,
        plan.history.parent().ok_or_else(conflict)?,
        &plan.history,
    ] {
        if !entry_exists(dir).map_err(|e| {
            at(
                tr("Check backup directory", "Comprobar carpeta de respaldo"),
                dir,
                e,
            )
        })? {
            fs::create_dir(dir).map_err(|e| {
                at(
                    tr("Create backup directory", "Crear carpeta de respaldo"),
                    dir,
                    e,
                )
            })?;
        }
        guards.extend(pin(dir).map_err(|e| {
            at(
                tr("Pin backup directory", "Fijar carpeta de respaldo"),
                dir,
                e,
            )
        })?);
    }
    let lock = plan.history.join("pair.lock");
    let _lock = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .share_mode(0)
        .custom_flags(0x04000000)
        .open(&lock)
        .map_err(|e| at(tr("Lock pair", "Bloquear par"), &lock, e))?;
    let files = paths();
    let mut held = Vec::<File>::new();
    let direct = profile(&plan.base);
    for relative in files
        .iter()
        .cloned()
        .chain(FIXED.iter().map(|(p, _)| PathBuf::from(p)))
        .chain(direct.shaders().map(|(path, _)| PathBuf::from(path)))
    {
        let path = root.join(&relative);
        guards.extend(
            pin(path.parent().ok_or_else(conflict)?)
                .map_err(|e| at(tr("Pin module", "Fijar módulo"), &path, e))?,
        );
        if !files.contains(&relative) {
            held.push(
                fs::OpenOptions::new()
                    .read(true)
                    .share_mode(1)
                    .custom_flags(0x00200000)
                    .open(&path)
                    .map_err(|e| at(tr("Lock rule", "Bloquear regla"), &path, e))?,
            );
        }
    }
    for path in menu_sources(root, direct)
        .map(|(path, _, _)| path)
        .chain(
            direct
                .screens()
                .iter()
                .flat_map(|screen| direct_paths(root, screen)),
        )
        .chain(
            panel_sources(root)
                .filter(|_| direct.has_panels())
                .map(|(_, path)| path),
        )
    {
        held.push(
            fs::OpenOptions::new()
                .read(true)
                .share_mode(1)
                .custom_flags(0x00200000)
                .open(&path)
                .map_err(|e| at(tr("Lock texture", "Bloquear textura"), &path, e))?,
        );
    }
    let recheck = tr("Revalidate plan", "Revalidar plan");
    if review(data, prefs, session, plan.mode).map_err(|e| at(recheck, root, e))? != *plan {
        return Err(at(recheck, root, conflict()));
    }
    for bytes in plan.before.iter().chain(&plan.base) {
        backup(&plan.history, bytes).map_err(|e| {
            at(
                tr("Save backup", "Guardar respaldo"),
                &plan.history.join(format!("{}.bak", hash(bytes))),
                e,
            )
        })?;
    }
    let mut journal = tempfile::Builder::new()
        .prefix("review-")
        .suffix(".json")
        .tempfile_in(&plan.history)
        .map_err(|e| at(tr("Create journal", "Crear registro"), &plan.history, e))?;
    let records:Vec<_>=files.iter().enumerate().map(|(i,path)|serde_json::json!({
        "path":path,"before":hash(&plan.before[i]),"after":hash(&plan.after[i]),"original":hash(&plan.base[i])
    })).collect();
    let receipt = journal.path().to_owned();
    let log_stage = tr("Write journal", "Escribir registro");
    let bytes = serde_json::to_vec(&records)?;
    journal
        .write_all(&bytes)
        .and_then(|_| journal.as_file().sync_all())
        .map_err(|e| at(log_stage, &receipt, e))?;
    journal
        .keep()
        .map_err(|e| at(log_stage, &receipt, e.error))?;
    verify_file(&receipt, &bytes, tr("Verify journal", "Verificar registro"))?;
    apply_steps(root, &files, plan, |expected, phase| {
        if inspect(root, &files)? != *expected {
            return Err(conflict());
        }
        if phase == Phase::Recovered {
            return Ok(());
        }
        if load(data)? != plan.saved {
            return Err(conflict());
        }
        if phase == Phase::Final
            && (textures(root, direct)? != plan.assets
                || (plan.mode == Mode::Live && Some(live::check_loader(root)?) != plan.hotkeys))
        {
            return Err(conflict());
        }
        runtime::require_legacy(root)
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Before,
    Final,
    Recovered,
}

fn apply_steps(
    root: &Path,
    files: &[PathBuf],
    plan: &Review,
    mut check: impl FnMut(&Rules, Phase) -> io::Result<()>,
) -> io::Result<()> {
    let mut live = plan.before.clone();
    let mut changes = Vec::new();
    let result = (|| -> io::Result<()> {
        let master = GROUPS.len() * 2;
        let mut steps = Vec::new();
        if plan.mode == Mode::Live {
            steps.push((master, plan.after[master].clone()));
        }
        for (n, g) in GROUPS.iter().enumerate() {
            let i = 2 * n;
            if live[i..i + 2] == plan.after[i..i + 2] {
                continue;
            }
            // Suppress Lucy first, then change Shorekeeper, then enable Lucy's selected gates.
            // An interrupted transition may leave a gap but cannot introduce two owners.
            let disabled = transform(&plan.base[i], g.slots, true, [Some(false); 7])?.0;
            steps.extend([
                (i, disabled),
                (i + 1, plan.after[i + 1].clone()),
                (i, plan.after[i].clone()),
            ]);
        }
        if plan.mode != Mode::Live {
            steps.push((master, plan.after[master].clone()));
        }
        for (j, ref next) in steps {
            if live[j] == *next {
                continue;
            }
            let path = root.join(&files[j]);
            check(&live, Phase::Before).map_err(|e| {
                at(
                    tr("Recheck before write", "Revalidar antes de escribir"),
                    &path,
                    e,
                )
            })?;
            replace(&path, &live[j], next)?;
            changes.push((
                j,
                std::mem::replace(&mut live[j], next.clone()),
                next.clone(),
            ));
            verify_file(&path, next, tr("Verify replacement", "Verificar reemplazo"))?;
        }
        check(&plan.after, Phase::Final)
            .map_err(|e| at(tr("Final verification", "Verificación final"), root, e))
    })();
    if let Err(err) = result {
        if changes.is_empty() {
            return Err(err);
        }
        let recovery = rollback(root, files, &changes).and_then(|_| {
            for (path, bytes) in files.iter().zip(&plan.before) {
                verify_file(
                    &root.join(path),
                    bytes,
                    tr("Verify previous rules", "Verificar reglas anteriores"),
                )?;
            }
            check(&plan.before, Phase::Recovered)
                .map_err(|e| at(tr("Recheck rollback", "Revalidar reversión"), root, e))
        });
        let Err(recovery_err) = recovery else {
            return Err(io::Error::other(crate::ui_format!(
                "Write failed; previous rules recovered: {err}",
                "Error de escritura; se recuperaron las reglas anteriores: {err}"
            )));
        };
        return Err(io::Error::other(crate::ui_format!(
            "Do not press F10. Recovery incomplete: {err}. {recovery_err}. Backups: {}",
            "No pulses F10. Recuperación incompleta: {err}. {recovery_err}. Respaldos: {}",
            plan.history.display()
        )));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn combined_rules_require_every_pair_and_reject_legacy_substitutions() {
        for (group, pair) in [
            (TEAM_GROUP, ROUTED_TEAM),
            (ATLAS_GROUP, ROUTED_ATLAS),
            (PODCAST_GROUP, ROUTED_PODCAST),
        ] {
            assert!(matches_revision(group, pair, true));
            assert!(!matches_revision(group, pair, false));
            let previous = if group == ATLAS_GROUP {
                PANEL_RULES
            } else {
                GROUPS[group].hashes
            };
            assert!(!matches_revision(group, previous, true));
            for side in 0..2 {
                let mut mixed = pair;
                mixed[side] = previous[side];
                assert!(!matches_revision(group, mixed, true));
                assert!(!matches_revision(group, mixed, false));
            }
        }
    }

    #[test]
    fn terminal_revisions_cannot_mix_or_share_restore_history() {
        let classic = GROUPS[0].hashes;
        assert!(supported_pair(0, classic));
        assert!(supported_pair(0, DIRECT_RULES));
        assert!(!supported_pair(0, [classic[0], DIRECT_RULES[1]]));
        assert!(!supported_pair(0, [DIRECT_RULES[0], classic[1]]));
        assert!(!supported_pair(1, DIRECT_RULES));
        let root = Path::new(r"C:\fixture\Mods");
        let data = Path::new(r"C:\fixture\data");
        let old = history_path(data, root, Profile::Classic);
        assert_eq!(
            old,
            data.join("pair-backups")
                .join(hash(root.to_string_lossy().as_bytes()))
        );
        let terminal = history_path(data, root, Profile::Terminal);
        let menus = history_path(data, root, Profile::Menus);
        let forte = history_path(data, root, Profile::Forte);
        let echo = history_path(data, root, Profile::Echo);
        let panels = history_path(data, root, Profile::Panels);
        assert!(![&old, &terminal, &menus, &forte, &echo].contains(&&panels));
        assert_eq!(Profile::Panels.dimensions("E3"), None);
        assert_eq!(Profile::Echo.dimensions("E3"), Some((2040, 1440)));
        assert!(supported_pair(ATLAS_GROUP, PANEL_RULES));
        assert!(![&old, &terminal, &menus, &forte].contains(&&echo));
        assert!(supported_pair(ATLAS_GROUP, ECHO_RULES));
        assert!(![&old, &terminal, &menus].contains(&&forte));
        assert_ne!(old, terminal);
        assert_ne!(old, menus);
        assert_ne!(terminal, menus);
        assert!(supported_pair(STORE, STORE_RULES));
        for side in 0..2 {
            let mut legacy_echo = ECHO_RULES;
            legacy_echo[side] = PANEL_RULES[side];
            assert!(!supported_pair(ATLAS_GROUP, legacy_echo));
            let mut atlas = FORTE_RULES;
            atlas[side] = ECHO_RULES[side];
            assert!(!supported_pair(ATLAS_GROUP, atlas));
            atlas[side] = GROUPS[ATLAS_GROUP].hashes[side];
            assert!(!supported_pair(ATLAS_GROUP, atlas));
            let mut mixed = STORE_RULES;
            mixed[side] = GROUPS[STORE].hashes[side];
            assert!(!supported_pair(STORE, mixed));
        }
    }

    #[test]
    fn atlas_switches_only_supplies_and_recovers_personal_binding() {
        let slots = GROUPS[ATLAS_GROUP].slots;
        for (lucy, gate) in [
            (true, "y214 != 1 || z214 != 1"),
            (false, "x214 != 1 || z214 == 1"),
        ] {
            let branch = format!(
                "if $bag == 1 && ({gate})\nelse if $guide == 1\nps-t100 = ResourceFocusGuide\nendif\n"
            );
            let raw = format!(
                "[TextureOverrideECO0]\nhash = bf0bc6e8\nthis = ResourceEchoDirect\n[TextureOverrideECO1]\nrun = CommandListEchoPanel\n[TextureOverrideFOR0]\nthis = ResourceForteDirect\n{branch}{branch}[ResourceForteDirect]\nfilename = FOR-Direct.dds\n[ResourceEchoDirect]\nfilename = E3-Direct.dds\n"
            );
            let bytes = raw.as_bytes();
            let mut target = [None; 7];
            target[4] = Some(lucy);
            let fixed = transform(bytes, slots, lucy, target).unwrap().0;
            assert_eq!(
                transform(&fixed, slots, lucy, [None; 7]).unwrap(),
                (bytes.to_vec(), target)
            );
            let manual = live::gates(bytes, slots).unwrap();
            assert_eq!(live::normalize(&manual, slots).unwrap().unwrap(), bytes);
        }
    }

    #[test]
    fn isolated_ntfs_pair_swap() -> io::Result<()> {
        let fixture = tempfile::tempdir()?;
        let path = fixture.path().join("Azazel.ini");
        fs::write(&path, b"original")?;
        replace(&path, b"original", b"live")?;
        assert_eq!(safe_read(&path, MAX)?, b"live");
        replace(&path, b"live", b"original")?;
        assert_eq!(safe_read(&path, MAX)?, b"original");
        fixture.close()
    }

    #[test]
    fn isolated_ntfs_transaction() -> io::Result<()> {
        let fixture = tempfile::tempdir()?;
        let root = fixture.path().join("Prueba de escritura á");
        let history = fixture.path().join("backups");
        fs::create_dir(&root)?;
        fs::create_dir(&history)?;
        let files = paths();
        let mut base = Vec::new();
        for group in GROUPS {
            for side in ["y214", "x214"] {
                let text = format!("; {}\n", group.lucy)
                    + &format!("if ({side} != 1 || z214 == 1)\nendif\n").repeat(group.slots.len());
                base.push(text.into_bytes());
            }
        }
        base.push(b"namespace = fixture\n[Constants]\nx214 = 1\n".to_vec());
        for (name, bytes) in files.iter().zip(&base) {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap())?;
            fs::write(&path, bytes)?;
            backup(&history, bytes)?;
            backup(&history, bytes)?;
        }
        let live = desired(&base, [Some(true); 7], Mode::Live)?;
        let fixed = desired(&base, [Some(false); 7], Mode::Standard)?;
        let plan = |before: &Rules, after: &Rules, mode| Review {
            root: root.clone(),
            history: history.clone(),
            before: before.clone(),
            after: after.clone(),
            base: base.clone(),
            assets: Vec::new(),
            saved: None,
            mode,
            hotkeys: None,
            summary: String::new(),
        };
        let verify = |expected: &Rules, _: Phase| -> io::Result<()> {
            for (name, bytes) in files.iter().zip(expected) {
                verify_file(&root.join(name), bytes, "fixture")?;
            }
            Ok(())
        };
        let mut held = Vec::new();
        for path in &files {
            held.extend(pin(root.join(path).parent().unwrap())?);
        }
        for (before, after, mode) in [
            (&base, &live, Mode::Live),
            (&live, &fixed, Mode::Standard),
            (&fixed, &live, Mode::Live),
            (&live, &base, Mode::Restore),
        ] {
            let review = plan(before, after, mode);
            let mut steps = 0;
            apply_steps(&root, &files, &review, |expected, phase| {
                if phase == Phase::Before {
                    steps += 1;
                }
                verify(expected, phase)
            })?;
            verify(after, Phase::Final)?;
            let reverse = plan(
                after,
                before,
                if before == &base {
                    Mode::Restore
                } else if before == &live {
                    Mode::Live
                } else {
                    Mode::Standard
                },
            );
            apply_steps(&root, &files, &reverse, verify)?;
            for fail_at in 0..=steps {
                let mut index = 0;
                let result = apply_steps(&root, &files, &review, |expected, phase| {
                    verify(expected, phase)?;
                    if phase != Phase::Recovered && index == fail_at {
                        return Err(io::Error::other("injected failure"));
                    }
                    index += 1;
                    Ok(())
                });
                assert!(result.unwrap_err().to_string().contains("injected failure"));
                verify(before, Phase::Recovered)?;
            }
            eprintln!(
                "{mode:?}: {steps} replacements; {} failure boundaries verified",
                steps + 1
            );
            apply_steps(&root, &files, &review, verify)?;
        }
        verify(&base, Phase::Final)?;
        let target = root.join(&files[0]);
        let writer = fs::OpenOptions::new().write(true).open(&target)?;
        let err = replace(&target, &base[0], b"must not replace").unwrap_err();
        assert!(err.to_string().contains("Terminal-T01.ini"));
        drop(writer);
        assert!(replace(&target, b"stale", b"must not replace").is_err());
        verify(&base, Phase::Final)?;
        let first = root.join(&files[10]);
        let err = apply_steps(
            &root,
            &files,
            &plan(&base, &live, Mode::Live),
            |_, phase| {
                if phase == Phase::Final {
                    fs::write(&first, b"external edit")?;
                    return Err(io::Error::other("external conflict"));
                }
                Ok(())
            },
        )
        .unwrap_err();
        assert!(
            err.to_string().contains("Azazel.ini") && err.to_string().contains("external conflict")
        );
        assert_eq!(fs::read(first)?, b"external edit");
        for path in &files {
            for item in fs::read_dir(root.join(path).parent().unwrap())? {
                assert!(!item?.file_name().to_string_lossy().starts_with(".azazel-"));
            }
        }
        drop(held);
        fixture.close()
    }

    #[test]
    fn team_variants_are_complementary_reversible_and_preserve_other_conditions() {
        let mut wanted = [None; 7];
        for mask in 0..8 {
            for i in 1..4 {
                wanted[i] = Some(mask & (1 << i - 1) != 0);
            }
            for left in [true, false] {
                let prefix = if left { "y214" } else { "x214" };
                let line = format!(
                    "if ({} != 1 || z214 == 1) || ({} != 1 || z214 != 1) || ({} != 1 || z214 == 1)\n",
                    prefix, prefix, prefix
                );
                let raw = format!("x215 = 1\n{line}{line}post y215 = 0\n");
                let slots = GROUPS[1].slots;
                let active = wanted.map(|v| v.map(|on| on == left));
                let (fixed, _) = transform(raw.as_bytes(), slots, left, active).unwrap();
                let (base, read) = transform(&fixed, slots, left, [None; 7]).unwrap();
                assert_eq!(read, active);
                assert_eq!(base, raw.as_bytes());
                assert!(transform(line.as_bytes(), slots, left, active).is_err());
            }
        }
    }
}
