use std::path::Path;

use launcher_core::{
    causes::with_causes,
    files::{blocking_or_none, size_of},
};
use serde::Serialize;

use crate::{
    carry::{CARRY_FILE, SAVES},
    error::{blocking, InstallError},
    history::{DownloadAction, DownloadItem, DownloadKind},
    installer::{Installer, Step, Stop},
    installers::Installers,
    instance::{Instance, INSTANCE_FILE},
    pack::{self, ADDING_FILE},
};

const BACKUPS: &str = "backups";
const NOT_COPIED: [&str; 3] = [INSTANCE_FILE, ADDING_FILE, CARRY_FILE];
const WORLDS: [&str; 2] = [SAVES, BACKUPS];

/// What a copy of an instance would be, for the player to decide on before it is made.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct DuplicateOffer {
    /// The first name no instance has, counted up from the instance's own, like `Createrington (2)`.
    pub name: String,
    /// What the worlds and their backups take, in bytes.
    pub worlds_size: u64,
}

impl Installers {
    /// What a copy of `instance` would be called, and what its worlds take, which the copy can leave behind.
    pub async fn duplicate_offer(
        &self,
        instance: &Instance,
    ) -> Result<DuplicateOffer, InstallError> {
        instance.usable()?;
        let name = self.shared.instances.free_name(&instance.name).await?;
        let folder = instance.folder().to_owned();
        let worlds_size = blocking_or_none("measuring the worlds of an instance", move || {
            WORLDS.iter().map(|held| size_of(&folder.join(held))).sum()
        })
        .await
        .unwrap_or(0);
        Ok(DuplicateOffer { name, worlds_size })
    }

    /// A new instance that holds what `instance` holds: its modpack as it is installed, with the content the player added and what is switched off, the config, the instance's own options and everything else in its game folder, under `name`, which the copy keeps. An empty name is the one `duplicate_offer` gives. The worlds and their backups come along when `worlds` says so. Nothing is downloaded: the copy counts as installed as the original does. The copy is the run of the new instance, listed with its progress, and the original shows the same progress and takes no other run meanwhile; either one can be asked to stop it. The files of the folder itself, the modpack record and the pack file among them, are copied before its folders. A copy that fails or is stopped takes the new instance away again before its run ends, so no list shows it afterwards, and one the launcher does not see the end of is removed at the next start. Refused while a run of the original is on, and for an instance a newer launcher made; that no game runs in the original is the caller's to check.
    pub async fn duplicate(
        &self,
        instance: &Instance,
        name: &str,
        worlds: bool,
    ) -> Result<Instance, InstallError> {
        instance.usable()?;
        let original = self.of(instance);
        let (running, _) = original.begin(Stop::Possible)?;
        original.update_step(Some(Step::Import));
        let copied = self.copy_of(instance, &original, name, worlds).await;
        original.end(running);
        match &copied {
            Ok(copy) => log::info!(
                "the instance {} is a copy of the instance {}",
                copy.id,
                instance.id
            ),
            Err(InstallError::Cancelled) => {
                log::info!("the copy of the instance {} was cancelled", instance.id)
            }
            Err(error) => log::error!(
                "the instance {} could not be copied: {}",
                instance.id,
                with_causes(error)
            ),
        }
        copied
    }

    async fn copy_of(
        &self,
        instance: &Instance,
        original: &Installer,
        name: &str,
        worlds: bool,
    ) -> Result<Instance, InstallError> {
        let instances = &self.shared.instances;
        let name = match name.trim() {
            "" => instances.free_name(&instance.name).await?,
            name => name.to_owned(),
        };
        let copy = instances.create_copy(instance, &name).await?;
        let filled = fill(original, &self.of(&copy), worlds).await;
        if filled.is_err() {
            self.installers().remove(&copy.id);
        }
        filled.map(|()| copy)
    }
}

async fn fill(original: &Installer, copy: &Installer, worlds: bool) -> Result<(), InstallError> {
    let (running, progress) = copy.begin(Stop::Possible)?;
    original.show_progress(&progress);
    let from = original.instance.folder();
    let folder = copy.instance.folder();
    let adding = folder.join(ADDING_FILE);
    let copying = async {
        tokio::fs::write(&adding, b"")
            .await
            .map_err(InstallError::Disk)?;
        let (name, icon_url) = copy.instance.shown_now().await;
        let (copied, _) = original.instance.shown_now().await;
        let item = DownloadItem {
            kind: DownloadKind::Other,
            action: DownloadAction::Install,
            name,
            file: format!("A copy of {copied}"),
            icon_url,
        };
        copy.declare_shown(vec![item], false).await;
        copy.update_step(Some(Step::Import));
        let entries = entries_of(from, worlds).await?;
        copy.carrying().copy_all(from, &entries, &progress).await?;
        tokio::fs::remove_file(&adding)
            .await
            .map_err(InstallError::Disk)
    };
    let filled = tokio::select! {
        biased;
        () = original.stop_asked() => Err(InstallError::Cancelled),
        filled = copy.unless_cancelled(copying) => filled,
    };
    if filled.is_err() {
        let _ = copy.pass_the_last_stop();
        copy.update_step(Some(Step::Remove));
        if let Err(removal) = pack::remove(folder).await {
            log::warn!(
                "the instance {} that was not copied to the end stays: {}",
                copy.instance.id,
                with_causes(&removal)
            );
        }
    }
    copy.finish(running, filled).await
}

async fn entries_of(folder: &Path, worlds: bool) -> Result<Vec<String>, InstallError> {
    let folder = folder.to_owned();
    blocking(move || {
        let mut entries = Vec::new();
        for entry in std::fs::read_dir(&folder).map_err(InstallError::Disk)? {
            let entry = entry.map_err(InstallError::Disk)?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let left_out = is_among(&NOT_COPIED, &name) || (!worlds && is_among(&WORLDS, &name));
            if !left_out {
                let is_folder = entry.file_type().map_err(InstallError::Disk)?.is_dir();
                entries.push((is_folder, name));
            }
        }
        entries.sort();
        Ok(entries.into_iter().map(|(_, name)| name).collect())
    })
    .await
}

fn is_among(names: &[&str], name: &str) -> bool {
    names.iter().any(|one| one.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests;
