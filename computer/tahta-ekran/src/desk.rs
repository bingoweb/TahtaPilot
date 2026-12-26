//! The dashboard (`ui/`), in a web view of its own on the window. It reaches
//! nothing but this program: its files are built into it, and what it asks
//! comes as messages. Elsewhere than on Windows there is none, and the window
//! shows only the board's screen.

use std::path::PathBuf;

use winit::window::Window;

use crate::rfb::Rect;

/// What the dashboard tells the window.
#[derive(Debug, PartialEq, Eq)]
#[cfg_attr(not(windows), expect(dead_code, reason = "there is no dashboard"))]
pub enum Said {
    /// A message, as JSON.
    Message(String),
    /// Files are held over it, or no longer.
    Held(bool),
    Dropped(Vec<PathBuf>),
}

/// Makes a JPEG of the board's screen now.
pub type Look = Box<dyn Fn() -> Option<Vec<u8>> + Send + Sync>;

#[cfg(windows)]
mod view {
    use std::{borrow::Cow, path::PathBuf};

    use wry::{
        DragDropEvent, NewWindowResponse, WebContext, WebView, WebViewBuilder,
        WebViewBuilderExtWindows as _,
        dpi::{PhysicalPosition, PhysicalSize},
        http::{Request, Response, header::CONTENT_TYPE},
    };

    use super::{Look, Rect, Said, Window};
    use crate::log;

    include!(concat!(env!("OUT_DIR"), "/ui.rs"));

    const ADDRESS: &str = "http://tahta.localhost/";
    const PICTURE: &str = "/ekran.jpg";

    pub struct Desk {
        view: WebView,
        _context: WebContext,
        at: Option<Rect>,
    }

    fn bounds(at: Rect) -> wry::Rect {
        let n = |n: usize| u32::try_from(n).unwrap_or(0);
        wry::Rect {
            position: PhysicalPosition::new(n(at.x), n(at.y)).into(),
            size: PhysicalSize::new(n(at.w), n(at.h)).into(),
        }
    }

    /// Its cache and settings; nothing of the board is kept there.
    fn store() -> Option<PathBuf> {
        let base = std::env::var_os("LOCALAPPDATA")?;
        Some(PathBuf::from(base).join("TahtaPilot").join("webview"))
    }

    fn file(path: &str, look: &Look) -> Response<Cow<'static, [u8]>> {
        let path = if path == "/" { "/index.html" } else { path };
        let (kind, body) = if path == PICTURE {
            ("image/jpeg", look().map(Cow::Owned))
        } else {
            let found = FILES.iter().find(|f| f.0 == path);
            let kind = match path.rsplit('.').next() {
                Some("html") => "text/html; charset=utf-8",
                Some("js") => "text/javascript; charset=utf-8",
                Some("css") => "text/css; charset=utf-8",
                Some("svg") => "image/svg+xml",
                Some("webp") => "image/webp",
                Some("woff2") => "font/woff2",
                _ => "application/octet-stream",
            };
            (kind, found.map(|f| Cow::Borrowed(f.1)))
        };
        let status = if body.is_some() { 200 } else { 404 };
        Response::builder()
            .status(status)
            .header(CONTENT_TYPE, kind)
            .header("Cache-Control", "no-store")
            .header("X-Content-Type-Options", "nosniff")
            .body(body.unwrap_or_default())
            .unwrap_or_default()
    }

    impl Desk {
        pub fn open(
            window: &Window,
            look: Look,
            tell: impl Fn(Said) + Clone + 'static,
        ) -> Option<Self> {
            let mut context = WebContext::new(store());
            let dropped = tell.clone();
            let view = WebViewBuilder::new_with_web_context(&mut context)
                .with_background_color((0x15, 0x18, 0x1B, 0xFF))
                .with_custom_protocol("tahta".to_owned(), move |_, asked: Request<Vec<u8>>| {
                    file(asked.uri().path(), &look)
                })
                .with_ipc_handler(move |asked| {
                    if asked.uri().to_string().starts_with(ADDRESS) {
                        tell(Said::Message(asked.into_body()));
                    }
                })
                .with_drag_drop_handler(move |event| {
                    match event {
                        DragDropEvent::Enter { .. } => dropped(Said::Held(true)),
                        DragDropEvent::Leave => dropped(Said::Held(false)),
                        DragDropEvent::Drop { paths, .. } => dropped(Said::Dropped(paths)),
                        _ => {}
                    }
                    true
                })
                // It never leaves its own pages.
                .with_navigation_handler(|to| {
                    to.starts_with(ADDRESS) || to.starts_with("tahta://localhost/")
                })
                .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
                .with_general_autofill_enabled(false)
                .with_browser_accelerator_keys(false)
                .with_devtools(cfg!(debug_assertions))
                .with_focused(false)
                .with_bounds(bounds(Rect {
                    x: 0,
                    y: 0,
                    w: window.inner_size().width as usize,
                    h: window.inner_size().height as usize,
                }))
                .with_url("tahta://localhost/")
                .build_as_child(window);
            match view {
                Ok(view) => Some(Self {
                    view,
                    _context: context,
                    at: None,
                }),
                Err(e) => {
                    log::write(&format!("no dashboard: {e}"));
                    None
                }
            }
        }

        /// Puts it there; nowhere without a size. Whether it was away until now.
        pub fn place(&mut self, at: Rect) -> bool {
            if self.at == Some(at) {
                return false;
            }
            let shown = at.w > 0 && at.h > 0;
            let done = if shown {
                let placed = self.view.set_bounds(bounds(at));
                placed.and_then(|()| self.view.set_visible(true))
            } else {
                self.view.set_visible(false)
            };
            if let Err(e) = done {
                log::write(&format!("dashboard not placed: {e}"));
            }
            let before = self.at.replace(at);
            shown && before.is_some_and(|b| b.w == 0 || b.h == 0)
        }

        /// `message` is JSON, and so also a value in its language.
        pub fn tell(&self, message: &str) {
            if let Err(e) = self.view.evaluate_script(&format!("tahta({message})")) {
                log::write(&format!("dashboard not told: {e}"));
            }
        }

        /// The keyboard is the dashboard's, or the window's.
        pub fn focus(&self, own: bool) {
            let _ = if own {
                self.view.focus()
            } else {
                self.view.focus_parent()
            };
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn only_its_own_files_are_served() {
            let look: Look = Box::new(|| Some(vec![0xFF, 0xD8]));
            let page = file("/", &look);
            assert_eq!(page.status(), 200);
            let text = String::from_utf8_lossy(page.body());
            assert!(text.contains("<html lang=\"tr\">"));
            // Nothing in it comes from outside.
            assert!(text.contains("default-src 'none'"));
            assert_eq!(file(PICTURE, &look).body().as_ref(), [0xFF, 0xD8]);
            let none: Look = Box::new(|| None);
            for path in ["/yok", "/../Cargo.toml", PICTURE] {
                assert_eq!(file(path, &none).status(), 404, "{path}");
            }
        }
    }
}

#[cfg(not(windows))]
mod view {
    use super::{Look, Rect, Said, Window};

    pub enum Desk {}

    impl Desk {
        pub fn open(_: &Window, _: Look, _: impl Fn(Said) + Clone + 'static) -> Option<Self> {
            None
        }

        pub fn place(&mut self, _: Rect) -> bool {
            match *self {}
        }

        pub fn tell(&self, _: &str) {
            match *self {}
        }

        pub fn focus(&self, _: bool) {
            match *self {}
        }
    }
}

pub use view::Desk;
