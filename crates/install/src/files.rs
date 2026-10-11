use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

use crate::{
    download::{path_key, Download, Hosts},
    error::InstallError,
    hash::Sha1,
    layout::safe_relative,
    marker::InstalledFile,
};

pub(crate) struct Files<'a> {
    shared: &'a Path,
    listed: HashSet<PathBuf>,
    pub downloads: Vec<Download>,
    pub installed: Vec<InstalledFile>,
}

impl<'a> Files<'a> {
    pub(crate) fn new(shared: &'a Path) -> Self {
        Self {
            shared,
            listed: HashSet::new(),
            downloads: Vec::new(),
            installed: Vec::new(),
        }
    }

    pub(crate) fn file(
        &mut self,
        path: String,
        url: String,
        size: u64,
        sha1: Sha1,
    ) -> Result<Option<Download>, InstallError> {
        let target = self
            .shared
            .join(safe_relative(&path).ok_or(InstallError::UnsafePath)?);
        if !self.listed.insert(path_key(&target)) {
            log::warn!("{path} is listed more than once, the first one is used");
            return Ok(None);
        }
        self.installed.push(InstalledFile { path, size, sha1 });
        Ok(Some(Download {
            url,
            hosts: Hosts::Any,
            path: target,
            size,
            sha1,
        }))
    }

    pub(crate) fn add(
        &mut self,
        path: String,
        url: String,
        size: u64,
        sha1: Sha1,
    ) -> Result<(), InstallError> {
        let download = self.file(path, url, size, sha1)?;
        self.downloads.extend(download);
        Ok(())
    }

    pub(crate) fn lists(&self, path: &str) -> bool {
        self.listed.contains(&path_key(&self.shared.join(path)))
    }
}
