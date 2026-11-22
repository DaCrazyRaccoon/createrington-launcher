use launcher_install::InstanceId;
use launcher_screenshots::{Screenshot, Screenshots, ScreenshotsFailureKind};
use tauri::{http::StatusCode, AppHandle, Manager};

use super::{instance_of, url, Params, Picture};

pub(crate) const SCHEME: &str = "shot";
const NAME: &str = "name";
const SIZE: &str = "size";
const AT: &str = "at";
const THUMBNAIL: &str = "thumbnail";
const ORIGINAL: &str = "original";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Size {
    Thumbnail,
    Original,
}

impl Size {
    fn name(self) -> &'static str {
        match self {
            Self::Thumbnail => THUMBNAIL,
            Self::Original => ORIGINAL,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Asked {
    instance: InstanceId,
    name: String,
    size: Size,
}

impl Asked {
    fn read(mut params: Params) -> Result<Self, StatusCode> {
        Ok(Self {
            instance: params.instance()?,
            name: params.take(NAME)?,
            size: match params.take(SIZE)?.as_str() {
                THUMBNAIL => Size::Thumbnail,
                ORIGINAL => Size::Original,
                _ => return Err(StatusCode::BAD_REQUEST),
            },
        })
    }
}

pub(crate) fn thumbnail_url(instance: &InstanceId, screenshot: &Screenshot) -> String {
    url_of(instance, screenshot, Size::Thumbnail)
}

pub(crate) fn original_url(instance: &InstanceId, screenshot: &Screenshot) -> String {
    url_of(instance, screenshot, Size::Original)
}

fn url_of(instance: &InstanceId, screenshot: &Screenshot, size: Size) -> String {
    let at = format!("{}-{}", screenshot.modified_at, screenshot.bytes);
    let params = [
        (NAME, screenshot.name.as_str()),
        (SIZE, size.name()),
        (AT, &at),
    ];
    url(SCHEME, instance, &params)
}

pub(crate) async fn picture(app: AppHandle, params: Params) -> Result<Picture, StatusCode> {
    let asked = Asked::read(params)?;
    let found = instance_of(&app, &asked.instance).await?;
    let screenshots = app.state::<Screenshots>();
    let picture = match asked.size {
        Size::Thumbnail => screenshots.thumbnail(&found, &asked.name).await,
        Size::Original => screenshots.original(&found, &asked.name).await,
    };
    match picture {
        Ok(picture) => Ok(Picture::new(picture.bytes, picture.media_type)),
        Err(error) => {
            let (size, name) = (asked.size.name(), &asked.name);
            log::debug!("no {size} of the screenshot {name}: {error}");
            Err(match error.kind() {
                ScreenshotsFailureKind::UnknownScreenshot => StatusCode::NOT_FOUND,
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
    fn the_urls_of_a_screenshot_are_read_back_as_its_two_sizes() {
        let instance: InstanceId = "rails".parse().unwrap();
        let screenshot = Screenshot {
            name: "2026-11-22_18.04.11 (1) & more.png".to_owned(),
            taken: None,
            modified_at: 1_700_000_000,
            bytes: 2_048,
            thumbnail_made: false,
        };
        let urls = [
            (thumbnail_url(&instance, &screenshot), Size::Thumbnail),
            (original_url(&instance, &screenshot), Size::Original),
        ];
        for (built, size) in urls {
            assert_eq!(
                Asked::read(asked(&built)),
                Ok(Asked {
                    instance: instance.clone(),
                    name: screenshot.name.clone(),
                    size,
                })
            );
        }
        let other_size = url(SCHEME, &instance, &[(NAME, "a.png"), (SIZE, "huge")]);
        assert_eq!(
            Asked::read(asked(&other_size)),
            Err(StatusCode::BAD_REQUEST)
        );
    }
}
