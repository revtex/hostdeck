//! Pacing screen update requests: one is out at a time. The next goes after the server
//! answers (at the next tick), or after a while without an answer, in case an answer was empty.
//! Piling requests up makes the server send the same change once per request.

use std::time::{Duration, Instant};

/// How long to wait for an answer before asking again anyway.
const RESEND: Duration = Duration::from_secs(2);

#[derive(Debug, Default)]
pub struct Pacer {
    asked: Option<Instant>,
}

impl Pacer {
    /// Pacing that starts with a request out (vnc-rs asks for the first screen itself).
    pub fn waiting(now: Instant) -> Pacer {
        Pacer { asked: Some(now) }
    }

    /// Whether to ask for an update now; if so, notes that one is out.
    pub fn ask(&mut self, now: Instant) -> bool {
        if self.asked.is_some_and(|at| now.duration_since(at) < RESEND) {
            return false;
        }
        self.asked = Some(now);
        true
    }

    /// The server sent something for the screen.
    pub fn answered(&mut self) {
        self.asked = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_request_is_out_at_a_time() {
        let start = Instant::now();
        let mut pacer = Pacer::default();
        assert!(pacer.ask(start));
        assert!(!pacer.ask(start + Duration::from_millis(40)));
        pacer.answered();
        assert!(pacer.ask(start + Duration::from_millis(80)));
        assert!(!pacer.ask(start + Duration::from_secs(1)));
        assert!(pacer.ask(start + Duration::from_secs(3)));
        assert!(!Pacer::waiting(start).ask(start + Duration::from_millis(40)));
    }
}
