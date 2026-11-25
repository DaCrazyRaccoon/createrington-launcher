use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use launcher_api::{ContentFile, Pack};
use tokio::sync::watch;

use crate::mojang::Releases;

/// What the sources last said, kept for a while and shared by the installers of every instance: the newest release of each of the app's packs, the newest version of each other modpack that runs on a game, and Mojang's list of releases. A Library full of instances, a check on every window focus and the check right before the game ask once a minute per pack, not once per look. While a pack or a version is being asked about, a second asker waits for that answer instead of asking too.
pub(crate) struct Latest {
    fresh_for: Duration,
    packs: Mutex<HashMap<String, (Instant, Pack)>>,
    asking: Mutex<HashMap<String, watch::Receiver<()>>>,
    versions: Mutex<HashMap<String, (Instant, Option<ContentFile>)>>,
    releases: Mutex<Option<(Instant, Releases)>>,
}

impl Latest {
    /// `fresh_for` is how long the word on a pack or a version serves before its source is asked anew.
    pub(crate) fn new(fresh_for: Duration) -> Self {
        Self {
            fresh_for,
            packs: Mutex::default(),
            asking: Mutex::default(),
            versions: Mutex::default(),
            releases: Mutex::default(),
        }
    }

    pub(crate) fn remembered(&self, slug: &str) -> Option<Pack> {
        let packs = self.packs.lock().unwrap_or_else(PoisonError::into_inner);
        let (asked_at, pack) = packs.get(slug)?;
        (asked_at.elapsed() < self.fresh_for).then(|| pack.clone())
    }

    pub(crate) fn remember(&self, slug: &str, pack: &Pack) {
        self.packs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(slug.to_owned(), (Instant::now(), pack.clone()));
    }

    pub(crate) fn remembered_version(&self, key: &str) -> Option<Option<ContentFile>> {
        let versions = self.versions.lock().unwrap_or_else(PoisonError::into_inner);
        let (asked_at, newest) = versions.get(key)?;
        (asked_at.elapsed() < self.fresh_for).then(|| newest.clone())
    }

    pub(crate) fn remember_version(&self, key: &str, newest: &Option<ContentFile>) {
        self.versions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key.to_owned(), (Instant::now(), newest.clone()));
    }

    /// Mojang's releases as last read, and when. The caller decides how old is too old.
    pub(crate) fn remembered_releases(&self) -> Option<(Instant, Releases)> {
        self.releases
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub(crate) fn remember_releases(&self, releases: &Releases) {
        *self.releases.lock().unwrap_or_else(PoisonError::into_inner) =
            Some((Instant::now(), releases.clone()));
    }

    /// Claims the asking about `slug`, or hands out what to wait on while another asker holds it.
    pub(crate) fn ask(&self, slug: &str) -> Result<Asking<'_>, watch::Receiver<()>> {
        let mut asking = self.asking.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(waiting) = asking.get(slug) {
            return Err(waiting.clone());
        }
        let (sender, receiver) = watch::channel(());
        asking.insert(slug.to_owned(), receiver);
        Ok(Asking {
            latest: self,
            slug: slug.to_owned(),
            _sender: sender,
        })
    }
}

#[cfg(test)]
impl Latest {
    /// Makes every word kept on a pack or a version `by` older, as if that much time had passed.
    pub(crate) fn age(&self, by: Duration) {
        let older = |asked_at: &mut Instant| {
            *asked_at = asked_at
                .checked_sub(by)
                .expect("the clock of this computer started longer ago than that");
        };
        let mut packs = self.packs.lock().unwrap_or_else(PoisonError::into_inner);
        packs.values_mut().for_each(|(asked_at, _)| older(asked_at));
        let mut versions = self.versions.lock().unwrap_or_else(PoisonError::into_inner);
        versions
            .values_mut()
            .for_each(|(asked_at, _)| older(asked_at));
    }
}

/// One asking of a source about a pack. Dropping it, with or without an answer, lets the waiters go on.
pub(crate) struct Asking<'a> {
    latest: &'a Latest,
    slug: String,
    _sender: watch::Sender<()>,
}

impl Drop for Asking<'_> {
    fn drop(&mut self) {
        self.latest
            .asking
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.slug);
    }
}
