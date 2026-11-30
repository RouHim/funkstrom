use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use tokio::sync::Notify;

/// Who is listening to one stream.
///
/// The count and the wake-up travel together because the encoder's idle gate
/// needs both: it pauses when the count reaches zero and resumes when the
/// first listener arrives. One value per stream, so a listener on one stream
/// never keeps another stream's encoder awake.
#[derive(Clone, Default)]
pub struct Listeners {
    count: Arc<AtomicUsize>,
    notify: Arc<Notify>,
}

impl Listeners {
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers a listener for as long as the guard lives.
    ///
    /// Notifies only on the transition from zero, which is what an idle
    /// encoder waits for.
    pub fn acquire(&self) -> ListenerGuard {
        let was_empty = self.count.fetch_add(1, Ordering::SeqCst) == 0;
        if was_empty {
            self.notify.notify_one();
        }
        ListenerGuard {
            count: Arc::clone(&self.count),
        }
    }

    /// Number of listeners currently connected to this stream.
    pub fn count(&self) -> usize {
        self.count.load(Ordering::SeqCst)
    }

    /// Resolves when the first listener connects.
    pub async fn wait_for_first_listener(&self) {
        self.notify.notified().await;
    }
}

/// Decrements the listener count when the connection ends.
pub struct ListenerGuard {
    count: Arc<AtomicUsize>,
}

impl Drop for ListenerGuard {
    fn drop(&mut self) {
        self.count.fetch_sub(1, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    #[test]
    fn given_new_listeners_when_counted_then_zero() {
        assert_eq!(Listeners::new().count(), 0);
    }

    #[test]
    fn given_guard_when_created_then_counts_one_listener() {
        let listeners = Listeners::new();
        let _guard = listeners.acquire();
        assert_eq!(listeners.count(), 1);
    }

    #[test]
    fn given_guard_when_dropped_then_count_returns_to_zero() {
        let listeners = Listeners::new();
        let guard = listeners.acquire();
        drop(guard);
        assert_eq!(listeners.count(), 0);
    }

    #[test]
    fn given_two_guards_when_one_dropped_then_count_reflects_the_other() {
        let listeners = Listeners::new();
        let first = listeners.acquire();
        let _second = listeners.acquire();
        assert_eq!(listeners.count(), 2);

        drop(first);
        assert_eq!(listeners.count(), 1);
    }

    #[tokio::test]
    async fn given_no_listeners_when_first_connects_then_idle_encoder_is_woken() {
        let listeners = Listeners::new();
        let _guard = listeners.acquire();

        tokio::time::timeout(
            Duration::from_millis(100),
            listeners.wait_for_first_listener(),
        )
        .await
        .expect("the first listener must wake an idle encoder");
    }

    #[tokio::test]
    async fn given_existing_listener_when_another_connects_then_encoder_is_not_woken() {
        let listeners = Listeners::new();
        let _first = listeners.acquire();
        listeners.wait_for_first_listener().await;

        let _second = listeners.acquire();
        let woken = tokio::time::timeout(
            Duration::from_millis(50),
            listeners.wait_for_first_listener(),
        )
        .await;

        assert!(
            woken.is_err(),
            "a second listener must not wake an encoder that is already running"
        );
    }
}
