use super::*;

#[test]
fn count_outside_the_range_is_moved_to_its_nearest_end() {
    assert_eq!(ParallelDownloads::nearest(0).count(), 1);
    assert_eq!(ParallelDownloads::nearest(3).count(), 3);
    assert_eq!(ParallelDownloads::nearest(999).count(), 64);
    assert!(ParallelDownloads::nearest(16).is_default());
    assert_eq!(ParallelDownloads::default().count(), 16);
}

#[tokio::test]
async fn download_that_trickles_is_cut_and_retried_until_the_retries_run_out() {
    let dir = Scratch::new("download-trickle");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let hits = Arc::new(AtomicUsize::new(0));
    tokio::spawn({
        let hits = hits.clone();
        async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                hits.fetch_add(1, Ordering::SeqCst);
                tokio::spawn(async move {
                    read_head(&mut stream).await;
                    let head =
                        format!("HTTP/1.1 200 Answer\r\nContent-Length: {STALLED_SIZE}\r\n\r\n");
                    if stream.write_all(head.as_bytes()).await.is_err() {
                        return;
                    }
                    while stream.write_all(b"x").await.is_ok() {
                        tokio::time::sleep(Duration::from_millis(20)).await;
                    }
                });
            }
        }
    });
    let download = stalled(address, &dir);
    let part = part_path(&download.path);
    let progress = Progress::new();

    let started = std::time::Instant::now();
    let result = paced().fetch(vec![download.clone()], &progress).await;

    assert!(matches!(
        failed_files(result).as_slice(),
        [DownloadError::TooSlow { name }] if name == "slow"
    ));
    assert_eq!(hits.load(Ordering::SeqCst), RETRIES as usize + 1);
    assert!(started.elapsed() >= Duration::from_secs(2));
    assert!(!part.exists());
    assert!(!download.path.exists());
    assert_eq!(bytes(&progress), (0, STALLED_SIZE));
}

#[tokio::test]
async fn refused_file_does_not_stop_the_rest_of_the_batch() {
    let dir = Scratch::new("download-keep-going");
    let site = Site::open().await;
    let names: Vec<_> = (0..12).map(|index| format!("mod-{index}.jar")).collect();
    for name in &names {
        site.page(&format!("/{name}"), name.as_bytes());
    }
    let batch = || -> Vec<_> {
        let gone = std::iter::once("gone.jar");
        gone.chain(names.iter().map(String::as_str))
            .map(|name| published(&site, &dir, name))
            .collect()
    };

    let result = downloader().fetch(batch(), &Progress::new()).await;

    assert!(matches!(
        failed_files(result).as_slice(),
        [DownloadError::Status { name, status: 404 }] if name == "gone.jar"
    ));
    for name in &names {
        assert_eq!(std::fs::read(dir.join(name)).unwrap(), name.as_bytes());
    }

    site.page("/gone.jar", b"gone.jar");
    downloader().fetch(batch(), &Progress::new()).await.unwrap();

    assert_eq!(site.asked_for("/gone.jar"), 2);
    for name in &names {
        assert_eq!(site.asked_for(&format!("/{name}")), 1, "{name}");
    }
}

#[tokio::test]
async fn every_file_that_failed_is_named() {
    let dir = Scratch::new("download-named");
    let site = Site::open().await;
    site.page("/create.jar", b"create.jar");
    site.page("/tampered.jar", b"something else");
    site.answer("/busy.jar", 503, "", "");
    let downloads = ["tampered.jar", "create.jar", "gone.jar", "busy.jar"]
        .map(|name| published(&site, &dir, name))
        .to_vec();

    let error = downloader()
        .fetch(downloads, &Progress::new())
        .await
        .unwrap_err();

    assert_eq!(
        error.to_string(),
        "could not download busy.jar, gone.jar, tampered.jar"
    );
    assert!(dir.join("create.jar").is_file());
}

#[tokio::test]
async fn too_many_failed_files_stop_the_batch() {
    let dir = Scratch::new("download-limit");
    let site = Site::open().await;
    let downloads: Vec<_> = (0..40)
        .map(|index| published(&site, &dir, &format!("gone-{index}.jar")))
        .collect();

    let result = downloader().fetch(downloads, &Progress::new()).await;

    assert_eq!(failed_files(result).len(), FAILED_FILES_LIMIT);
    assert!(site.targets().len() < 40);
}

#[tokio::test]
async fn failure_that_is_not_about_one_file_stops_the_batch_and_cleans_up() {
    let dir = Scratch::new("download-abort");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let release = Arc::new(AtomicBool::new(false));
    tokio::spawn({
        let release = release.clone();
        async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let release = release.clone();
                tokio::spawn(async move {
                    if read_head(&mut stream).await.starts_with("GET /slow") {
                        return stall_halfway(&mut stream).await;
                    }
                    while !release.load(Ordering::SeqCst) {
                        tokio::time::sleep(Duration::from_millis(5)).await;
                    }
                    let answer = "HTTP/1.1 200 Answer\r\nContent-Length: 9\r\nConnection: close\r\n\r\nminecraft";
                    let _ = stream.write_all(answer.as_bytes()).await;
                });
            }
        }
    });
    let slow = stalled(address, &dir);
    std::fs::write(dir.join("blocked"), b"a file where a folder has to be").unwrap();
    let broken = Download {
        url: format!("http://{address}/broken"),
        hosts: Hosts::Any,
        path: dir.join("blocked").join("broken"),
        size: 9,
        sha1: Sha1::of(b"minecraft"),
    };
    let progress = Progress::new();

    let batch = tokio::spawn({
        let (downloads, progress) = (vec![slow.clone(), broken], progress.clone());
        async move { downloader().fetch(downloads, &progress).await }
    });
    until("the first bytes", || progress.snapshot().done > 0).await;
    assert!(part_path(&slow.path).exists());
    release.store(true, Ordering::SeqCst);

    let result = batch.await.unwrap();
    assert!(matches!(result, Err(DownloadError::Io { .. })));
    assert!(!part_path(&slow.path).exists());
    assert_eq!(bytes(&progress), (0, STALLED_SIZE + 9));
}

#[tokio::test]
async fn cancelled_batch_cleans_up_after_itself() {
    let dir = Scratch::new("download-cancel");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        read_head(&mut stream).await;
        stall_halfway(&mut stream).await;
    });
    let download = stalled(address, &dir);
    let part = part_path(&download.path);
    let progress = Progress::new();

    let batch = tokio::spawn({
        let progress = progress.clone();
        async move { downloader().fetch(vec![download], &progress).await }
    });
    until("the first bytes", || progress.snapshot().done > 0).await;
    assert!(part.exists());
    batch.abort();
    let _ = batch.await;

    until("the bytes taken back", || progress.snapshot().done == 0).await;
    assert!(!part.exists());
}

#[tokio::test]
async fn stopped_batch_has_cleaned_up_by_the_time_it_ends() {
    let dir = Scratch::new("download-stop");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        read_head(&mut stream).await;
        stall_halfway(&mut stream).await;
    });
    let download = stalled(address, &dir);
    let part = part_path(&download.path);
    let progress = Progress::new();
    let stop = async {
        until("the first bytes", || progress.snapshot().done > 0).await;
        assert!(part.exists());
    };

    let result = downloader()
        .fetch_unless(vec![download.clone()], &progress, stop)
        .await;

    assert!(matches!(result, Err(DownloadError::Cancelled)));
    assert!(!part.exists());
    assert!(!download.path.exists());
    assert_eq!(bytes(&progress), (0, STALLED_SIZE));
}

#[cfg(windows)]
#[tokio::test]
async fn names_that_differ_only_in_case_are_one_file_on_windows() {
    let dir = Scratch::new("download-case");
    let server = serve(|_| (200, b"asset".to_vec())).await;
    let downloads = vec![
        server.download(&dir, "Asset", b"asset"),
        server.download(&dir, "asset", b"asset"),
    ];
    let progress = Progress::new();

    downloader().fetch(downloads, &progress).await.unwrap();

    assert_eq!(server.hits(), 1);
    assert_eq!(bytes(&progress), (5, 5));
}

#[cfg(windows)]
#[tokio::test]
async fn file_held_open_for_a_moment_is_still_replaced() {
    use std::os::windows::fs::OpenOptionsExt;

    let dir = Scratch::new("download-held");
    let server = serve(|_| (200, b"minecraft".to_vec())).await;
    let download = server.download(&dir, "client.jar", b"minecraft");
    std::fs::write(&download.path, b"minecrafT").unwrap();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&download.path)
        .unwrap();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(400)).await;
        drop(held);
    });

    downloader()
        .fetch(vec![download.clone()], &Progress::new())
        .await
        .unwrap();

    assert_eq!(std::fs::read(&download.path).unwrap(), b"minecraft");
}

#[tokio::test]
async fn nothing_to_download_is_fine() {
    let progress = Progress::new();
    downloader().fetch(Vec::new(), &progress).await.unwrap();
    assert_eq!(bytes(&progress), (0, 0));
}
