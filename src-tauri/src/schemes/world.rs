use launcher_install::InstanceId;
use launcher_saves::{Saves, SavesFailureKind};
use tauri::{http::StatusCode, AppHandle, Manager};

use super::{instance_of, url, Params, Picture, PNG};

pub(crate) const SCHEME: &str = "world";
const FOLDER: &str = "folder";
const AT: &str = "at";

#[derive(Debug, PartialEq, Eq)]
struct Asked {
    instance: InstanceId,
    folder: String,
}

impl Asked {
    fn read(mut params: Params) -> Result<Self, StatusCode> {
        Ok(Self {
            instance: params.instance()?,
            folder: params.take(FOLDER)?,
        })
    }
}

pub(crate) fn icon_url(instance: &InstanceId, folder: &str, at: u64) -> String {
    url(SCHEME, instance, &[(FOLDER, folder), (AT, &at.to_string())])
}

pub(crate) async fn picture(app: AppHandle, params: Params) -> Result<Picture, StatusCode> {
    let Asked { instance, folder } = Asked::read(params)?;
    let found = instance_of(&app, &instance).await?;
    let saves = app.state::<Saves>();
    match saves.icon(&found, &folder).await {
        Ok(icon) => Ok(Picture::new(icon, PNG)),
        Err(error) => {
            log::debug!("no icon of the world {folder}: {error}");
            Err(match error.kind() {
                SavesFailureKind::UnknownWorld => StatusCode::NOT_FOUND,
                _ => StatusCode::INTERNAL_SERVER_ERROR,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schemes::asked;

    #[test]
    fn the_url_of_an_icon_is_read_back_as_the_world_it_was_made_for() {
        let instance: InstanceId = "rails".parse().unwrap();
        let built = icon_url(&instance, "New World (1) & more?", 1_700_000_000);
        assert_eq!(
            Asked::read(asked(&built)),
            Ok(Asked {
                instance,
                folder: "New World (1) & more?".to_owned(),
            })
        );
        let folderless = asked(&url(SCHEME, &"rails".parse().unwrap(), &[]));
        assert_eq!(Asked::read(folderless), Err(StatusCode::BAD_REQUEST));
    }
}
