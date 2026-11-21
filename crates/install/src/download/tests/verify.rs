use super::*;

#[tokio::test]
async fn downloaded_file_lands_in_place_and_counts_its_bytes() {
    let dir = Scratch::new("download-ok");
    let server = serve(|_| (200, b"minecraft".to_vec())).await;
    let download = server.download(&dir.join("libraries"), "client.jar", b"minecraft");
    let progress = Progress::new();

    downloader()
        .fetch(vec![download.clone()], &progress)
        .await
        .unwrap();

    assert_eq!(std::fs::read(&download.path).unwrap(), b"minecraft");
    assert!(!part_path(&download.path).exists());
    assert_eq!(bytes(&progress), (9, 9));
    assert_eq!(files(&progress), (1, 1));
}

#[tokio::test]
async fn file_already_in_place_is_not_downloaded_again() {
    let dir = Scratch::new("download-skip");
    let server = serve(|_| (200, b"minecraft".to_vec())).await;
    let download = server.download(&dir, "client.jar", b"minecraft");
    std::fs::write(&download.path, b"minecraft").unwrap();
    let progress = Progress::new();

    downloader().fetch(vec![download], &progress).await.unwrap();

    assert_eq!(server.hits(), 0);
    assert_eq!(bytes(&progress), (9, 9));
    assert_eq!(files(&progress), (1, 1));
}

#[tokio::test]
async fn wrong_file_in_place_is_replaced() {
    let dir = Scratch::new("download-replace");
    let server = serve(|_| (200, b"minecraft".to_vec())).await;
    let download = server.download(&dir, "client.jar", b"minecraft");
    std::fs::write(&download.path, b"minecrafT").unwrap();

    downloader()
        .fetch(vec![download.clone()], &Progress::new())
        .await
        .unwrap();

    assert_eq!(server.hits(), 1);
    assert_eq!(std::fs::read(&download.path).unwrap(), b"minecraft");
}

#[tokio::test]
async fn file_that_never_matches_fails_after_one_retry_and_leaves_nothing() {
    let dir = Scratch::new("download-mismatch");
    let server = serve(|_| (200, b"tampered!".to_vec())).await;
    let download = server.download(&dir, "client.jar", b"minecraft");
    let progress = Progress::new();

    let result = downloader().fetch(vec![download.clone()], &progress).await;

    assert!(matches!(
        failed_files(result).as_slice(),
        [DownloadError::Mismatch { name }] if name == "client.jar"
    ));
    assert_eq!(server.hits(), 2);
    assert!(!download.path.exists());
    assert!(!part_path(&download.path).exists());
    assert_eq!(bytes(&progress), (0, 9));
    assert_eq!(files(&progress), (0, 1));
}

#[tokio::test]
async fn second_mismatch_fails_the_file_even_after_a_passing_refusal_between() {
    let dir = Scratch::new("download-mismatch-apart");
    let server = serve(|hit| match hit {
        1 => (503, b"busy".to_vec()),
        _ => (200, b"tampered!".to_vec()),
    })
    .await;
    let download = server.download(&dir, "client.jar", b"minecraft");

    let result = downloader()
        .fetch(vec![download.clone()], &Progress::new())
        .await;

    assert!(matches!(
        failed_files(result).as_slice(),
        [DownloadError::Mismatch { name }] if name == "client.jar"
    ));
    assert_eq!(server.hits(), 3);
    assert!(!download.path.exists());
}

#[tokio::test]
async fn file_corrupted_once_in_transfer_is_fetched_again() {
    let dir = Scratch::new("download-mismatch-once");
    let server = serve(|hit| match hit {
        0 => (200, b"tampered!".to_vec()),
        _ => (200, b"minecraft".to_vec()),
    })
    .await;
    let download = server.download(&dir, "client.jar", b"minecraft");
    let progress = Progress::new();

    downloader()
        .fetch(vec![download.clone()], &progress)
        .await
        .unwrap();

    assert_eq!(server.hits(), 2);
    assert_eq!(std::fs::read(&download.path).unwrap(), b"minecraft");
    assert_eq!(bytes(&progress), (9, 9));
}

#[tokio::test]
async fn answer_longer_than_published_is_cut_off() {
    let dir = Scratch::new("download-too-long");
    let server = serve(|_| (200, b"minecraft and more".to_vec())).await;
    let download = server.download(&dir, "client.jar", b"minecraft");

    let result = downloader()
        .fetch(vec![download.clone()], &Progress::new())
        .await;

    assert!(matches!(
        failed_files(result).as_slice(),
        [DownloadError::Mismatch { .. }]
    ));
    assert!(!download.path.exists());
}

#[tokio::test]
async fn failed_download_is_retried() {
    let dir = Scratch::new("download-retry");
    let server = serve(|hit| match hit {
        0 => (503, b"busy".to_vec()),
        1 => (200, b"mine".to_vec()),
        _ => (200, b"minecraft".to_vec()),
    })
    .await;
    let download = server.download(&dir, "client.jar", b"minecraft");
    let progress = Progress::new();

    downloader()
        .fetch(vec![download.clone()], &progress)
        .await
        .unwrap();

    assert_eq!(server.hits(), 3);
    assert_eq!(std::fs::read(&download.path).unwrap(), b"minecraft");
    assert_eq!(bytes(&progress), (9, 9));
}
