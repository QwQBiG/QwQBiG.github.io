//! Reader requests share the response body through the last byte.
//! Reserve the URL before spawn_local so events in one turn see the same read.
use crate::payload::{self, Body};
use asyncband::{
    semaphore::{Semaphore, SemaphorePermit},
    singleflight::Group,
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    rc::Rc,
};
use ui::window;
use wasm_bindgen::{JsCast, JsValue, closure::Closure};
use wasm_bindgen_futures::JsFuture;
use web_sys::{
    AbortController, RequestCredentials, RequestInit, RequestMode, RequestRedirect, Response,
};

type Outcome = Result<Body, Failure>;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Failure {
    Unavailable,
    FullPage,
}

impl From<JsValue> for Failure {
    fn from(_: JsValue) -> Self {
        Self::Unavailable
    }
}

const HINT_MS: i32 = 5_000;
const VISIT_MS: i32 = 10_000;

#[derive(Default)]
pub struct Read {
    path: String,
    controller: OnceCell<AbortController>,
    requested: Cell<bool>,
    timer: Cell<Option<(i32, js_sys::Function)>>,
    // A click may reserve this read just before it finishes, but first poll
    // its future after singleflight has already removed the entry.
    completed: OnceCell<Outcome>,
}

#[derive(Default)]
struct Reads {
    group: Group<String, Outcome>,
    // At most two speculative reads and one explicit navigation.
    active: RefCell<Vec<Rc<Read>>>,
}

thread_local! {
    static READS: Rc<Reads> = Rc::default();
}

impl Reads {
    fn find(&self, path: &str) -> Option<Rc<Read>> {
        self.active
            .borrow()
            .iter()
            .find(|r| r.path == path)
            .cloned()
    }

    fn start(&self, path: &str) -> Rc<Read> {
        let read = Rc::new(Read {
            path: path.to_owned(),
            ..Read::default()
        });
        self.active.borrow_mut().push(read.clone());
        read
    }

    fn foreground(&self, path: &str) -> Rc<Read> {
        let read = self.find(path).unwrap_or_else(|| self.start(path));
        // Give a promoted hint the same budget as a fresh click. Repeated
        // clicks still join this request and cannot keep it alive forever.
        if !read.requested.replace(true)
            && let Some((old, callback)) = read.timer.take()
        {
            let id = match schedule(&callback, VISIT_MS) {
                Ok(id) => {
                    window().clear_timeout_with_handle(old);
                    id
                }
                Err(_) => old,
            };
            read.timer.set(Some((id, callback)));
        }
        read
    }

    fn speculative<'a>(
        &self,
        path: &str,
        budget: &'a Semaphore,
    ) -> Option<(Rc<Read>, SemaphorePermit<'a>)> {
        if self.find(path).is_some() {
            return None;
        }
        let permit = budget.try_acquire(1)?;
        Some((self.start(path), permit))
    }

    fn cancel(&self, matches: impl Fn(&Rc<Read>) -> bool) {
        // Detach every cancelled key before aborting. A new A in A → B → A
        // must never join the first A while its fetch promise is settling.
        let cancelled: Vec<_> = self
            .active
            .borrow_mut()
            .extract_if(.., |read| matches(read))
            .collect();
        for read in &cancelled {
            self.group.forget(&read.path);
        }
        for read in cancelled {
            if let Some(controller) = read.controller.get() {
                controller.abort();
            }
        }
    }

    async fn run(&self, read: &Rc<Read>, download: impl Future<Output = Outcome>) -> Outcome {
        if !self.active.borrow().iter().any(|r| Rc::ptr_eq(r, read)) {
            return read
                .completed
                .get()
                .cloned()
                .unwrap_or(Err(Failure::Unavailable));
        }
        self.group
            .work(read.path.clone(), async move || {
                let body = download.await;
                let mut active = self.active.borrow_mut();
                // Only the exact reservation can retire this generation.
                let index = active
                    .iter()
                    .position(|r| Rc::ptr_eq(r, read))
                    .ok_or(Failure::Unavailable)?;
                active.swap_remove(index);
                let _ = read.completed.set(body.clone());
                body
            })
            .await
    }
}

pub fn cancel_other_pages(next: &str, following: Option<&str>) {
    READS.with(|reads| {
        reads.cancel(|read| read.path != next && Some(read.path.as_str()) != following)
    });
}

pub fn foreground(path: &str) -> Rc<Read> {
    READS.with(|reads| reads.foreground(path))
}

pub fn in_flight(path: &str) -> bool {
    READS.with(|reads| reads.find(path).is_some_and(|read| read.in_flight()))
}

pub fn speculative(path: &str) -> Option<(Rc<Read>, SemaphorePermit<'static>)> {
    static BUDGET: Semaphore = Semaphore::new(2);
    READS.with(|reads| reads.speculative(path, &BUDGET))
}

fn schedule(callback: &js_sys::Function, ms: i32) -> Result<i32, JsValue> {
    window().set_timeout_with_callback_and_timeout_and_arguments_0(callback, ms)
}

impl Read {
    /// The browser started this read before the click promoted it.
    pub fn in_flight(&self) -> bool {
        self.controller.get().is_some() && self.completed.get().is_none()
    }

    pub async fn body(self: Rc<Self>) -> Outcome {
        let reads = READS.with(Rc::clone);
        reads.run(&self, self.download()).await
    }

    async fn download(self: &Rc<Self>) -> Outcome {
        // Only the transfer uses the smaller article document. Keep the
        // public path as the singleflight key and history entry.
        let resource = ui::reader_resource(&self.path);
        let article = resource != self.path;
        let controller = AbortController::new()?;
        let options = RequestInit::new();
        if article {
            // Omit can open a second connection even on a cache hit at the edge.
            // Use the browser's same-origin default for static reader.json only.
            options.set_mode(RequestMode::SameOrigin);
            options.set_redirect(RequestRedirect::Manual);
        } else {
            options.set_credentials(RequestCredentials::Omit);
        }
        options.set_signal(Some(&controller.signal()));
        let _ = self.controller.set(controller);

        let read = self.clone();
        let timeout = Closure::once(move || {
            READS.with(|reads| reads.cancel(|active| Rc::ptr_eq(active, &read)));
        });
        let browser = window();
        let callback = timeout.as_ref().unchecked_ref::<js_sys::Function>().clone();
        let budget = if self.requested.get() {
            VISIT_MS
        } else {
            HINT_MS
        };
        self.timer
            .set(Some((schedule(&callback, budget)?, callback)));
        let result = async {
            let response: Response =
                JsFuture::from(browser.fetch_with_str_and_init(&resource, &options))
                    .await?
                    .dyn_into()?;
            if response.status() >= 500 {
                return Err(Failure::Unavailable);
            }
            if !response.ok() || response.redirected() {
                return Err(Failure::FullPage);
            }
            let body = if article {
                response.json()?
            } else {
                response.text()?
            };
            let value = JsFuture::from(body).await.map_err(|error| {
                if error.is_instance_of::<js_sys::SyntaxError>() {
                    Failure::FullPage
                } else {
                    Failure::Unavailable
                }
            })?;
            payload::body(value).ok_or(Failure::FullPage)
        }
        .await;
        if let Some((id, _)) = self.timer.take() {
            browser.clear_timeout_with_handle(id);
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        future::{pending, poll_fn, ready},
        pin::{Pin, pin},
        task::{Context, Poll, Waker},
    };

    fn step<T>(task: Pin<&mut impl Future<Output = T>>) -> Poll<T> {
        task.poll(&mut Context::from_waker(Waker::noop()))
    }

    // Suspend once so the test controls which request settles first.
    async fn delayed(body: &Body) -> Outcome {
        let mut started = false;
        poll_fn(|cx| {
            if started {
                Poll::Ready(Ok(body.clone()))
            } else {
                started = true;
                cx.waker().wake_by_ref();
                Poll::Pending
            }
        })
        .await
    }

    #[test]
    fn repeated_hints_reserve_once_and_full_capacity_never_blocks_a_click() {
        let reads = Reads::default();
        let budget = Semaphore::new(2);
        let (a, permit) = reads.speculative("a", &budget).unwrap();
        assert!(reads.speculative("a", &budget).is_none());
        let _b = reads.speculative("b", &budget).unwrap();
        assert!(reads.speculative("c", &budget).is_none());
        assert!(Rc::ptr_eq(&a, &reads.foreground("a")));
        let c = reads.foreground("c");
        assert_eq!(budget.available_permits(), 0);
        let body = Ok(Rc::new("c".into()));
        assert_eq!(
            step(pin!(reads.run(&c, ready(body.clone())))),
            Poll::Ready(body)
        );
        assert_eq!(
            step(pin!(reads.run(&a, ready(Err(Failure::Unavailable))))),
            Poll::Ready(Err(Failure::Unavailable))
        );
        drop(permit);
        let (retry, _) = reads.speculative("a", &budget).unwrap();
        assert!(!Rc::ptr_eq(&a, &retry));
    }

    #[test]
    fn promoted_read_shares_its_failure_but_a_retry_starts_clean() {
        let reads = Reads::default();
        let budget = Semaphore::new(1);
        let (hint, _permit) = reads.speculative("a", &budget).unwrap();
        assert!(!hint.requested.get());
        let click = reads.foreground("a");
        assert!(hint.requested.get());
        let failure = Err(Failure::FullPage);
        assert_eq!(
            step(pin!(reads.run(&hint, ready(failure.clone())))),
            Poll::Ready(failure.clone())
        );
        assert_eq!(
            step(pin!(reads.run(&click, pending()))),
            Poll::Ready(failure)
        );
        assert!(!Rc::ptr_eq(&hint, &reads.foreground("a")));
    }

    #[test]
    fn click_shares_one_body_even_when_prefetch_finishes_before_its_first_poll() {
        let reads = Reads::default();
        let budget = Semaphore::new(2);
        let (a, _permit) = reads.speculative("a", &budget).unwrap();
        let body = Rc::new("article".into());
        let mut prefetch = pin!(reads.run(&a, delayed(&body)));
        assert!(step(prefetch.as_mut()).is_pending());
        let b = reads.foreground("a");
        let mut click = pin!(reads.run(&b, ready(Err(Failure::Unavailable))));
        assert!(step(click.as_mut()).is_pending());
        let c = reads.foreground("a");
        let late = pin!(reads.run(&c, ready(Err(Failure::Unavailable))));
        for result in [step(prefetch), step(click), step(late)] {
            assert!(matches!(result, Poll::Ready(Ok(text)) if Rc::ptr_eq(&text, &body)));
        }
        assert!(reads.find("a").is_none());
    }

    #[test]
    fn bundled_visit_keeps_the_following_reservation_and_cancels_other_hints() {
        let (following, _permit) = speculative("c").unwrap();
        let (hover, _other) = speculative("hover").unwrap();
        cancel_other_pages("b", Some("c"));
        assert!(Rc::ptr_eq(&following, &foreground("c")));
        assert_eq!(
            step(pin!(hover.body())),
            Poll::Ready(Err(Failure::Unavailable))
        );
        cancel_other_pages("", None);
        assert_eq!(
            step(pin!(following.body())),
            Poll::Ready(Err(Failure::Unavailable))
        );
    }

    #[test]
    fn following_next_preserves_its_read_and_frees_room_for_the_successor() {
        let reads = Reads::default();
        let budget = Semaphore::new(2);
        let (next, permit) = reads.speculative("next", &budget).unwrap();
        let (hover, other) = reads.speculative("hover", &budget).unwrap();
        let body = Rc::new("next article".into());
        let mut lookahead = pin!(reads.run(&next, delayed(&body)));
        assert!(step(lookahead.as_mut()).is_pending());

        reads.cancel(|read| read.path != "next");
        let click = reads.foreground("next");
        assert!(Rc::ptr_eq(&click, &next));
        assert_eq!(
            step(pin!(reads.run(&hover, pending()))),
            Poll::Ready(Err(Failure::Unavailable))
        );
        drop(other);
        assert!(reads.speculative("next", &budget).is_none());
        assert!(matches!(step(lookahead), Poll::Ready(Ok(text)) if Rc::ptr_eq(&text, &body)));
        drop(permit);
        assert!(matches!(
            step(pin!(reads.run(&click, pending()))),
            Poll::Ready(Ok(text)) if Rc::ptr_eq(&text, &body)
        ));
        assert!(reads.speculative("successor", &budget).is_some());
    }

    #[test]
    fn cancelled_generation_cannot_capture_or_retire_a_second_visit() {
        let reads = Reads::default();
        let old = reads.foreground("a");
        let stale = Rc::new("old".into());
        let mut first = pin!(reads.run(&old, delayed(&stale)));
        assert!(step(first.as_mut()).is_pending());

        reads.cancel(|read| read.path != "b");
        let b = reads.foreground("b");
        reads.cancel(|read| read.path != "a");
        let current = reads.foreground("a");
        let fresh = Rc::new("new".into());
        let mut last = pin!(reads.run(&current, delayed(&fresh)));
        assert!(step(last.as_mut()).is_pending());
        // B was cancelled before its first poll, and the first A resolves late.
        assert_eq!(
            step(pin!(reads.run(&b, pending()))),
            Poll::Ready(Err(Failure::Unavailable))
        );
        assert_eq!(step(first), Poll::Ready(Err(Failure::Unavailable)));
        assert!(Rc::ptr_eq(&reads.foreground("a"), &current));
        assert!(matches!(step(last), Poll::Ready(Ok(text)) if Rc::ptr_eq(&text, &fresh)));
        assert!(reads.active.borrow().is_empty());
    }
}
