//! Keeping hold of a visitor. YouTube counts how often new ones arrive, and
//! turns a network away that brings too many, so one is kept for as long as it
//! is answered, and a doubted one until there is another to take its place.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::Mutex;

use crate::{Error, Result};

/// How long nothing new is asked for after being told to slow down.
const PAUSE: Duration = Duration::from_secs(120);
/// How many new visitors there may be in a minute. A doubted one is replaced
/// at once, which is what gets the song playing, but not without end.
const A_MINUTE: usize = 5;

pub struct Keeper<T> {
    a_minute: usize,
    /// Held across the request, so that songs asked for together share it.
    held: Mutex<Held<T>>,
}

struct Held<T> {
    visitor: Option<Arc<T>>,
    doubted: bool,
    /// When each of the last minute's visitors came.
    arrived: Vec<Instant>,
    refused: Option<Instant>,
}

impl<T> Default for Keeper<T> {
    fn default() -> Self {
        Self::allowing(A_MINUTE)
    }
}

impl<T> Keeper<T> {
    fn allowing(a_minute: usize) -> Self {
        Self {
            a_minute,
            held: Mutex::new(Held {
                visitor: None,
                doubted: false,
                arrived: Vec::new(),
                refused: None,
            }),
        }
    }

    /// The visitor to use, getting one with `introduce` if need be.
    pub async fn get(&self, introduce: impl Future<Output = Result<T>>) -> Result<Arc<T>> {
        let mut held = self.held.lock().await;
        let resting = held.refused.is_some_and(|at| at.elapsed() < PAUSE);
        held.arrived
            .retain(|at| at.elapsed() < Duration::from_secs(60));
        let spent = held.arrived.len() >= self.a_minute;
        match &held.visitor {
            Some(visitor) if !held.doubted || resting || spent => return Ok(visitor.clone()),
            None if resting => return Err(Error::Throttled),
            _ => {}
        }
        match introduce.await {
            Ok(new) => {
                let new = Arc::new(new);
                held.visitor = Some(new.clone());
                held.doubted = false;
                held.arrived.push(Instant::now());
                Ok(new)
            }
            Err(error) => {
                if matches!(error, Error::Throttled) {
                    held.refused = Some(Instant::now());
                }
                // A doubted visitor is better than none.
                held.visitor.clone().ok_or(error)
            }
        }
    }

    /// Have another one the next time, unless another song already has.
    pub async fn doubt(&self, old: &Arc<T>) {
        let mut held = self.held.lock().await;
        if held
            .visitor
            .as_ref()
            .is_some_and(|now| Arc::ptr_eq(now, old))
        {
            held.doubted = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn new(n: u32) -> Result<u32> {
        Ok(n)
    }

    async fn turned_away() -> Result<u32> {
        Err(Error::Throttled)
    }

    #[tokio::test]
    async fn one_visitor_is_kept_until_it_is_doubted() {
        let keeper = Keeper::allowing(10);
        let first = keeper.get(new(1)).await.unwrap();
        assert_eq!(*keeper.get(new(2)).await.unwrap(), 1);
        keeper.doubt(&first).await;
        assert_eq!(*keeper.get(new(3)).await.unwrap(), 3);
        // Doubting the one already replaced changes nothing.
        keeper.doubt(&first).await;
        assert_eq!(*keeper.get(new(4)).await.unwrap(), 3);
    }

    #[tokio::test]
    async fn turned_away_the_old_one_stays_and_no_more_is_asked() {
        let keeper = Keeper::allowing(10);
        let first = keeper.get(new(1)).await.unwrap();
        keeper.doubt(&first).await;
        assert_eq!(*keeper.get(turned_away()).await.unwrap(), 1);
        // Resting: a new one is not asked for, though it would be had.
        assert_eq!(*keeper.get(new(2)).await.unwrap(), 1);
    }

    #[tokio::test]
    async fn only_so_many_new_visitors_in_a_minute() {
        let keeper = Keeper::allowing(2);
        let first = keeper.get(new(1)).await.unwrap();
        keeper.doubt(&first).await;
        // Replaced at once, the first time.
        let second = keeper.get(new(2)).await.unwrap();
        assert_eq!(*second, 2);
        keeper.doubt(&second).await;
        assert_eq!(*keeper.get(new(3)).await.unwrap(), 2);
    }

    #[tokio::test]
    async fn turned_away_with_nobody_says_so_and_rests() {
        let keeper = Keeper::<u32>::default();
        let said = keeper.get(turned_away()).await;
        assert!(matches!(said, Err(Error::Throttled)));
        assert!(matches!(keeper.get(new(1)).await, Err(Error::Throttled)));
    }
}
