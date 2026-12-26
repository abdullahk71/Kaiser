//! Caching, with a made up resolver.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use kaiser_api::model::Stream;
use kaiser_api::stream::{Resolving, StreamCache, StreamResolver};
use kaiser_api::{Client, Error};

#[derive(Default)]
struct Fake {
    calls: AtomicUsize,
}

fn stream(expires_at: Option<u64>) -> Stream {
    Stream {
        url: "https://example.invalid/".into(),
        itag: 140,
        container: "m4a".into(),
        codec: None,
        bitrate: None,
        content_length: None,
        expires_at,
        user_agent: None,
    }
}

impl StreamResolver for Fake {
    fn resolve<'a>(&'a self, _: &'a str) -> Resolving<'a> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Ok(stream(None)) })
    }
}

const ID: &str = "khnokW3Mw24";

#[tokio::test]
async fn client_remembers_streams_until_told_otherwise() {
    let resolver = Arc::new(Fake::default());
    let client = Client::new().unwrap().with_resolver(resolver.clone());
    client.stream(ID).await.unwrap();
    client.stream(ID).await.unwrap();
    assert_eq!(resolver.calls.load(Ordering::SeqCst), 1);
    client.forget_stream(ID);
    client.stream(ID).await.unwrap();
    assert_eq!(resolver.calls.load(Ordering::SeqCst), 2);
}

#[tokio::test]
async fn a_known_stream_is_given_without_asking() {
    let resolver = Arc::new(Fake::default());
    let client = Client::new().unwrap().with_resolver(resolver.clone());
    assert!(client.known_stream(ID).is_none());
    client.stream(ID).await.unwrap();
    assert!(client.known_stream(ID).is_some());
    client.forget_stream(ID);
    assert!(client.known_stream(ID).is_none());
    assert_eq!(resolver.calls.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn expired_urls_and_failures_are_looked_up_again() {
    let cache = StreamCache::default();
    let calls = AtomicUsize::new(0);
    let soon = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
        + 5;
    for _ in 0..2 {
        cache
            .get_or_resolve(ID, async {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok(stream(Some(soon)))
            })
            .await
            .unwrap();
    }
    assert_eq!(calls.load(Ordering::SeqCst), 2);

    let failed = cache
        .get_or_resolve("other", async { Err(Error::Unplayable("x".into())) })
        .await;
    assert!(failed.is_err());
    let retried = cache
        .get_or_resolve("other", async { Ok(stream(None)) })
        .await;
    assert!(retried.is_ok());
}

#[tokio::test]
async fn a_stream_found_elsewhere_is_not_asked_for_again() {
    let resolver = Arc::new(Fake::default());
    let client = Client::new().unwrap().with_resolver(resolver.clone());
    client.keep_stream(ID, stream(None));
    client.stream(ID).await.unwrap();
    assert_eq!(resolver.calls.load(Ordering::SeqCst), 0);
    // An expired one is no use.
    client.keep_stream(ID, stream(Some(1)));
    client.stream(ID).await.unwrap();
    assert_eq!(resolver.calls.load(Ordering::SeqCst), 1);
}
