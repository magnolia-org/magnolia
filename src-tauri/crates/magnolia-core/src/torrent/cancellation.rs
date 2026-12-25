use std::collections::HashMap;
use std::sync::Mutex;
use tokio_util::sync::CancellationToken;

/// one file of a torrent in the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct SessionFile {
    pub session_id: usize,
    pub file_index: usize,
}

/// at most one running task per file, where a newer one ends the one before it.
#[derive(Default)]
pub(super) struct FileTasks {
    tokens: Mutex<HashMap<SessionFile, CancellationToken>>,
}

impl FileTasks {
    /// the token that says when the new task has to stop.
    pub fn replace(&self, file: SessionFile) -> CancellationToken {
        let token = CancellationToken::new();
        if let Some(previous) = self.tokens.lock().unwrap().insert(file, token.clone()) {
            previous.cancel();
        }
        token
    }

    pub fn cancel(&self, file: SessionFile) {
        self.cancel_where(|other| *other == file);
    }

    pub fn cancel_all(&self) {
        self.cancel_where(|_| true);
    }

    pub fn cancel_where(&self, matches: impl Fn(&SessionFile) -> bool) {
        self.tokens.lock().unwrap().retain(|file, token| {
            let cancelled = matches(file);
            if cancelled {
                token.cancel();
            }
            !cancelled
        });
    }
}
