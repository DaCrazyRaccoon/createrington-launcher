use std::{
    collections::BTreeMap,
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use launcher_core::{
    causes::with_causes,
    files::write_whole_to_disk,
    state::{self, Versioned},
};
use launcher_game::{Language, Settings};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager, State, Wry};
use tauri_plugin_dialog::{DialogExt, FileDialogBuilder};
use tokio::sync::oneshot;

use crate::{
    error::{ShellError, ShellFailure, ShellFailureKind},
    open, window,
};

const WORK_FOLDER: &str = "translations";
const LONGEST_FILE: usize = 4 * 1024 * 1024;

// An editor on Windows may start a text file with it, and a `.po` parser reads it as part of the first word.
const BYTE_ORDER_MARK: char = '\u{feff}';

static SAVED: Mutex<Option<PathBuf>> = Mutex::new(None);

#[derive(Debug, thiserror::Error)]
enum TranslateError {
    #[error("Could not read the translations kept on this computer.")]
    Read(#[source] io::Error),
    #[error("Could not keep the translations on this computer.")]
    Keep(#[source] io::Error),
    #[error("Could not save the file.")]
    Save(#[source] io::Error),
    #[error("Could not read the file.")]
    Open(#[source] io::Error),
    #[error("The file is too large to be a translation.")]
    TooLongToOpen,
    #[error("The file is not a text file.")]
    NotText,
    #[error("The file is too large to save.")]
    TooLong,
    #[error("The translations are too many to keep.")]
    TooMany,
    #[error("No file was saved yet.")]
    NothingSaved,
}

impl From<TranslateError> for ShellFailure {
    fn from(error: TranslateError) -> Self {
        log::warn!("{}", with_causes(&error));
        Self {
            kind: ShellFailureKind::Launcher,
            message: error.to_string(),
        }
    }
}

type Forms = BTreeMap<String, String>;

/// The boxes of a counted text: the words of each number, and the sentence for each number it can change with.
#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct Boxes {
    by: Option<String>,
    #[serde(default)]
    parts: BTreeMap<String, Forms>,
    #[serde(default)]
    sentence: BTreeMap<String, Forms>,
}

/// What a translator typed for one text: its message, or the boxes of a counted text.
#[derive(Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub(crate) enum Typed {
    Message(String),
    Boxes(Boxes),
}

fn size_of(groups: &BTreeMap<String, Forms>) -> usize {
    groups
        .iter()
        .map(|(name, forms)| {
            let texts: usize = forms
                .iter()
                .map(|(form, text)| form.len() + text.len())
                .sum();
            name.len() + texts
        })
        .sum()
}

impl Typed {
    fn size(&self) -> usize {
        match self {
            Self::Message(text) => text.len(),
            Self::Boxes(boxes) => {
                boxes.by.as_ref().map_or(0, String::len)
                    + size_of(&boxes.parts)
                    + size_of(&boxes.sentence)
            }
        }
    }
}

/// What a translator typed for one language on top of the catalogue of the build, by message id.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Work {
    #[serde(default)]
    texts: BTreeMap<String, Typed>,
}

impl Versioned for Work {
    const FORMAT: u32 = 1;
}

fn work_file(app: &AppHandle, language: &Language) -> Result<PathBuf, ShellFailure> {
    let data = window::layout(app).map_err(ShellError::from)?.data();
    Ok(data
        .join(WORK_FOLDER)
        .join(format!("{}.json", language.code())))
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, TranslateError> + Send + 'static,
) -> Result<T, ShellFailure> {
    let done = tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(ShellError::from)?;
    Ok(done?)
}

#[tauri::command]
pub(crate) async fn translate_open(
    app: AppHandle,
    settings: State<'_, Arc<Settings>>,
) -> Result<(), ShellFailure> {
    let start = settings.start_settings().await;
    window::open_translate(&app, start.window, &start.language).map_err(ShellError::from)?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn translate_work(
    app: AppHandle,
    language: Language,
) -> Result<BTreeMap<String, Typed>, ShellFailure> {
    let file = work_file(&app, &language)?;
    blocking(move || {
        let work: Work = state::read_to_change(&file).map_err(TranslateError::Read)?;
        Ok(work.texts)
    })
    .await
}

#[tauri::command]
pub(crate) async fn translate_work_keep(
    app: AppHandle,
    language: Language,
    work: BTreeMap<String, Typed>,
) -> Result<(), ShellFailure> {
    let size: usize = work.iter().map(|(id, typed)| id.len() + typed.size()).sum();
    if size > LONGEST_FILE {
        return Err(TranslateError::TooMany.into());
    }
    let file = work_file(&app, &language)?;
    blocking(move || {
        state::write_to_disk(&file, &Work { texts: work }).map_err(TranslateError::Keep)
    })
    .await
}

fn file_dialog(app: &AppHandle, title: &str) -> FileDialogBuilder<Wry> {
    let mut dialog = app
        .dialog()
        .file()
        .set_title(title)
        .add_filter("Translation", &["po"]);
    if let Ok(downloads) = app.path().download_dir() {
        dialog = dialog.set_directory(downloads);
    }
    if let Some(translate) = window::translate(app) {
        dialog = dialog.set_parent(&translate);
    }
    dialog
}

async fn pick_file(app: &AppHandle, language: &Language) -> Option<PathBuf> {
    let dialog =
        file_dialog(app, "Save the translation").set_file_name(format!("{}.po", language.code()));
    let (sender, receiver) = oneshot::channel();
    dialog.save_file(move |picked| {
        let _ = sender.send(picked);
    });
    receiver.await.ok()??.into_path().ok()
}

async fn pick_file_to_open(app: &AppHandle) -> Option<PathBuf> {
    let (sender, receiver) = oneshot::channel();
    file_dialog(app, "Open a translation").pick_file(move |picked| {
        let _ = sender.send(picked);
    });
    receiver.await.ok()??.into_path().ok()
}

fn text_of(path: &Path) -> Result<String, TranslateError> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(LONGEST_FILE as u64 + 1).read_to_end(&mut bytes))
        .map_err(TranslateError::Open)?;
    if bytes.len() > LONGEST_FILE {
        return Err(TranslateError::TooLongToOpen);
    }
    let text = String::from_utf8(bytes).map_err(|_| TranslateError::NotText)?;
    Ok(match text.strip_prefix(BYTE_ORDER_MARK) {
        Some(rest) => rest.to_owned(),
        None => text,
    })
}

/// A file a translator picked to continue from: its name and its text.
#[derive(Debug, Serialize)]
pub(crate) struct PickedFile {
    name: String,
    text: String,
}

#[tauri::command]
pub(crate) async fn translate_file_open(
    app: AppHandle,
) -> Result<Option<PickedFile>, ShellFailure> {
    let Some(path) = pick_file_to_open(&app).await else {
        return Ok(None);
    };
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    let text = blocking(move || text_of(&path)).await?;
    Ok(Some(PickedFile { name, text }))
}

#[tauri::command]
pub(crate) async fn translate_save(
    app: AppHandle,
    language: Language,
    text: String,
) -> Result<Option<String>, ShellFailure> {
    if text.len() > LONGEST_FILE {
        return Err(TranslateError::TooLong.into());
    }
    let Some(path) = pick_file(&app, &language).await else {
        return Ok(None);
    };
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned());
    let written = path.clone();
    blocking(move || write_whole_to_disk(&written, text.as_bytes()).map_err(TranslateError::Save))
        .await?;
    log::info!("translation saved at {}", path.display());
    *SAVED.lock().unwrap_or_else(PoisonError::into_inner) = Some(path);
    Ok(name)
}

#[tauri::command]
pub(crate) async fn translate_saved_reveal(app: AppHandle) -> Result<(), ShellFailure> {
    let saved = SAVED.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let path = saved.ok_or(TranslateError::NothingSaved)?;
    Ok(open::reveal(&app, path)?)
}

#[cfg(test)]
mod tests {
    use launcher_testing::Scratch;

    use super::*;

    #[test]
    fn a_picked_file_is_read_as_text_up_to_the_longest_file() {
        let root = Scratch::new("translate-open");
        let file = root.join("sk.po");
        let text = "msgid \"Discard\"\nmsgstr \"Zahodiť\"\n";

        std::fs::write(&file, text).unwrap();
        assert_eq!(text_of(&file).unwrap(), text);

        std::fs::write(&file, format!("\u{feff}{text}")).unwrap();
        assert_eq!(text_of(&file).unwrap(), text);

        std::fs::write(&file, [0xff, 0xfe, 0x00]).unwrap();
        assert!(matches!(text_of(&file), Err(TranslateError::NotText)));

        std::fs::write(&file, vec![b'a'; LONGEST_FILE + 1]).unwrap();
        assert!(matches!(text_of(&file), Err(TranslateError::TooLongToOpen)));

        assert!(matches!(
            text_of(&root.join("none.po")),
            Err(TranslateError::Open(_))
        ));
    }

    #[test]
    fn kept_work_holds_messages_and_boxes() {
        let kept = r##"{"texts":{"download":"Stiahnuť {version}","hours":{"by":"amount","parts":{},"sentence":{"amount":{"one":"# hodina","other":"# hodín"}}}}}"##;

        let work: Work = serde_json::from_str(kept).unwrap();

        assert!(matches!(work.texts["download"], Typed::Message(_)));
        assert!(matches!(work.texts["hours"], Typed::Boxes(_)));
        assert_eq!(
            work.texts["hours"].size(),
            "amountamountone# hodinaother# hodín".len()
        );
        assert_eq!(serde_json::to_string(&work).unwrap(), kept);
    }
}
