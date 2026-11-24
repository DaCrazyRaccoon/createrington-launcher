use launcher_api::{ContentKind, ProjectSource, CONTENT_CATEGORIES_MAX};
use serde::Serialize;

/// How far CurseForge counts and pages the results of a search: no further.
pub(crate) const CURSEFORGE_MOST_RESULTS: u32 = 10_000;

/// What a search of one kind on one site can be narrowed by, and where its numbers end. A filter that is not offered is ignored by the site when it is sent all the same.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct FiltersOffered {
    /// The side a mod is for: Modrinth, and only for mods.
    pub environment: bool,
    /// Only Modrinth knows when a project last changed.
    pub updated_within: bool,
    /// Only Modrinth knows a project's license.
    pub license: bool,
    pub open_source: bool,
    /// The loader a modpack runs on: every site, and only for modpacks.
    pub loader: bool,
    /// The Minecraft version a modpack runs on: every site, and only for modpacks.
    pub minecraft_version: bool,
    /// The most categories one search takes; more are left out.
    pub most_categories: u32,
    /// The number the site stops counting results at, so a count that reaches it means that many or more. `None` for a site that counts them all.
    pub most_results: Option<u32>,
}

impl FiltersOffered {
    /// What a search of `kind` on `site` takes.
    pub fn of(site: &ProjectSource, kind: &ContentKind) -> Self {
        let modrinth = *site == ProjectSource::Modrinth;
        let packs = *kind == ContentKind::Modpack;
        Self {
            environment: modrinth && *kind == ContentKind::Mod,
            updated_within: modrinth,
            license: modrinth,
            open_source: modrinth,
            loader: packs,
            minecraft_version: packs,
            most_categories: CONTENT_CATEGORIES_MAX as u32,
            most_results: (*site == ProjectSource::Curseforge).then_some(CURSEFORGE_MOST_RESULTS),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modrinth_narrows_by_more_and_only_mods_have_a_side() {
        let (modrinth, curseforge) = (ProjectSource::Modrinth, ProjectSource::Curseforge);

        let mods = FiltersOffered::of(&modrinth, &ContentKind::Mod);
        assert!(mods.environment && mods.updated_within && mods.license && mods.open_source);
        assert!(!mods.loader && !mods.minecraft_version);
        assert_eq!(mods.most_categories, 10);
        assert_eq!(mods.most_results, None);
        let shaders = FiltersOffered::of(&modrinth, &ContentKind::Shader);
        assert!(!shaders.environment && shaders.license);

        let on_curseforge = FiltersOffered::of(&curseforge, &ContentKind::Mod);
        assert!(!on_curseforge.environment && !on_curseforge.updated_within);
        assert!(!on_curseforge.license && !on_curseforge.open_source);
        assert_eq!(on_curseforge.most_results, Some(10_000));
    }

    #[test]
    fn a_modpack_search_narrows_by_loader_and_game_on_every_site() {
        for site in [ProjectSource::Modrinth, ProjectSource::Curseforge] {
            let packs = FiltersOffered::of(&site, &ContentKind::Modpack);
            assert!(packs.loader && packs.minecraft_version, "{site:?}");
            assert!(!packs.environment);
        }
    }
}
