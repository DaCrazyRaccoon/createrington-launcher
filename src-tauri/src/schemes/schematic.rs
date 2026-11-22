use launcher_install::InstanceId;
use launcher_schematics::{Schematic, Schematics, SchematicsFailureKind};
use tauri::{http::StatusCode, AppHandle, Manager};

use super::{instance_of, url, Params, Picture, PNG};

pub(crate) const SCHEME: &str = "schematic";
const KIND: &str = "kind";
const FILE: &str = "file";
const KEY: &str = "key";
const AT: &str = "at";
const THUMBNAIL: &str = "thumbnail";
const ATLAS: &str = "atlas";

#[derive(Debug, PartialEq, Eq)]
enum Wanted {
    Thumbnail { file: String },
    Atlas { key: String },
}

#[derive(Debug, PartialEq, Eq)]
struct Asked {
    instance: InstanceId,
    wanted: Wanted,
}

impl Asked {
    fn read(mut params: Params) -> Result<Self, StatusCode> {
        let instance = params.instance()?;
        let wanted = match params.take(KIND)?.as_str() {
            THUMBNAIL => Wanted::Thumbnail {
                file: params.take(FILE)?,
            },
            ATLAS => Wanted::Atlas {
                key: params.take(KEY)?,
            },
            _ => return Err(StatusCode::BAD_REQUEST),
        };
        Ok(Self { instance, wanted })
    }
}

pub(crate) fn thumbnail_url(instance: &InstanceId, schematic: &Schematic) -> String {
    let at = format!("{}-{}", schematic.modified_at, schematic.bytes);
    let params = [
        (KIND, THUMBNAIL),
        (FILE, schematic.file.as_str()),
        (AT, &at),
    ];
    url(SCHEME, instance, &params)
}

pub(crate) fn atlas_url(instance: &InstanceId, key: &str) -> String {
    url(SCHEME, instance, &[(KIND, ATLAS), (KEY, key)])
}

pub(crate) async fn picture(app: AppHandle, params: Params) -> Result<Picture, StatusCode> {
    let asked = Asked::read(params)?;
    let found = instance_of(&app, &asked.instance).await?;
    let schematics = app.state::<Schematics>();
    let (kind, picture) = match &asked.wanted {
        Wanted::Thumbnail { file } => (THUMBNAIL, schematics.thumbnail(&found, file).await),
        Wanted::Atlas { key } => (ATLAS, schematics.atlas(key).await),
    };
    match picture {
        Ok(Some(bytes)) => Ok(Picture::new(bytes, PNG).for_any_origin()),
        Ok(None) => Err(StatusCode::NOT_FOUND),
        Err(error) => {
            log::debug!("no {kind} for the schematic request: {error}");
            Err(match error.kind() {
                SchematicsFailureKind::UnknownSchematic => StatusCode::NOT_FOUND,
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
    fn the_urls_of_a_thumbnail_and_an_atlas_are_read_back_as_what_they_ask_for() {
        let instance: InstanceId = "rails".parse().unwrap();
        let schematic = Schematic {
            file: "Station (2) & depot.nbt".to_owned(),
            name: "Station (2) & depot".to_owned(),
            bytes: 4_096,
            modified_at: 1_700_000_000,
            size: None,
            blocks: None,
            damaged: false,
            thumbnail: true,
        };
        assert_eq!(
            Asked::read(asked(&thumbnail_url(&instance, &schematic))),
            Ok(Asked {
                instance: instance.clone(),
                wanted: Wanted::Thumbnail {
                    file: schematic.file.clone(),
                },
            })
        );
        assert_eq!(
            Asked::read(asked(&atlas_url(&instance, "1.21.1/ab+cd="))),
            Ok(Asked {
                instance: instance.clone(),
                wanted: Wanted::Atlas {
                    key: "1.21.1/ab+cd=".to_owned(),
                },
            })
        );
        let keyless = url(SCHEME, &instance, &[(KIND, ATLAS), (FILE, "a.nbt")]);
        assert_eq!(Asked::read(asked(&keyless)), Err(StatusCode::BAD_REQUEST));
    }
}
