use serde::{Deserialize, Serialize};

/// A site the Add content and Add instance windows search. Travels as `curseforge` or `modrinth`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum ContentSite {
    #[default]
    Curseforge,
    Modrinth,
}

/// CurseForge and Modrinth cannot both be hidden: the Add content window needs one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("At least one site must be shown. Adding content needs CurseForge or Modrinth.")]
pub struct SitesHidden;
