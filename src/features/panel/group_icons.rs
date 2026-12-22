//! The icons of the policy groups in the panel.
//!
//! The panel lives in the host process, where the icon set of the main window
//! is not loaded. The panel therefore draws the address the policy group was
//! given directly: from the disk cache of the icon pictures when it is there,
//! and from a small download pool when it is not.
//!
//! Downloads are limited to two worker threads sharing one HTTP client, the
//! addresses that are already on their way are not asked for twice, a failed
//! address is left alone for a while, and the decoded SVG pictures are kept in
//! a small bounded cache so a frame never decodes them again.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

/// The folder of the icon pictures in the application directory.
const PICTURE_DIR: &str = "icons";

/// How long a request for an icon picture may take.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// How many downloads run at the same time.
const MAX_WORKERS: usize = 2;

/// How many decoded SVG pictures are kept.
const MAX_DRAWN: usize = 64;

/// How long an icon that could not be fetched is left alone.
const RETRY_AFTER: Duration = Duration::from_secs(600);

/// What the panel knows about one icon address.
#[derive(Clone, Debug)]
enum IconEntry {
    /// The picture is on disk.
    File(PathBuf),
    /// A download is on its way.
    Pending,
    /// The download failed at this moment.
    Failed(Instant),
}

/// The icons the panel has seen, on the main thread.
#[derive(Default)]
struct PanelIconState {
    entries: HashMap<String, IconEntry>,
    drawn: HashMap<String, Arc<RenderImage>>,
    drawn_order: VecDeque<String>,
}

impl Global for PanelIconState {}

impl PanelIconState {
    /// Whether the address should be looked for on disk or downloaded now.
    fn needs_load(&self, url: &str, now: Instant) -> bool {
        match self.entries.get(url) {
            Some(IconEntry::File(_)) | Some(IconEntry::Pending) => false,
            Some(IconEntry::Failed(tried)) => now.duration_since(*tried) >= RETRY_AFTER,
            None => true,
        }
    }
}

/// One download waiting for a worker.
struct IconJob {
    url: String,
    done: futures::channel::oneshot::Sender<Result<(), String>>,
}

/// The queue the download workers take their jobs from.
struct IconQueue {
    jobs: Mutex<VecDeque<IconJob>>,
    ready: Condvar,
}

static ICON_QUEUE: OnceLock<Arc<IconQueue>> = OnceLock::new();

/// The one HTTP client the download workers share.
static HTTP_CLIENT: OnceLock<Result<reqwest::blocking::Client, String>> = OnceLock::new();

fn http_client() -> Result<&'static reqwest::blocking::Client, &'static str> {
    HTTP_CLIENT
        .get_or_init(|| {
            reqwest::blocking::Client::builder()
                .timeout(REQUEST_TIMEOUT)
                .build()
                .map_err(|error| format!("创建图片请求失败：{error}"))
        })
        .as_ref()
        .map_err(String::as_str)
}

/// Starts the workers once and hands them one job.
fn enqueue(job: IconJob) {
    let queue = ICON_QUEUE.get_or_init(|| {
        let queue = Arc::new(IconQueue {
            jobs: Mutex::new(VecDeque::new()),
            ready: Condvar::new(),
        });
        for index in 0..MAX_WORKERS {
            let worker = Arc::clone(&queue);
            let _ = std::thread::Builder::new()
                .name(format!("panel-icon-{index}"))
                .spawn(move || worker_loop(worker));
        }
        queue
    });
    {
        let mut jobs = queue.jobs.lock().unwrap_or_else(|error| error.into_inner());
        jobs.push_back(job);
    }
    queue.ready.notify_one();
}

/// Takes jobs and downloads the pictures one at a time with a shared client.
fn worker_loop(queue: Arc<IconQueue>) {
    loop {
        let job = {
            let mut jobs = queue.jobs.lock().unwrap_or_else(|error| error.into_inner());
            loop {
                if let Some(job) = jobs.pop_front() {
                    break job;
                }
                jobs = queue
                    .ready
                    .wait(jobs)
                    .unwrap_or_else(|error| error.into_inner());
            }
        };
        let result = match http_client() {
            Ok(client) => crate::features::web_image::download_with(PICTURE_DIR, &job.url, client),
            Err(error) => Err(error.to_string()),
        };
        let _ = job.done.send(result.map(|_| ()));
    }
}

/// Looks for the pictures of the groups on disk and starts the missing ones.
///
/// The addresses are checked once and remembered, so calling this again for
/// the same groups does no disk or network work.
pub fn prefetch(cx: &mut App, urls: impl IntoIterator<Item = String>) {
    let mut seen = std::collections::HashSet::new();
    let mut jobs = Vec::new();
    for url in urls {
        let url = url.trim().to_string();
        if url.is_empty() || !seen.insert(url.clone()) {
            continue;
        }
        {
            let state = cx.default_global::<PanelIconState>();
            if !state.needs_load(&url, Instant::now()) {
                continue;
            }
        }
        if let Some(path) = crate::features::icons::cached_picture(&url) {
            cx.default_global::<PanelIconState>()
                .entries
                .insert(url, IconEntry::File(path));
            continue;
        }
        let (tx, rx) = futures::channel::oneshot::channel();
        cx.default_global::<PanelIconState>()
            .entries
            .insert(url.clone(), IconEntry::Pending);
        enqueue(IconJob {
            url: url.clone(),
            done: tx,
        });
        jobs.push((url, rx));
    }
    for (url, rx) in jobs {
        cx.spawn(async move |cx: &mut AsyncApp| {
            let outcome = rx.await;
            cx.update(|cx| {
                let succeeded = matches!(outcome, Ok(Ok(())));
                {
                    let state = cx.default_global::<PanelIconState>();
                    if succeeded {
                        match crate::features::icons::cached_picture(&url) {
                            Some(path) => {
                                state.entries.insert(url.clone(), IconEntry::File(path));
                            }
                            None => {
                                state
                                    .entries
                                    .insert(url.clone(), IconEntry::Failed(Instant::now()));
                            }
                        }
                    } else {
                        state
                            .entries
                            .insert(url.clone(), IconEntry::Failed(Instant::now()));
                    }
                }
                if succeeded {
                    crate::features::panel::notify(cx);
                }
            });
        })
        .detach();
    }
}

/// The picture of a group icon, drawn in the given size.
///
/// A picture that is not on disk yet is a placeholder of the same size; the
/// download was already started by `prefetch`.
pub fn icon(url: Option<&str>, size: f32, cx: &mut App) -> AnyElement {
    let Some(url) = url.filter(|url| !url.is_empty()) else {
        return spacer(size);
    };
    let file = {
        let state = cx.default_global::<PanelIconState>();
        match state.entries.get(url) {
            Some(IconEntry::File(path)) => Some(path.clone()),
            _ => None,
        }
    };
    let Some(path) = file else {
        return placeholder(size, cx);
    };
    if url.ends_with(".svg") {
        if let Some(image) = drawn_svg(url, &path, size, cx) {
            return img(ImageSource::Render(image))
                .size(px(size))
                .object_fit(ObjectFit::Contain)
                .into_any_element();
        }
        cx.default_global::<PanelIconState>()
            .entries
            .insert(url.to_string(), IconEntry::Failed(Instant::now()));
        return placeholder(size, cx);
    }
    img(path)
        .size(px(size))
        .object_fit(ObjectFit::Contain)
        .into_any_element()
}

/// An empty icon slot for a group that has no icon at all.
fn spacer(size: f32) -> AnyElement {
    div().size(px(size)).flex_shrink_0().into_any_element()
}

/// A quiet placeholder that keeps the row from moving while the icon loads.
fn placeholder(size: f32, cx: &mut App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let radius = cx.theme().radius;
    div()
        .size(px(size))
        .flex_shrink_0()
        .rounded(radius)
        .bg(muted.opacity(0.18))
        .into_any_element()
}

/// The decoded SVG of an icon, kept for the next frame.
fn drawn_svg(url: &str, path: &Path, size: f32, cx: &mut App) -> Option<Arc<RenderImage>> {
    let key = format!("{url}@{size}");
    if let Some(image) = cx
        .default_global::<PanelIconState>()
        .drawn
        .get(&key)
        .cloned()
    {
        return Some(image);
    }
    let image = draw_svg(path, size, cx)?;
    let state = cx.default_global::<PanelIconState>();
    if !state.drawn.contains_key(&key) {
        while state.drawn.len() >= MAX_DRAWN {
            let Some(oldest) = state.drawn_order.pop_front() else {
                break;
            };
            if state.drawn.remove(&oldest).is_none() {
                continue;
            }
        }
        state.drawn_order.push_back(key.clone());
        state.drawn.insert(key, Arc::clone(&image));
    }
    Some(image)
}

/// Draws an SVG file at twice the shown size, so it stays sharp.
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
    use super::{icon, IconEntry, PanelIconState, RETRY_AFTER};
    use std::path::PathBuf;
    use std::time::{Duration, Instant};

    #[test]
    fn a_failed_icon_is_left_alone_for_a_while() {
        let mut state = PanelIconState::default();
        let now = Instant::now();
        assert!(state.needs_load("https://example.invalid/a.png", now));
        state.entries.insert(
            "https://example.invalid/a.png".to_string(),
            IconEntry::Pending,
        );
        assert!(!state.needs_load("https://example.invalid/a.png", now));
        state.entries.insert(
            "https://example.invalid/a.png".to_string(),
            IconEntry::Failed(now),
        );
        assert!(!state.needs_load("https://example.invalid/a.png", now));
        assert!(state.needs_load(
            "https://example.invalid/a.png",
            now + RETRY_AFTER + Duration::from_secs(1)
        ));
    }

    #[test]
    fn an_icon_that_is_on_disk_needs_no_load() {
        let mut state = PanelIconState::default();
        state.entries.insert(
            "https://example.invalid/a.png".to_string(),
            IconEntry::File(PathBuf::from("a.png")),
        );
        assert!(!state.needs_load("https://example.invalid/a.png", Instant::now()));
    }

    /// The host has no `IconSet`; drawing a missing icon must still work.
    #[gpui_kit::test]
    fn an_icon_without_the_icon_set_still_draws(cx: &mut gpui_kit::TestAppContext) {
        cx.update(|cx| {
            gpui_kit::init(cx);
            let _ = icon(None, 18., cx);
            let _ = icon(Some("https://example.invalid/not-downloaded.png"), 18., cx);
        });
    }
}
