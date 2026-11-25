use super::*;

fn served(site: &Site, name: &str, sha1: &str, served_by: PackFileSource) -> ContentFile {
    site.page(&format!("/{name}"), name.as_bytes());
    content_file(Some(site.url(&format!("/{name}"))), name, sha1, served_by)
}

#[tokio::test]
async fn content_file_from_either_site_is_refused_when_its_hash_does_not_match() {
    let dir = Scratch::new("download-content-mismatch");
    let site = Site::open().await;
    let wrong = Sha1::of(b"something else").to_string();
    let mods = dir.join("mods");
    let sodium = served(&site, "sodium.jar", &wrong, PackFileSource::Modrinth);
    let create = served(&site, "create.jar", &wrong, PackFileSource::Curseforge);
    let downloads = [
        Download::of_content(&sodium, &mods).unwrap(),
        Download::of_content(&create, &mods).unwrap(),
    ];

    let result = downloader()
        .fetch(downloads.to_vec(), &Progress::new())
        .await;

    let failed = failed_files(result);
    assert_eq!(failed.len(), 2);
    assert!(failed
        .iter()
        .all(|error| matches!(error, DownloadError::Mismatch { .. })));
    for download in &downloads {
        assert!(!download.path.exists());
        assert!(!part_path(&download.path).exists());
    }
}

#[tokio::test]
async fn content_file_with_the_published_hash_lands_in_its_folder() {
    let dir = Scratch::new("download-content-ok");
    let site = Site::open().await;
    let right = Sha1::of(b"sodium.jar").to_string();
    let sodium = served(&site, "sodium.jar", &right, PackFileSource::Modrinth);
    let download = Download::of_content(&sodium, &dir.join("mods")).unwrap();

    downloader()
        .fetch(vec![download.clone()], &Progress::new())
        .await
        .unwrap();

    assert_eq!(download.path, dir.join("mods").join("sodium.jar"));
    assert_eq!(std::fs::read(&download.path).unwrap(), b"sodium.jar");
}

#[test]
fn content_file_without_a_source_a_hash_or_a_plain_name_has_no_download() {
    let folder = Path::new("mods");
    let right = Sha1::of(b"x").to_string();
    let url = Some("https://example.com/x.jar".to_owned());

    let manual = content_file(None, "x.jar", &right, PackFileSource::Manual);
    assert_eq!(
        Download::of_content(&manual, folder).unwrap_err(),
        ContentDownloadError::Manual
    );
    for unknown in [
        PackFileSource::Other("mirror".into()),
        PackFileSource::Manual,
    ] {
        let unlisted = content_file(url.clone(), "x.jar", &right, unknown);
        assert_eq!(
            Download::of_content(&unlisted, folder).unwrap_err(),
            ContentDownloadError::Manual
        );
    }
    let unhashed = content_file(
        url.clone(),
        "x.jar",
        "not-a-hash",
        PackFileSource::Curseforge,
    );
    assert_eq!(
        Download::of_content(&unhashed, folder).unwrap_err(),
        ContentDownloadError::Hash(InvalidSha1)
    );
    let with_control = format!("a{}b.jar", char::from(7));
    let too_long = format!("{}.jar", "a".repeat(252));
    for name in [
        "../x.jar",
        "a/b.jar",
        "",
        ".",
        "..",
        "C:\\x.jar",
        "mod.jar:stream",
        ".hidden.jar",
        with_control.as_str(),
        too_long.as_str(),
    ] {
        let misnamed = content_file(url.clone(), name, &right, PackFileSource::Curseforge);
        assert_eq!(
            Download::of_content(&misnamed, folder).unwrap_err(),
            ContentDownloadError::Name,
            "{name:?}"
        );
    }
}
