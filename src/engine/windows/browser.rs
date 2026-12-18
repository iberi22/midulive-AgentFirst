//! Browser source: a WebView2 page drawing off-screen, captured with
//! Windows.Graphics.Capture at the source's frame rate.
//!
//! Each source owns a thread: WebView2 and the page's visual belong to the
//! thread that made them, and that thread pumps their messages. The page only
//! draws while something consumes frames (the preview is visible, or there is
//! a stream or a recording). Windows.Graphics.Capture only emits a frame when
//! the page changes, so a still page publishes nothing new.

use super::capture::FrameSlot;
use crate::config::BrowserSource;
use platform::web::{self, Navigation, WebPage};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// How long WebView2 gets to start a page.
const OPEN_TIMEOUT: Duration = Duration::from_secs(20);
/// Wait after a crash before opening the page again.
const CRASH_COOLDOWN: Duration = Duration::from_secs(2);
/// After the first failure, each failure in a row (with no frame drawn in
/// between) waits `RECREATE_EVERY`, doubled per failure, up to `RECREATE_MAX`.
const RECREATE_EVERY: Duration = Duration::from_secs(10);
const RECREATE_MAX: Duration = Duration::from_secs(300);
/// A page that finished loading while something consumes frames should draw
/// its first frame well within this. Past it the source logs once (below):
/// a loaded-but-never-painting page must not fail silently with an empty
/// canvas. Sleeping pages (nothing consuming) are exempt — they draw nothing
/// on purpose.
const NO_FRAME_WARN_AFTER: Duration = Duration::from_secs(5);
/// A navigation that stays pending while something consumes frames for this
/// long is stuck: log it and reopen the page instead of waiting forever.
const NAVIGATE_WARN_AFTER: Duration = Duration::from_secs(10);

/// A browser source capture. Dropping it closes the page.
pub struct BrowserCapture {
    stop: Arc<AtomicBool>,
}

impl BrowserCapture {
    /// `active`: something consumes frames (visible preview or output).
    pub fn start(source: &BrowserSource, slot: Arc<FrameSlot>, active: Arc<AtomicBool>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let (source, thread_stop) = (source.clone(), stop.clone());
        let spawned = std::thread::Builder::new()
            .name("midulive-browser".into())
            .spawn(move || run(&source, &slot, &active, &thread_stop));
        if let Err(e) = spawned {
            log::warn!("Could not start the browser source thread: {e}");
        }
        Self { stop }
    }
}

impl Drop for BrowserCapture {
    fn drop(&mut self) {
        // The thread closes the page itself: it must be closed on its thread.
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// What the log may say about a URL: only its server. Overlay URLs carry
/// their key in the path, the query or the user info, and local paths carry
/// the user's name.
fn host_of(url: &str) -> &str {
    let Some((scheme, rest)) = url.split_once("://") else {
        return "a local page";
    };
    if scheme.eq_ignore_ascii_case("file") {
        return "a local page";
    }
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    authority.rsplit('@').next().unwrap_or_default()
}

/// JavaScript that adds `css` to the page as a style sheet. It runs when the
/// document is created, before `<html>` may exist, so it waits for it.
fn css_script(css: &str) -> String {
    let literal = serde_json::to_string(css).unwrap_or_else(|_| "\"\"".into());
    format!(
        "(function(){{function add(){{var s=document.createElement('style');s.textContent={literal};\
         (document.head||document.documentElement).appendChild(s);}}\
         if(document.documentElement){{add();}}else{{document.addEventListener('DOMContentLoaded',add);}}}})();"
    )
}

/// The WebView2 profile of the browser sources (cookies, local storage).
fn data_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("midulive")
        .join("WebView2")
}

/// Why a page is reopened.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Failure {
    /// WebView2 could not start the page.
    Open,
    /// The page's web process stopped.
    Crash,
    /// The page never loaded.
    Load,
    /// The capture of the page ended (the GPU was replaced).
    Capture,
}

impl Failure {
    fn reason(self) -> &'static str {
        match self {
            Self::Open => "could not open",
            Self::Crash => "had its web process stop",
            Self::Load => "could not load",
            Self::Capture => "lost its capture",
        }
    }

    /// The wait after the first failure in a row.
    fn first_wait(self) -> Duration {
        match self {
            Self::Open | Self::Load => RECREATE_EVERY,
            Self::Crash => CRASH_COOLDOWN,
            Self::Capture => Duration::ZERO,
        }
    }
}

/// The wait before reopening after `failures` earlier failures in a row.
fn retry_delay(failure: Failure, failures: u32) -> Duration {
    if failures == 0 {
        return failure.first_wait();
    }
    let factor = 2u32.saturating_pow(failures - 1);
    RECREATE_EVERY
        .checked_mul(factor)
        .map_or(RECREATE_MAX, |d| d.min(RECREATE_MAX))
}

/// A loaded page consuming frames that has drawn nothing for the grace
/// period in [`NO_FRAME_WARN_AFTER`].
fn frame_starved(loaded_at: Instant, now: Instant) -> bool {
    now.checked_duration_since(loaded_at)
        .is_some_and(|elapsed| elapsed >= NO_FRAME_WARN_AFTER)
}

/// A navigation still pending after [`NAVIGATE_WARN_AFTER`].
fn navigation_stalled(since: Instant, now: Instant) -> bool {
    now.checked_duration_since(since)
        .is_some_and(|elapsed| elapsed >= NAVIGATE_WARN_AFTER)
}

/// An open page and its capture.
struct Open {
    page: WebPage,
    session: platform::capture::Session,
    drew: bool,
    /// When this page was first seen loaded, consuming, and still undrawn.
    loaded_at: Option<Instant>,
    /// The no-frame warning for this page was already logged.
    no_frame_warned: bool,
    /// When navigation was first seen pending while consuming.
    pending_since: Option<Instant>,
    /// The loaded transition for this page was already logged.
    loaded_logged: bool,
}

/// Publishes a captured frame at once, like the macOS browser source. Pages
/// have no presentation clock, and the compositor only drains the scheduled
/// queue for timed captures (screen, camera, video).
fn publish(slot: &FrameSlot, captured: platform::capture::Captured<'_>) {
    match captured {
        platform::capture::Captured::Gpu(buffer) => slot.publish(buffer),
        platform::capture::Captured::Cpu(frame) => {
            let row = frame.width as usize * 4;
            let image = super::devices::bgra_image(frame.width, frame.height, |data, stride| {
                for (y, dst) in data
                    .chunks_exact_mut(stride)
                    .take(frame.height as usize)
                    .enumerate()
                {
                    dst[..row]
                        .copy_from_slice(&frame.data[y * frame.stride..y * frame.stride + row]);
                }
                true
            });
            if let Some(image) = image {
                slot.publish(image);
            }
        }
    }
}

fn open(source: &BrowserSource, url: &str, host: &str) -> Result<Open, String> {
    let (width, height) = (source.width.clamp(16, 4096), source.height.clamp(16, 4096));
    let script = (!source.css.trim().is_empty()).then(|| css_script(&source.css));
    log::info!("The browser source of {host} is opening WebView2 ({width}x{height})");
    let page = match WebPage::open(width, height, &data_dir(), script.as_deref(), OPEN_TIMEOUT) {
        Ok(page) => {
            log::info!("The browser source of {host}: WebView2 opened");
            page
        }
        Err(e) => {
            log::warn!("The browser source of {host}: WebPage::open failed: {e}");
            return Err(e);
        }
    };
    if let Err(e) = page.navigate(url) {
        log::warn!("The browser source of {host}: navigate failed: {e}");
        return Err(format!("could not navigate: {e}"));
    }
    log::info!("The browser source of {host}: page load started");
    let session = match page.capture() {
        Ok(session) => {
            log::info!("The browser source of {host}: capture started");
            session
        }
        Err(e) => {
            log::warn!("The browser source of {host}: capture failed: {e}");
            return Err(e);
        }
    };
    Ok(Open {
        page,
        session,
        drew: false,
        loaded_at: None,
        no_frame_warned: false,
        pending_since: None,
        loaded_logged: false,
    })
}

fn run(source: &BrowserSource, slot: &FrameSlot, active: &AtomicBool, stop: &AtomicBool) {
    let Some(url) = source.resolved_url() else {
        log::warn!("A browser source has no URL; nothing to open");
        return;
    };
    let host = host_of(&url);
    let interval = Duration::from_nanos(1_000_000_000 / u64::from(source.fps.clamp(1, 60)));
    log::info!(
        "The browser source of {host} started ({}x{}, {} fps)",
        source.width.clamp(16, 4096),
        source.height.clamp(16, 4096),
        source.fps.clamp(1, 60)
    );
    let mut current: Option<Open> = None;
    let mut retry_at = Instant::now();
    // Failures in a row with no frame drawn in between.
    let mut failures = 0u32;
    let mut awake = true;
    let mut next = Instant::now();
    while !stop.load(Ordering::Relaxed) {
        // Messages keep the page loading and drawing between ticks.
        next += interval;
        let now = Instant::now();
        if next > now {
            web::wait(next - now);
        } else {
            next = now;
            web::wait(Duration::ZERO);
        }
        let now = Instant::now();

        let Some(open_page) = current.as_mut() else {
            if now < retry_at {
                continue;
            }
            match open(source, &url, host) {
                Ok(opened) => {
                    opened.page.set_visible(awake);
                    current = Some(opened);
                }
                Err(e) => {
                    let wait = retry_delay(Failure::Open, failures);
                    failures = failures.saturating_add(1);
                    retry_at = now + wait;
                    log::warn!(
                        "The browser source of {host} {}, retrying in {}s: {e}",
                        Failure::Open.reason(),
                        wait.as_secs()
                    );
                }
            }
            continue;
        };

        // Without consumers (hidden preview, no output) the page sleeps.
        let consuming = active.load(Ordering::Relaxed);
        if consuming != awake {
            awake = consuming;
            log::info!(
                "The browser source of {host} {}",
                if consuming { "resumed" } else { "is sleeping" }
            );
            open_page.page.set_visible(consuming);
        }

        let navigation = open_page.page.navigation();
        if navigation == Navigation::Loaded && !open_page.loaded_logged {
            open_page.loaded_logged = true;
            log::info!("The browser source of {host} loaded");
        }
        if consuming && !open_page.drew && navigation == Navigation::Pending {
            let since = *open_page.pending_since.get_or_insert(now);
            if navigation_stalled(since, now) {
                log::warn!(
                    "The browser source of {host} is still navigating after {}s: reopening",
                    NAVIGATE_WARN_AFTER.as_secs()
                );
            }
        } else {
            open_page.pending_since = None;
        }
        let stalled = consuming
            && !open_page.drew
            && navigation == Navigation::Pending
            && open_page
                .pending_since
                .is_some_and(|since| navigation_stalled(since, now));

        // Never fail silently: a page that loaded while frames are consumed
        // but never paints leaves an empty canvas with no other trace. Warn
        // once per such page; the clock only runs while loaded, consuming,
        // and undrawn, so a sleeping page never trips it.
        if open_page.drew {
            open_page.loaded_at = None;
        } else if consuming && navigation == Navigation::Loaded {
            let loaded_at = *open_page.loaded_at.get_or_insert(now);
            if !open_page.no_frame_warned && frame_starved(loaded_at, now) {
                open_page.no_frame_warned = true;
                log::warn!(
                    "The browser source of {host} loaded but has not drawn a frame in {}s: \
                     the source will stay empty (WebView2 or GPU capture is not delivering frames)",
                    NO_FRAME_WARN_AFTER.as_secs()
                );
            }
        } else {
            open_page.loaded_at = None;
        }

        // A page that drew keeps showing what it has if a later navigation
        // fails; only one that never drew is reopened.
        let failure = if open_page.page.crashed() {
            Some(Failure::Crash)
        } else if !open_page.drew && (navigation == Navigation::Failed || stalled) {
            Some(Failure::Load)
        } else if !consuming {
            None
        } else {
            match open_page
                .session
                .next_frame(|captured| publish(slot, captured))
            {
                Ok(drawn) => {
                    if drawn && !open_page.drew {
                        log::info!("The browser source of {host} drew its first frame");
                    }
                    open_page.drew |= drawn;
                    None
                }
                Err(_) => Some(Failure::Capture),
            }
        };
        if let Some(failure) = failure {
            if open_page.drew {
                failures = 0;
            }
            let wait = retry_delay(failure, failures);
            failures = failures.saturating_add(1);
            log::warn!(
                "The browser source of {host} {}: reopening in {}s",
                failure.reason(),
                wait.as_secs()
            );
            current = None;
            retry_at = now + wait;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logs_never_keep_an_overlay_key() {
        assert_eq!(
            host_of("https://streamlabs.com/alert-box/v3/SECRET?x=1"),
            "streamlabs.com"
        );
        assert_eq!(
            host_of("https://user:SECRET@host.tv:8080/x"),
            "host.tv:8080"
        );
        assert_eq!(host_of("file:///C:/Users/me/chat.html"), "a local page");
        assert_eq!(host_of(r"C:\Users\me\chat.html"), "a local page");
        assert_eq!(host_of("http://localhost:3000/overlay#k"), "localhost:3000");
    }

    #[test]
    fn css_is_escaped_as_a_js_string() {
        let js = css_script("body { content: \"</style>\" }\n");
        assert!(
            js.contains(r#"s.textContent="body { content: \"</style>\" }\n""#),
            "{js}"
        );
        assert!(js.contains("DOMContentLoaded"), "{js}");
    }

    #[test]
    fn a_loaded_page_is_only_frame_starved_after_the_grace_period() {
        let loaded_at = Instant::now();
        assert!(!frame_starved(loaded_at, loaded_at));
        assert!(!frame_starved(
            loaded_at,
            loaded_at + NO_FRAME_WARN_AFTER - Duration::from_millis(1)
        ));
        assert!(frame_starved(loaded_at, loaded_at + NO_FRAME_WARN_AFTER));
        assert!(frame_starved(
            loaded_at,
            loaded_at + NO_FRAME_WARN_AFTER * 4
        ));
    }

    #[test]
    fn a_pending_navigation_is_only_stalled_after_the_grace_period() {
        let since = Instant::now();
        assert!(!navigation_stalled(since, since));
        assert!(!navigation_stalled(
            since,
            since + NAVIGATE_WARN_AFTER - Duration::from_millis(1)
        ));
        assert!(navigation_stalled(since, since + NAVIGATE_WARN_AFTER));
        assert!(navigation_stalled(since, since + NAVIGATE_WARN_AFTER * 3));
    }

    #[test]
    fn a_captured_frame_is_published_without_the_presentation_queue() {
        let slot = FrameSlot::default();
        let pixels = [0u8; 2 * 2 * 4];
        publish(
            &slot,
            platform::capture::Captured::Cpu(platform::capture::Frame {
                width: 2,
                height: 2,
                stride: 8,
                data: &pixels,
            }),
        );
        let frame = slot.get().expect("the frame is published at once");
        assert_eq!((frame.width(), frame.height()), (2, 2));
    }

    #[test]
    fn failing_pages_back_off_until_one_draws() {
        assert_eq!(retry_delay(Failure::Crash, 0), CRASH_COOLDOWN);
        assert_eq!(retry_delay(Failure::Capture, 0), Duration::ZERO);
        assert_eq!(retry_delay(Failure::Load, 0), RECREATE_EVERY);
        assert_eq!(retry_delay(Failure::Open, 0), RECREATE_EVERY);
        for failure in [
            Failure::Open,
            Failure::Crash,
            Failure::Load,
            Failure::Capture,
        ] {
            assert_eq!(retry_delay(failure, 1), RECREATE_EVERY);
            assert_eq!(retry_delay(failure, 2), RECREATE_EVERY * 2);
            assert_eq!(retry_delay(failure, 6), RECREATE_MAX);
            assert_eq!(retry_delay(failure, u32::MAX), RECREATE_MAX);
        }
    }
}
