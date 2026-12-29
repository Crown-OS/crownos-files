//! Zooming the files and folders: a step of the view showing, then the cursor back in view.

use crownui::prelude::{Cx, Runtime};

use crate::{state::Store, util::zoom::Zoom};

/// Moves the zoom of the view showing by `change`; the cursor is scrolled into view once the
/// view has laid out its new cell size.
pub fn zoom_by(runtime: &mut Runtime, store: Store, change: fn(Zoom) -> Zoom) {
    let signal = store.zoom_signal(runtime);
    let zoom = signal.get(runtime);
    let next = change(zoom);
    if next == zoom {
        return;
    }
    if store.count.get(runtime) > 0 {
        store.zoomed.update(runtime, |zoomed| *zoomed = true);
    }
    signal.set(runtime, next);
}

/// Scrolls the cursor into view after a zoom step, when the content has its new size.
pub fn follow_zoom(cx: &mut Cx, store: Store) {
    cx.effect(move |runtime| {
        store.scroll.content_size().get(runtime);
        if store.zoomed.update(runtime, std::mem::take) {
            let cursor = store.folder.with(runtime, |folder| folder.cursor());
            store.scroll.ensure_visible(runtime, cursor);
        }
    });
}
