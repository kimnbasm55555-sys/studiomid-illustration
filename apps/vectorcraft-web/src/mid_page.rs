//! studioMID: the exchange with the MID page that hosts the app (`vectorcraft_ui_egui::mid_host`). The page's
//! script queues its messages, as JSON texts, in `window.__midInbox` and wakes the app with `window.__midWake()`;
//! the app posts its own through `window.__midPost(text)`. Outside the MID page none of these exist and nothing
//! happens.

use std::cell::RefCell;

use js_sys::{Array, Function, Reflect};
use vectorcraft_ui_egui::VectorcraftApp;
use vectorcraft_ui_egui::mid_host;
use wasm_bindgen::JsCast as _;
use wasm_bindgen::JsValue;
use wasm_bindgen::closure::Closure;

thread_local! {
    /// The context `__midWake` repaints: the current runner's (a graphics restart makes a new one).
    static CTX: RefCell<Option<egui::Context>> = const { RefCell::new(None) };
    /// `__midWake` is set on the window.
    static WAKE_SET: RefCell<bool> = const { RefCell::new(false) };
}

/// Takes the page's messages, places the pictures it sent and posts the app's messages to it. Runs every frame.
pub(crate) fn exchange(ctx: &egui::Context, app: &mut VectorcraftApp) {
    let Some(window) = web_sys::window() else { return };
    CTX.with(|c| *c.borrow_mut() = Some(ctx.clone()));
    WAKE_SET.with(|set| {
        if !*set.borrow() {
            let wake = Closure::<dyn Fn()>::new(|| CTX.with(|c| c.borrow().as_ref().map(egui::Context::request_repaint)).unwrap_or(()));
            if Reflect::set(&window, &JsValue::from_str("__midWake"), wake.as_ref()).is_ok() {
                wake.forget();
                *set.borrow_mut() = true;
            }
        }
    });
    if let Ok(inbox) = Reflect::get(&window, &JsValue::from_str("__midInbox"))
        && let Some(inbox) = inbox.dyn_ref::<Array>()
        && inbox.length() > 0
    {
        let texts: Vec<String> = inbox.iter().filter_map(|v| v.as_string()).collect();
        inbox.set_length(0);
        for text in texts {
            mid_host::receive(&text);
        }
        ctx.request_repaint();
    }
    if mid_host::has_work() {
        mid_host::pump(app);
    }
    mid_host::sync_favorites(app);
    let out = mid_host::take_outbox();
    if !out.is_empty()
        && let Ok(post) = Reflect::get(&window, &JsValue::from_str("__midPost"))
        && let Some(post) = post.dyn_ref::<Function>()
    {
        for text in out {
            if let Err(e) = post.call1(&JsValue::NULL, &JsValue::from_str(&text)) {
                log::warn!("studiomid: couldn't post to the MID page: {e:?}");
            }
        }
    }
}
