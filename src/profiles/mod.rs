//! Player profiles built from upstream showcase data, one module per game.
//! Fetching and raw caching are shared in [`crate::enka`]; each game owns its own
//! interpretation, database rows and response format.

pub mod gi;
pub mod hsr;
pub mod zzz;

use std::{
    future::Future,
    sync::{Arc, LazyLock},
};

use actix_web::rt;
use anyhow::Result;
use futures::lock::Mutex;
use regex::Regex;

/// Removes the rich-text tags players can put in names and signatures.
pub fn strip_tags(text: &str) -> String {
    static TAGS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"<[^>]*>").unwrap());
    TAGS.replace_all(text, "").into_owned()
}

/// Runs a lookup next to the current request, which only needs the row and not the name.
fn spawn_lookup(uid: i32, lookup: impl Future<Output = Result<()>> + 'static) {
    rt::spawn(async move {
        if let Err(e) = lookup.await {
            warn!(uid, "could not save player name: {e:#}");
        }
    });
}

/// Looks up a name that is still missing when a page is visited. Lookups that arrive while one
/// is running are dropped: a later visit tries again, and a crawler cannot queue up thousands.
fn spawn_visit_lookup(uid: i32, lookup: impl Future<Output = Result<()>> + 'static) {
    static RUNNING: LazyLock<Arc<Mutex<()>>> = LazyLock::new(Arc::default);
    let Some(guard) = RUNNING.try_lock_owned() else {
        return;
    };
    spawn_lookup(uid, async move {
        let _guard = guard;
        lookup.await
    });
}
