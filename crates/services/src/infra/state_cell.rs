use std::sync::Arc;
use tokio::sync::watch;

#[derive(Clone)]
pub struct StateCell<T> {
    tx: watch::Sender<Arc<T>>,
}

impl<T> StateCell<T> {
    pub fn new(initial: T) -> Self {
        let (tx, _) = watch::channel(Arc::new(initial));
        Self { tx }
    }

    pub fn from_arc(initial: Arc<T>) -> Self {
        let (tx, _) = watch::channel(initial);
        Self { tx }
    }

    pub fn get(&self) -> Arc<T> {
        self.tx.borrow().clone()
    }

    pub fn set_unchecked(&self, value: T) {
        self.tx.send_replace(Arc::new(value));
    }

    pub fn subscribe(&self) -> watch::Receiver<Arc<T>> {
        self.tx.subscribe()
    }
}

impl<T: PartialEq> StateCell<T> {
    pub fn set(&self, value: T) -> bool {
        if **self.tx.borrow() == value {
            return false;
        }
        self.tx.send_replace(Arc::new(value));
        true
    }
}

impl<T: Clone + PartialEq> StateCell<T> {
    pub fn update(&self, mutate: impl FnOnce(&mut T)) -> bool {
        let current = self.get();
        let mut next = (*current).clone();
        mutate(&mut next);
        if *current == next {
            return false;
        }
        self.tx.send_replace(Arc::new(next));
        true
    }
}

impl<T: Default> Default for StateCell<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn deduplicates_unchanged_sets_and_delivers_latest_state() {
        let cell = StateCell::new(10_u32);
        let mut rx = cell.subscribe();

        assert_eq!(*cell.get(), 10);
        assert!(!cell.set(10));
        assert!(!rx.has_changed().expect("watch open"));

        assert!(cell.set(20));
        assert!(rx.has_changed().expect("watch open"));
        rx.changed().await.expect("receive update");
        assert_eq!(**rx.borrow(), 20);

        assert!(!cell.update(|val| *val = 20));
        assert!(cell.update(|val| *val += 5));
        rx.changed().await.expect("receive update");
        assert_eq!(**rx.borrow(), 25);

        drop(rx);
        assert!(cell.set(30));
        assert_eq!(*cell.get(), 30);
        assert!(cell.update(|val| *val += 1));
        assert_eq!(*cell.get(), 31);
    }
}
