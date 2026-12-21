//! A click or an explicit stop invalidates earlier play promises. Native media
//! events only report what the element is doing and never issue a new request.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum State {
    #[default]
    Paused,
    Starting,
    Playing,
    Failed,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Playback {
    pub state: State,
    revision: u32,
}

impl Playback {
    pub fn request(self, state: State) -> Self {
        Self {
            state,
            revision: self.revision.wrapping_add(1),
        }
    }

    pub fn accepts(self, request: Self) -> bool {
        self.revision == request.revision
    }

    pub fn observe(self, stopped: bool, buffered: bool) -> Self {
        let state = if stopped {
            // A queued pause event after an error must keep the retry label.
            if self.state == State::Failed {
                return self;
            }
            State::Paused
        } else if buffered {
            State::Playing
        } else {
            State::Starting
        };
        Self { state, ..self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_late_promise_cannot_stop_a_retry_or_resume_a_hidden_page() {
        let first = Playback::default().request(State::Starting);
        let cancelled = first.request(State::Paused);
        assert!(!cancelled.accepts(first));
        let retry = cancelled.request(State::Starting);
        assert!(!retry.accepts(first));
        let playing = retry.observe(false, true);
        assert!(playing.accepts(retry));
        assert!(!playing.accepts(first));
        let hidden = playing.request(State::Paused);
        assert!(!hidden.accepts(retry));
    }

    #[test]
    fn native_playback_before_mount_and_a_queued_pause_after_error() {
        let pending = Playback::default().observe(false, false);
        assert_eq!(pending.state, State::Starting);
        let playing = pending.observe(false, true);
        assert_eq!(playing.state, State::Playing);
        let failed = playing.request(State::Failed);
        assert_eq!(failed.observe(true, true).state, State::Failed);
        assert_eq!(playing.observe(true, true).state, State::Paused);
    }
}
