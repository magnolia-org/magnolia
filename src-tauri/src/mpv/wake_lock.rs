use keepawake::{Builder, KeepAwake};

/// keeps the display on while a video plays.
#[derive(Default)]
pub struct WakeLock {
    lock: Option<KeepAwake>,
}

impl WakeLock {
    pub fn set(&mut self, should_keep_awake: bool) {
        if !should_keep_awake {
            self.lock = None;
        } else if self.lock.is_none() {
            let lock = Builder::default().display(true).idle(false).reason("Playing a video").create();
            self.lock = lock.inspect_err(|e| log::warn!("failed to keep the display on: {e}")).ok();
        }
    }
}
