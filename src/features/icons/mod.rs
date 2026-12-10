//! The icons a group can be given.
//!
//! The icons come from four icon packs: the 离歌 pack, the 离歌 Emby pack,
//! the Qure colour pack and the circle flags. Every pack is a JSON file that lists the icons
//! and where to fetch them. The files are shipped with the application, so the
//! picker works without a network, and the picker can update them from the
//! source.
//!
//! The files are read as one set: the first file comes first, and an icon the
//! later file has under the same name is left out.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use gpui_kit::{App, DevicePixels, Global, RenderImage, Size, SvgSize};
use serde::{Deserialize, Serialize};

/// The icon set of the 离歌 icon pack.
pub const LIGE_ICON_URL: &str =
    "https://raw.githubusercontent.com/lige47/lige_icon/main/ligeicon.json";

/// The icon set of the 离歌 Emby icon pack.
pub const LIGE_EMBY_ICON_URL: &str =
    "https://raw.githubusercontent.com/lige47/lige_icon/main/lige-emby-icon.json";

/// The icon set of the Qure colour icon pack.
pub const QURE_ICON_URL: &str =
    "https://raw.githubusercontent.com/Koolson/Qure/refs/heads/master/Other/QureColor-All.json";

/// The folder the icons of the pack live in.
///
/// The addresses of the icons all start with it, and the folder below it says
/// what the icon is.
const PACK_PATH: &str = "https://raw.githubusercontent.com/lige47/QuanX-icon-rule/main/icon/";

/// The folder the icons of the Qure pack live in.
///
/// The pack has only one folder, so its icons are told apart by the pack they
/// come from and not by the folder below the address.
const QURE_PACK_PATH: &str = "https://raw.githubusercontent.com/Koolson/Qure/master/IconSet/Color/";

/// The group the icons of the Qure pack are shown in.
const QURE_FOLDER: &str = "qure-color";

/// The folder the icons of the circle-flags pack live in.
const CIRCLE_FLAGS_PACK_PATH: &str =
    "https://raw.githubusercontent.com/HatScripts/circle-flags/gh-pages/flags/";

/// The group the icons of the circle-flags pack are shown in.
const CIRCLE_FLAGS_FOLDER: &str = "circle-flags";

/// The icon files that come with the application, in the order they are read.
const BUNDLED: [(&str, &str); 4] = [
    (
        "离歌图标包",
        include_str!("../../config/icons/ligeicon.json"),
    ),
    (
        "离歌 Emby 图标包",
        include_str!("../../config/icons/lige-emby-icon.json"),
    ),
    (
        "Qure 彩色图标包",
        include_str!("../../config/icons/QureColor-All.json"),
    ),
    (
        "圆形国旗",
        include_str!("../../config/icons/circle-flags.json"),
    ),
];

/// The name of the file the updated icon set is written to.
const CACHE_FILE: &str = "icons.json";

/// The directory the pictures of the icons are kept in.
const PICTURE_DIR: &str = "icons";

/// How long a request for the icon files may take.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// The largest icon file the application accepts.
const MAX_ICON_BYTES: usize = 4 * 1024 * 1024;

/// One icon of the set.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Icon {
    /// The name of the icon, as the source file lists it.
    pub name: String,
    /// Where the image of the icon is fetched from.
    pub url: String,
}

impl Icon {
    /// The folder the icon is in, below the folder of the pack.
    ///
    /// The icons of the pack are sorted into folders, and the folder says what
    /// the icon is (a country, an airport, a program …). The icons that are
    /// directly in the folder of the pack have no folder of their own.
    pub fn folder(&self) -> String {
        if self.url.starts_with(CIRCLE_FLAGS_PACK_PATH) {
            // The pack has one folder only, so its icons are told apart by the
            // pack they come from.
            return CIRCLE_FLAGS_FOLDER.to_string();
        }
        if self.url.starts_with(QURE_PACK_PATH) {
            // The Qure pack has one folder only, so its icons are told apart
            // by the pack they come from.
            return QURE_FOLDER.to_string();
        }
        let Some(rest) = self.url.strip_prefix(PACK_PATH) else {
            // An address from somewhere else: the icon has no folder of its own.
            return String::new();
        };
        match rest.trim_end_matches('/').split_once('/') {
            Some((folder, _file)) => folder.to_string(),
            None => String::new(),
        }
    }
}

/// The icons of one folder of the pack.
#[derive(Clone, Debug)]
pub struct IconGroup {
    /// The folder the addresses of the icons end with.
    pub folder: String,
    /// The name of the group, as the page shows it.
    pub name: String,
    /// The icons of the group.
    pub icons: Rc<Vec<Icon>>,
}

/// The name of a group of icons, as the page shows it.
///
/// The folders of the pack have names of their own; the ones the application
/// knows are shown with a name of its own, the others with the name of the
/// folder.
pub fn group_name(folder: &str) -> String {
    match folder {
        "" => "常用".to_string(),
        "01Country" => "国家地区".to_string(),
        "02ProxySoftLogo" => "代理工具".to_string(),
        "03CNSoft" => "国内应用".to_string(),
        "04ProxySoft" => "国外应用".to_string(),
        "05icon" => "规则图标".to_string(),
        "06jichang" => "机场".to_string(),
        "emby" => "Emby".to_string(),
        QURE_FOLDER => "Qure 彩色图标".to_string(),
        CIRCLE_FLAGS_FOLDER => "圆形国旗".to_string(),
        other => other.to_string(),
    }
}

/// The file the icon set comes in.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
struct IconFile {
    /// The icons of the file.
    #[serde(default)]
    icons: Vec<Icon>,
}

/// The icons the application offers.
#[derive(Clone, Debug, Default)]
pub struct IconSet {
    /// The icons, in the order the source files list them.
    pub icons: Vec<Icon>,
    /// Where the set came from: the name of the file it was read from, or
    /// 「内置」for the set that comes with the application.
    pub source: String,
    /// The icons by their address, so a group can be shown the name of its
    /// icon without walking the whole set.
    by_url: HashMap<String, String>,
}

impl Global for IconSet {}

impl IconSet {
    /// The set that comes with the application.
    ///
    /// The files are read as one set: the icons of the first file come first,
    /// and an icon a later file has under the same name is left out.
    pub fn bundled() -> Self {
        let mut icons = Vec::new();
        for content in BUNDLED.iter().map(|(_, content)| *content) {
            // The files are compiled into the application, so a broken one is a
            // mistake in the build, not something the user can fix.
            if let Ok(file) = parse_file(content) {
                icons.push(file);
            }
        }
        Self::new(merge(icons), "内置".to_string())
    }

    /// A set of icons.
    pub fn new(icons: Vec<Icon>, source: String) -> Self {
        let by_url = icons
            .iter()
            .map(|icon| (icon.url.clone(), icon.name.clone()))
            .collect();
        Self {
            icons,
            source,
            by_url,
        }
    }

    /// The name of the icon with this address.
    ///
    /// An icon that is not in the set keeps its address as its name.
    pub fn name_of(&self, url: &str) -> String {
        self.by_url
            .get(url)
            .cloned()
            .unwrap_or_else(|| url.to_string())
    }

    /// Puts another set in place of this one.
    pub fn replace(&mut self, set: IconSet) {
        *self = set;
    }

    /// The icons whose name holds the text.
    ///
    /// The text is matched in the name, without regard to case. An empty text
    /// matches every icon.
    pub fn search(&self, query: &str) -> Vec<&Icon> {
        let query = query.trim().to_lowercase();
        if query.is_empty() {
            return self.icons.iter().collect();
        }
        self.icons
            .iter()
            .filter(|icon| icon.name.to_lowercase().contains(&query))
            .collect()
    }

    /// The icons, sorted into the folders their addresses end with.
    ///
    /// The groups come in the order the icons do, so the folders of the pack
    /// stay in their order.
    pub fn grouped(&self, query: &str) -> Vec<IconGroup> {
        let mut groups: Vec<IconGroup> = Vec::new();
        let mut places: HashMap<String, usize> = HashMap::new();
        for icon in self.search(query) {
            let folder = icon.folder();
            match places.get(&folder).copied() {
                Some(place) => Rc::make_mut(&mut groups[place].icons).push(icon.clone()),
                None => {
                    places.insert(folder.clone(), groups.len());
                    groups.push(IconGroup {
                        name: group_name(&folder),
                        folder,
                        icons: Rc::new(vec![icon.clone()]),
                    });
                }
            }
        }
        groups
    }
}

/// Reads one icon file.
fn parse_file(content: &str) -> Result<Vec<Icon>, String> {
    let file: IconFile =
        serde_json::from_str(content).map_err(|error| format!("图标文件解析失败：{error}"))?;
    Ok(file
        .icons
        .into_iter()
        .filter(|icon| !icon.name.trim().is_empty() && !icon.url.trim().is_empty())
        .map(|icon| Icon {
            name: icon_name(&icon.name),
            url: icon.url,
        })
        .collect())
}

/// The name of an icon, without the file extension.
///
/// The Qure pack lists the names with the extension (`Proxy.png`), while the
/// other packs do not, so the extension is taken off.
fn icon_name(name: &str) -> String {
    for extension in [".png", ".svg"] {
        if let Some(stripped) = name.strip_suffix(extension) {
            return stripped.to_string();
        }
    }
    name.to_string()
}

/// Reads the icon files as one set.
///
/// The files come in order, and an icon a later file has under the address of
/// an earlier one is left out, so the first file wins. The names may be the
/// same in two packs: the packs have an icon of their own for the same program,
/// and both are kept, each in the group of its pack.
fn merge(files: Vec<Vec<Icon>>) -> Vec<Icon> {
    let mut icons = Vec::new();
    let mut addresses: Vec<String> = Vec::new();
    for file in files {
        for icon in file {
            if addresses.contains(&icon.url) {
                continue;
            }
            addresses.push(icon.url.clone());
            icons.push(icon);
        }
    }
    icons
}

/// The file the updated icon set is written to.
fn cache_path() -> Result<PathBuf, String> {
    let directory = crate::features::core_manager::app_data_dir()
        .map_err(|error| format!("无法确定程序目录：{error}"))?;
    Ok(directory.join(CACHE_FILE))
}

/// The icon set the application uses.
///
/// The set that was fetched last is preferred; when there is none, the set
/// that comes with the application is used. The set that was fetched last is
/// merged with the one that comes with the application, so an icon pack that
/// was added later is there even when the set was fetched before it was.
pub fn load() -> IconSet {
    let bundled = IconSet::bundled();
    let path = match cache_path() {
        Ok(path) => path,
        Err(_) => return bundled,
    };
    let Ok(content) = std::fs::read_to_string(&path) else {
        return bundled;
    };
    match parse_file(&content) {
        Ok(cached) => IconSet::new(merge(vec![cached, bundled.icons]), "已更新".to_string()),
        Err(_) => bundled,
    }
}

/// Writes the icon set, so it is used the next time the application starts.
pub fn store(set: &IconSet) -> Result<(), String> {
    let path = cache_path()?;
    let file = IconFile {
        icons: set.icons.clone(),
    };
    let content =
        serde_json::to_string(&file).map_err(|error| format!("图标集序列化失败：{error}"))?;
    std::fs::write(&path, content).map_err(|error| format!("保存图标集失败：{error}"))
}

/// Downloads the icon files and reads them as one set.
///
/// This blocks, so it belongs on a thread of its own.
pub fn fetch() -> Result<IconSet, String> {
    use reqwest::blocking::Client;

    let client = Client::builder()
        .timeout(REQUEST_TIMEOUT)
        .build()
        .map_err(|error| format!("创建图标请求失败：{error}"))?;
    let mut files = Vec::new();
    let mut source = String::new();
    for (name, url) in [
        ("离歌图标包", LIGE_ICON_URL),
        ("离歌 Emby 图标包", LIGE_EMBY_ICON_URL),
        ("Qure 彩色图标包", QURE_ICON_URL),
    ] {
        let response = client
            .get(url)
            .send()
            .map_err(|error| format!("下载图标集失败：{error}"))?;
        if !response.status().is_success() {
            return Err(format!("下载图标集失败：HTTP {}", response.status()));
        }
        let bytes = response
            .bytes()
            .map_err(|error| format!("读取图标集失败：{error}"))?;
        if bytes.len() > MAX_ICON_BYTES {
            return Err("图标集超过 4MB 大小限制".to_string());
        }
        let content = String::from_utf8(bytes.to_vec())
            .map_err(|_| "图标集不是有效 UTF-8 文本".to_string())?;
        files.push(parse_file(&content)?);
        if source.is_empty() {
            source = name.to_string();
        }
    }
    Ok(IconSet::new(merge(files), source))
}

/// Puts the icon set in place, so the pages can use it.
pub fn init(cx: &mut App) {
    cx.set_global(load());
}

/// The file the picture of an icon is kept in, when it is there.
pub fn cached_picture(url: &str) -> Option<PathBuf> {
    crate::features::web_image::cached(PICTURE_DIR, url)
}

/// Downloads the picture of an icon and keeps it.
///
/// The picture is kept in the program directory, so it is drawn right away the
/// next time it is shown.
///
/// This blocks, so it belongs on a thread of its own.
pub fn download_picture(url: &str) -> Result<PathBuf, String> {
    crate::features::web_image::download(PICTURE_DIR, url)
}

/// The SVG icons that were drawn, by the address and the size they were
/// drawn at.
#[derive(Default)]
struct DrawnSvgs {
    drawn: HashMap<String, Option<Arc<RenderImage>>>,
}

impl Global for DrawnSvgs {}

/// Forgets the pictures of the icons that were drawn, and the icon set.
///
/// Both are only used by the icon picker, which is a dialog of the main window;
/// while it is closed nothing shows them. The set is left empty instead of
/// being taken away, so a picker that is still open reads an empty set rather
/// than failing; `init` puts the set back when the window opens again.
pub fn forget(cx: &mut App) {
    cx.default_global::<DrawnSvgs>().drawn.clear();
    cx.set_global(IconSet::default());
}

/// How many pictures of icons are drawn; only the tests look at it.
#[cfg(test)]
pub fn drawn_count(cx: &mut App) -> usize {
    cx.default_global::<DrawnSvgs>().drawn.len()
}

/// The picture of an SVG icon that is in the cache, drawn at the given size.
///
/// The picture is drawn twice the size it is shown in, so it is sharp on a
/// screen with more pixels, and it is kept: the icon is not drawn again in
/// every frame. A file that cannot be drawn has no picture.
pub fn drawn_svg(url: &str, path: &Path, size: f32, cx: &mut App) -> Option<Arc<RenderImage>> {
    let key = format!("{url}@{size}");
    if let Some(image) = cx.default_global::<DrawnSvgs>().drawn.get(&key).cloned() {
        return image;
    }
    let image = draw_svg(path, size, cx);
    cx.default_global::<DrawnSvgs>()
        .drawn
        .insert(key, image.clone());
    image
}

/// Draws the SVG file at `path`.
fn draw_svg(path: &Path, size: f32, cx: &mut App) -> Option<Arc<RenderImage>> {
    let bytes = std::fs::read(path).ok()?;
    let renderer = cx.svg_renderer();
    let parsed = renderer.parse_svg(&bytes).ok()?;
    let size = Size {
        width: DevicePixels::from((size * 2.) as i32),
        height: DevicePixels::from(1),
    };
    renderer.render_parsed(&parsed, SvgSize::Size(size)).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_set_comes_with_the_application() {
        let set = IconSet::bundled();
        assert!(set.icons.len() > 1000, "the icon pack has more icons");
        assert!(set.icons.iter().any(|icon| icon.name == "lige"));
        assert!(set
            .icons
            .iter()
            .all(|icon| icon.url.starts_with("https://")));
    }

    #[test]
    fn the_qure_icons_are_in_the_set_of_their_own() {
        let set = IconSet::bundled();
        let qure: Vec<&Icon> = set
            .icons
            .iter()
            .filter(|icon| icon.url.starts_with(QURE_PACK_PATH))
            .collect();
        assert!(qure.len() > 300, "the Qure pack has more icons");
        // The name of the Qure pack has the file extension, which is taken off.
        assert!(qure.iter().all(|icon| !icon.name.ends_with(".png")));
        assert!(qure.iter().any(|icon| icon.name == "Proxy"));
        // The icons of the pack are in a group of their own.
        assert_eq!(qure[0].folder(), QURE_FOLDER);
        assert_eq!(group_name(&qure[0].folder()), "Qure 彩色图标");
        let groups = set.grouped("");
        assert!(groups
            .iter()
            .any(|group| group.folder == QURE_FOLDER && group.icons.len() > 300));
    }

    #[test]
    fn the_set_that_was_fetched_is_merged_with_the_one_that_comes_with_the_program() {
        // A set that was fetched before the Qure pack was added holds no icon
        // of it, so the pack has to come from the bundled set.
        let old = vec![Icon {
            name: "lige".to_string(),
            url: "https://raw.githubusercontent.com/lige47/QuanX-icon-rule/main/icon/lige.png"
                .to_string(),
        }];
        let merged = merge(vec![old, IconSet::bundled().icons]);
        assert!(merged
            .iter()
            .any(|icon| icon.url.starts_with(QURE_PACK_PATH)));
        // The icon of the fetched set comes first.
        assert_eq!(merged[0].name, "lige");
    }

    #[test]
    fn the_files_are_read_as_one_set() {
        let set = IconSet::bundled();
        let mut addresses: Vec<&str> = set.icons.iter().map(|icon| icon.url.as_str()).collect();
        let count = addresses.len();
        addresses.sort_unstable();
        addresses.dedup();
        assert_eq!(addresses.len(), count, "every icon has its own address");
        // The first file comes first, so its icons are the ones that are kept
        // when two files have an icon under the same address.
        assert_eq!(set.icons[0].name, "lige");
    }

    #[test]
    fn the_search_finds_the_icons_by_name() {
        let set = IconSet::bundled();
        let found = set.search("netflix");
        assert!(!found.is_empty(), "the pack has netflix icons");
        assert!(found
            .iter()
            .all(|icon| icon.name.to_lowercase().contains("netflix")));
        assert_eq!(set.search("").len(), set.icons.len());
        assert!(set.search("no-such-icon-anywhere").is_empty());
    }

    #[test]
    fn the_name_of_an_icon_is_found_by_its_address() {
        let set = IconSet::bundled();
        let icon = &set.icons[0];
        assert_eq!(set.name_of(&icon.url), icon.name);
        assert_eq!(
            set.name_of("https://example.com/none.png"),
            "https://example.com/none.png"
        );
    }

    #[test]
    fn a_broken_icon_file_is_refused() {
        assert!(parse_file("not json").is_err());
        assert!(parse_file("{\"icons\": []}").is_ok());
    }

    #[test]
    fn the_circle_flags_are_in_a_set_of_their_own() {
        let set = IconSet::bundled();
        let flags: Vec<&Icon> = set
            .icons
            .iter()
            .filter(|icon| icon.url.starts_with(CIRCLE_FLAGS_PACK_PATH))
            .collect();
        assert!(
            flags.len() > 200,
            "the pack has the flags of the world: {}",
            flags.len()
        );
        // Every flag is an SVG, named by its two-letter code.
        assert!(flags.iter().all(|icon| icon.url.ends_with(".svg")));
        assert!(flags.iter().all(|icon| {
            icon.name.len() == 2 && icon.name.chars().all(|letter| letter.is_ascii_lowercase())
        }));
        // The flags are in a group of their own.
        assert!(flags
            .iter()
            .all(|icon| icon.folder() == CIRCLE_FLAGS_FOLDER));
        assert_eq!(group_name(CIRCLE_FLAGS_FOLDER), "圆形国旗");
        let groups = set.grouped("");
        assert!(groups
            .iter()
            .any(|group| group.folder == CIRCLE_FLAGS_FOLDER && group.icons.len() == flags.len()));
    }

    #[test]
    fn the_name_of_an_icon_loses_the_file_extension() {
        assert_eq!(icon_name("ad.svg"), "ad");
        assert_eq!(icon_name("Proxy.png"), "Proxy");
        assert_eq!(icon_name("lige"), "lige");
    }
}
