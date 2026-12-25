//! Both recovery paths use the same two permits as normal preheating.
//! Opening a photo reuses its job or starts a foreground request immediately.
use crate::{animation, photos, preview};
use asyncband::{
    completion::{self, Completer, Completion},
    semaphore::{Semaphore, SemaphorePermit},
};
use js_sys::Reflect;
use std::{
    cell::{Cell, RefCell},
    future::poll_fn,
    pin::pin,
    rc::Rc,
    task::Poll,
};
use ui::{document, listen, window};
use wasm_bindgen::{JsCast, closure::Closure};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{HtmlElement, HtmlImageElement, PageTransitionEvent};

static BACKGROUND: Semaphore = Semaphore::new(2);
const DEADLINE: i32 = 1600;
const TIMEOUT: i32 = 12000;
thread_local! {
    static OPEN: Cell<bool> = const { Cell::new(false) };
    static STOPPED: Cell<bool> = const { Cell::new(false) };
    static OVERDUE: Cell<bool> = const { Cell::new(false) };
}

#[derive(Default)]
pub(super) struct Slot(RefCell<Option<Rc<Job>>>);

struct Job {
    ready: Completion<bool>,
    pending: Cell<Option<Pending>>,
    source: RefCell<String>,
}

struct Pending {
    done: Completer<bool>,
    _permit: Option<SemaphorePermit<'static>>,
    timeout: i32,
    _callback: Closure<dyn Fn()>,
}

impl Slot {
    fn outcome(&self) -> Option<bool> {
        self.0
            .borrow()
            .as_ref()?
            .ready
            .get()
            .map(|r| r == Ok(&true))
    }
    fn job(&self) -> Rc<Job> {
        self.0.borrow().as_ref().unwrap().clone()
    }
}

#[derive(Clone, Copy)]
enum Candidate {
    Wall(usize),
    Full(usize),
}

impl Candidate {
    fn index(self) -> usize {
        match self {
            Self::Wall(i) | Self::Full(i) => i,
        }
    }

    fn parts(self) -> (&'static HtmlImageElement, &'static Slot) {
        let photo = &photos()[self.index()];
        match self {
            Self::Wall(_) => (&photo.thumb, &photo.thumbnail),
            Self::Full(_) => (&photo.full, &photo.preview),
        }
    }

    fn begin(self, permit: Option<SemaphorePermit<'static>>) {
        let (image, slot) = self.parts();
        let (done, ready) = completion::new();
        let callback = Closure::new(move || {
            let (image, slot) = self.parts();
            if matches!(self, Self::Full(_)) {
                let _ = image.remove_attribute("src");
                let _ = image.remove_attribute("srcset");
            }
            self.finish(&slot.job(), false);
        });
        let timeout = window()
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                callback.as_ref().unchecked_ref(),
                TIMEOUT,
            )
            .unwrap_or_default();
        slot.0.replace(Some(Rc::new(Job {
            ready,
            source: RefCell::default(),
            pending: Cell::new(Some(Pending {
                done,
                _permit: permit,
                timeout,
                _callback: callback,
            })),
        })));
        let _ = image.remove_attribute("data-decoded");
    }

    fn request(self, permit: Option<SemaphorePermit<'static>>) {
        self.begin(permit);
        let (image, _) = self.parts();
        // Re-select even if the previous download failed with the same URL.
        if image.has_attribute("src") {
            let _ = image.remove_attribute("src");
            let _ = image.remove_attribute("srcset");
        }
        if let Some(set) = image.get_attribute("data-srcset") {
            image.set_srcset(&set);
        }
        image.set_src(&image.get_attribute("data-gallery-full").unwrap());
    }

    fn watch(self) {
        let (image, _) = self.parts();
        listen(image, "load", move |_| self.decode());
        listen(image, "error", move |_| {
            let (image, slot) = self.parts();
            if STOPPED.get()
                || !image.complete()
                || image.natural_width() > 0
                || !image.has_attribute("src")
            {
                return;
            }
            if slot.outcome().is_some() {
                self.begin(None);
            }
            self.finish(&slot.job(), false);
        });
    }

    fn decode(self) {
        let (image, slot) = self.parts();
        let url = image.current_src();
        if STOPPED.get() || url.is_empty() || !image.complete() || image.natural_width() == 0 {
            return;
        }
        if *slot.job().source.borrow() == url && slot.outcome() != Some(false) {
            return;
        }
        // A responsive candidate may change after rotation, including while
        // another decode is pending. Retain the pending job's waiters.
        if slot.outcome().is_some() {
            self.begin(None);
        }
        let job = slot.job();
        job.source.replace(url.clone());
        spawn_local(async move {
            let ready = !Reflect::get(image, &"decode".into()).is_ok_and(|f| f.is_function())
                || JsFuture::from(image.decode()).await.is_ok();
            if *job.source.borrow() != url || job.ready.get().is_some() {
                return;
            }
            if image.current_src() == url && image.complete() {
                self.finish(&job, ready && image.natural_width() > 0);
            } else {
                // If the user rotates back to this URL, its next load must
                // not be mistaken for the stale decode we just discarded.
                job.source.borrow_mut().clear();
                if image.complete() {
                    self.decode();
                }
            }
        });
    }

    fn finish(self, job: &Rc<Job>, ok: bool) {
        let (image, slot) = self.parts();
        if !slot
            .0
            .borrow()
            .as_ref()
            .is_some_and(|active| Rc::ptr_eq(active, job))
        {
            return;
        }
        let Some(pending) = job.pending.take() else {
            return;
        };
        window().clear_timeout_with_handle(pending.timeout);
        let _ = pending.done.complete(ok);
        drop(pending._permit);
        let photo = &photos()[self.index()];
        if ok {
            let _ = image.set_attribute("data-decoded", "");
        }
        if matches!(self, Self::Wall(_)) {
            if ok {
                let _ = photo.picture.remove_attribute("data-placeholder");
            } else {
                let _ = photo.picture.set_attribute("data-placeholder", "");
            }
        }
        if let Self::Full(index) = self
            && !ok
        {
            preview::lost_candidate(index);
        }
        if !OPEN.get()
            && photos()
                .iter()
                .take(2)
                .all(|p| can_deal(p.thumbnail.outcome(), p.preview.outcome()))
        {
            start_deal();
        }
        pump();
    }
}

// Lower ranks win. A missed entrance deadline only promotes a pending
// thumbnail when speculative downloads are allowed.
fn rank(thumb: Option<bool>, preheat: bool, overdue: bool) -> Option<u8> {
    match thumb {
        Some(false) => Some(0),
        _ if !preheat => None,
        None if overdue => Some(0),
        _ => Some(1),
    }
}

fn pump() {
    if STOPPED.get() || document().hidden() {
        return;
    }
    let preheat = OPEN.get() && ui::can_prefetch(ui::Prefetch::Speculative);
    let overdue = OVERDUE.get();
    while let Some(permit) = BACKGROUND.try_acquire(1) {
        let next = photos()
            .iter()
            .enumerate()
            .filter(|(_, p)| p.preview.0.borrow().is_none())
            .filter_map(|(i, p)| {
                let thumb = p.thumbnail.outcome();
                // A timeout can finish the job while the browser still has a
                // request in flight. Its eventual load/error will pump again.
                if !preheat && thumb == Some(false) && !p.thumb.complete() {
                    return None;
                }
                rank(thumb, preheat, overdue).map(|r| (r, i))
            })
            .min();
        let Some((_, index)) = next else { break };
        Candidate::Full(index).request(Some(permit));
    }
}

// A broken leading thumbnail should give its replacement a chance. When
// both fail, only the inline fallback remains, so there is no reason to wait.
fn can_deal(thumb: Option<bool>, full: Option<bool>) -> bool {
    thumb == Some(true) || full == Some(true) || (thumb == Some(false) && full == Some(false))
}

fn start_deal() {
    if !OPEN.replace(true)
        && let Some(root) = document().document_element()
    {
        // Never deal an invisible frame. Use the tiny inline copy only where
        // the wall candidate is still missing, underneath the entire reveal.
        for p in photos() {
            if p.thumbnail.outcome() != Some(true) {
                let _ = p.picture.set_attribute("data-placeholder", "");
            }
        }
        let _ = root.remove_attribute("data-gallery-entrance");
    }
}

pub(super) fn install(root: HtmlElement) {
    // CSS alone releases the wall if WASM never starts. Do not rewind a
    // visible fallback or hide static photos under reduced motion.
    let first = &photos()[0].card;
    let elapsed = animation::entrance(first)
        .and_then(|a| a.current_time())
        .unwrap_or_default() as i32;
    let waiting = window()
        .get_computed_style(first)
        .ok()
        .flatten()
        .and_then(|s| s.get_property_value("visibility").ok())
        .as_deref()
        == Some("hidden");
    if waiting {
        let _ = root.set_attribute("data-gallery-entrance", "");
        let _ = root.remove_attribute("data-gallery-pending");
        // Reset the delayed CSS animation before even a cached decode can finish.
        let _ = root.offset_width();
    }
    for i in 0..photos().len() {
        Candidate::Full(i).watch();
        let wall = Candidate::Wall(i);
        wall.begin(None);
        wall.watch();
    }
    for (i, photo) in photos().iter().enumerate() {
        if photo.thumb.complete() {
            let wall = Candidate::Wall(i);
            if photo.thumb.natural_width() > 0 {
                wall.decode();
            } else {
                wall.finish(&photo.thumbnail.job(), false);
            }
        }
    }
    let deadline = Closure::once_into_js(|| {
        OVERDUE.set(true);
        start_deal();
        pump();
    });
    let timer = window()
        .set_timeout_with_callback_and_timeout_and_arguments_0(
            deadline.unchecked_ref(),
            (DEADLINE - elapsed).max(0),
        )
        .ok();
    // Keep in-flight jobs and their waiters intact across tab and history
    // changes. Only unstarted candidates can take a new permit on resume.
    listen(&document(), "visibilitychange", |_| pump());
    listen(&window(), "pageshow", |_| pump());
    listen(&window(), "pagehide", move |e| {
        if e.dyn_ref::<PageTransitionEvent>()
            .is_some_and(|e| e.persisted())
        {
            return;
        }
        STOPPED.set(true);
        if let Some(timer) = timer {
            window().clear_timeout_with_handle(timer);
        }
        for p in photos() {
            for slot in [&p.thumbnail, &p.preview] {
                if let Some(job) = slot.0.borrow().as_ref()
                    && let Some(pending) = job.pending.take()
                {
                    window().clear_timeout_with_handle(pending.timeout);
                }
            }
        }
    });
}

pub(super) fn promote(i: usize) {
    let full = Candidate::Full(i);
    let (image, slot) = full.parts();
    let _ = image.set_attribute("fetchpriority", "high");
    if slot.0.borrow().is_none() || slot.outcome() == Some(false) {
        full.request(None);
    } else if slot.outcome() == Some(true) && *slot.job().source.borrow() != image.current_src() {
        full.begin(None);
        full.decode();
    }
}
pub(super) fn release(i: usize) {
    let _ = photos()[i].full.set_attribute("fetchpriority", "low");
}

pub(super) async fn full_ready(i: usize) -> bool {
    photos()[i].preview.job().ready.wait().await == Ok(&true)
}

pub(super) async fn available(i: usize) -> bool {
    let photo = &photos()[i];
    if photo.thumb.complete() && photo.thumb.natural_width() > 0 {
        return true;
    }
    let thumb = photo.thumbnail.job();
    let full = photo.preview.job();
    let mut a = pin!(thumb.ready.wait());
    let mut b = pin!(full.ready.wait());
    poll_fn(|cx| {
        let left = thumb
            .ready
            .get()
            .map_or_else(|| a.as_mut().poll(cx), Poll::Ready);
        let right = full
            .ready
            .get()
            .map_or_else(|| b.as_mut().poll(cx), Poll::Ready);
        match (left, right) {
            (Poll::Ready(Ok(true)), _) | (_, Poll::Ready(Ok(true))) => Poll::Ready(true),
            (Poll::Ready(_), Poll::Ready(_)) => Poll::Ready(false),
            _ => Poll::Pending,
        }
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn lead_frames_wait_for_pixels_or_exhausted_candidates() {
        assert!(!can_deal(None, None));
        assert!(!can_deal(Some(false), None));
        assert!(!can_deal(None, Some(false)));
        assert!(can_deal(Some(true), None));
        assert!(can_deal(Some(false), Some(true)));
        assert!(can_deal(Some(false), Some(false)));
    }

    #[test]
    fn missing_frames_win_without_starting_the_rest_early() {
        assert_eq!(rank(None, false, false), None);
        assert_eq!(rank(Some(true), false, false), None);
        assert_eq!(rank(Some(false), false, false), Some(0));
        assert!(rank(None, true, true) < rank(Some(true), true, true));
        assert_eq!(rank(None, true, false), rank(Some(true), true, false));
    }

    #[test]
    fn constrained_links_only_recover_failed_thumbnails_even_after_the_deadline() {
        for overdue in [false, true] {
            assert_eq!(rank(None, false, overdue), None);
            assert_eq!(rank(Some(true), false, overdue), None);
            assert_eq!(rank(Some(false), false, overdue), Some(0));
        }
    }
}
