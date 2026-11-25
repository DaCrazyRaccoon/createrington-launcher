use super::*;

#[tokio::test]
async fn lasting_refusal_is_reported_with_its_status_without_a_retry() {
    let dir = Scratch::new("download-status");
    let server = serve(|_| (404, b"gone".to_vec())).await;
    let download = server.download(&dir, "client.jar", b"minecraft");

    let result = downloader().fetch(vec![download], &Progress::new()).await;

    assert!(matches!(
        failed_files(result).as_slice(),
        [DownloadError::Status { status: 404, .. }]
    ));
    assert_eq!(server.hits(), 1);
}

#[tokio::test]
async fn passing_refusal_is_retried_until_the_retries_run_out() {
    let dir = Scratch::new("download-busy");
    let server = serve(|_| (503, b"busy".to_vec())).await;
    let download = server.download(&dir, "client.jar", b"minecraft");

    let result = downloader().fetch(vec![download], &Progress::new()).await;

    assert!(matches!(
        failed_files(result).as_slice(),
        [DownloadError::Status { status: 503, .. }]
    ));
    assert_eq!(server.hits(), 4);
}

#[tokio::test]
async fn wait_the_server_asks_for_is_kept() {
    let dir = Scratch::new("download-asked-wait");
    let site = Site::open().await;
    site.page("/client.jar", b"minecraft");
    site.refuse("/client.jar", 429, 1, Some(1));
    let download = Download {
        url: site.url("/client.jar"),
        hosts: Hosts::Any,
        path: dir.join("client.jar"),
        size: 9,
        sha1: Sha1::of(b"minecraft"),
    };
    let started = Instant::now();

    downloader()
        .fetch(vec![download.clone()], &Progress::new())
        .await
        .unwrap();

    assert!(started.elapsed() >= Duration::from_secs(1));
    assert_eq!(site.targets().len(), 2);
    assert_eq!(std::fs::read(&download.path).unwrap(), b"minecraft");
}

#[tokio::test]
async fn unreachable_server_is_a_network_error_that_keeps_the_address_out() {
    let dir = Scratch::new("download-network");
    let download = Download {
        url: format!("{}/client.jar?signature=secret", unreachable_url()),
        hosts: Hosts::Any,
        path: dir.join("client.jar"),
        size: 9,
        sha1: Sha1::of(b"minecraft"),
    };

    assert!(!format!("{download:?}").contains("secret"));

    let error = downloader()
        .fetch(vec![download], &Progress::new())
        .await
        .unwrap_err();

    assert!(matches!(error, DownloadError::Network { .. }));
    assert!(!with_causes(&error).contains("secret"));
    assert!(!format!("{error:?}").contains("secret"));
}

#[tokio::test]
async fn no_more_downloads_run_at_once_than_the_count_chosen() {
    let dir = Scratch::new("download-parallel");
    let server = serve(|_| (200, b"asset".to_vec())).await;
    let downloads = |folder: &Path| -> Vec<_> {
        (0..24)
            .map(|index| server.download(folder, &format!("asset-{index}"), b"asset"))
            .collect()
    };
    let progress = Progress::new();
    let downloader = downloader();

    downloader.fetch(downloads(&dir), &progress).await.unwrap();

    let peak = server.peak.load(Ordering::SeqCst);
    let default = ParallelDownloads::DEFAULT as usize;
    assert!((2..=default).contains(&peak), "peak was {peak}");
    assert_eq!(server.hits(), 24);
    assert_eq!(bytes(&progress), (120, 120));

    server.peak.store(0, Ordering::SeqCst);
    downloader.set_parallel(ParallelDownloads::nearest(3));
    downloader
        .fetch(downloads(&dir.join("few")), &progress)
        .await
        .unwrap();

    let peak = server.peak.load(Ordering::SeqCst);
    assert!((2..=3).contains(&peak), "peak was {peak}");
    assert_eq!(server.hits(), 48);
    assert_eq!(bytes(&progress), (240, 240));
}
