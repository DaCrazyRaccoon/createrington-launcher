use launcher_install::{ContentItem, InstanceId};
use tauri::{http::StatusCode, AppHandle};

use super::{instance_of, url as url_of, Params, Picture};

pub(crate) const SCHEME: &str = "logo";
const PATH: &str = "path";
const ENTRY: &str = "entry";
const KEPT_FOR_AN_HOUR: &str = "private, max-age=3600";

#[derive(Debug, PartialEq, Eq)]
struct Asked {
    instance: InstanceId,
    path: String,
    entry: String,
}

impl Asked {
    fn read(mut params: Params) -> Result<Self, StatusCode> {
        Ok(Self {
            instance: params.instance()?,
            path: params.take(PATH)?,
            entry: params.take(ENTRY)?,
        })
    }
}

pub(crate) fn url(instance: &InstanceId, item: &ContentItem) -> Option<String> {
    let entry = item.logo.as_deref()?;
    let params = [(PATH, item.entry.path.as_str()), (ENTRY, entry)];
    Some(url_of(SCHEME, instance, &params))
}

pub(crate) async fn picture(app: AppHandle, params: Params) -> Result<Picture, StatusCode> {
    let Asked {
        instance,
        path,
        entry,
    } = Asked::read(params)?;
    let found = instance_of(&app, &instance).await?;
    found.usable().map_err(|_| StatusCode::NOT_FOUND)?;
    match launcher_install::logo(found.folder(), &path, &entry).await {
        Ok(Some((bytes, media_type))) => {
            Ok(Picture::new(bytes, media_type).cached(KEPT_FOR_AN_HOUR))
        }
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(error) => {
            log::debug!("no logo for {path}: {error}");
            Err(StatusCode::NOT_FOUND)
        }
    }
}

#[cfg(test)]
mod tests {
    use launcher_api::PackFolder;
    use launcher_install::{ContentEntry, ContentOrigin, EntryKind};

    use super::*;
    use crate::schemes::asked;

    fn item(logo: Option<&str>) -> ContentItem {
        ContentItem {
            entry: ContentEntry {
                folder: PackFolder::Mods,
                kind: EntryKind::File,
                name: "create & more.jar".to_owned(),
                path: "mods/create & more.jar".to_owned(),
                size: 1,
                enabled: true,
                origin: ContentOrigin::ByHand,
            },
            title: "Create".to_owned(),
            version: None,
            author: None,
            summary: None,
            icon_url: None,
            logo: logo.map(str::to_owned),
            page_url: None,
        }
    }

    #[test]
    fn the_url_of_a_logo_is_read_back_as_the_file_and_the_entry_inside_it() {
        let instance: InstanceId = "rails".parse().unwrap();
        let built = url(&instance, &item(Some("assets/create/logo #1.png"))).unwrap();
        assert_eq!(
            Asked::read(asked(&built)),
            Ok(Asked {
                instance: instance.clone(),
                path: "mods/create & more.jar".to_owned(),
                entry: "assets/create/logo #1.png".to_owned(),
            })
        );
        assert_eq!(url(&instance, &item(None)), None);
    }
}
