use std::{
    net::SocketAddr,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    time::Instant,
};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

use launcher_api::{ContentDownload, PackFileSource, ProjectSource, ReleaseType};

use super::*;
use crate::{
    error::with_causes,
    progress::{Progress, ProgressSnapshot},
    retry::RETRIES,
    testing::{build, scratch_dir, NoSession, Site},
};

const SERVER_DELAY: Duration = Duration::from_millis(50);
const STALLED_SIZE: u64 = 200_000;

struct Server {
    address: SocketAddr,
    hits: Arc<AtomicUsize>,
    peak: Arc<AtomicUsize>,
}

impl Server {
    fn hits(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }

    fn download(&self, dir: &Path, name: &str, published: &[u8]) -> Download {
        Download {
            url: format!("http://{}/{name}", self.address),
            hosts: Hosts::Any,
            path: dir.join(name),
            size: published.len() as u64,
            sha1: Sha1::of(published),
        }
    }
}

async fn serve<F>(answer: F) -> Server
where
    F: Fn(usize) -> (u16, Vec<u8>) + Send + Sync + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server = Server {
        address: listener.local_addr().unwrap(),
        hits: Arc::default(),
        peak: Arc::default(),
    };
    let (hits, peak) = (server.hits.clone(), server.peak.clone());
    let (answer, open) = (Arc::new(answer), Arc::new(AtomicUsize::new(0)));
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let hit = hits.fetch_add(1, Ordering::SeqCst);
            peak.fetch_max(open.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            let (answer, open) = (answer.clone(), open.clone());
            tokio::spawn(async move {
                read_head(&mut stream).await;
                tokio::time::sleep(SERVER_DELAY).await;
                let (status, body) = answer(hit);
                let head = format!(
                    "HTTP/1.1 {status} Answer\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                open.fetch_sub(1, Ordering::SeqCst);
                let _ = stream.write_all(head.as_bytes()).await;
                let _ = stream.write_all(&body).await;
            });
        }
    });
    server
}

async fn read_head(stream: &mut TcpStream) -> String {
    let mut request = Vec::new();
    let mut chunk = [0u8; 1024];
    while !request.windows(4).any(|window| window == b"\r\n\r\n") {
        let read = stream.read(&mut chunk).await.unwrap();
        if read == 0 {
            break;
        }
        request.extend_from_slice(&chunk[..read]);
    }
    String::from_utf8_lossy(&request).into_owned()
}

async fn stall_halfway(stream: &mut TcpStream) {
    let head = format!("HTTP/1.1 200 Answer\r\nContent-Length: {STALLED_SIZE}\r\n\r\n");
    stream.write_all(head.as_bytes()).await.unwrap();
    let half = vec![b'x'; STALLED_SIZE as usize / 2];
    stream.write_all(&half).await.unwrap();
    tokio::time::sleep(Duration::from_secs(60)).await;
}

fn stalled(address: SocketAddr, dir: &Path) -> Download {
    Download {
        url: format!("http://{address}/slow"),
        hosts: Hosts::Any,
        path: dir.join("slow"),
        size: STALLED_SIZE,
        sha1: Sha1::of(b"never reached"),
    }
}

async fn until(condition: impl Fn() -> bool) {
    let waiting = async {
        while !condition() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), waiting)
        .await
        .expect("the condition must come true");
}

fn downloader() -> Downloader {
    Downloader::for_tests()
}

fn paced() -> Downloader {
    Downloader::paced_for_tests()
}

fn bytes(progress: &Progress) -> (u64, u64) {
    let ProgressSnapshot { done, total, .. } = progress.snapshot();
    (done, total)
}

fn files(progress: &Progress) -> (u64, u64) {
    let snapshot = progress.snapshot();
    (snapshot.files_done, snapshot.files_total)
}

fn failed_files(result: Result<(), DownloadError>) -> Vec<DownloadError> {
    match result {
        Err(DownloadError::Files(failed)) => failed,
        other => panic!("expected failed files, got {other:?}"),
    }
}

fn published(site: &Site, dir: &Path, name: &str) -> Download {
    Download {
        url: site.url(&format!("/{name}")),
        hosts: Hosts::Any,
        path: dir.join(name),
        size: name.len() as u64,
        sha1: Sha1::of(name.as_bytes()),
    }
}

fn asked_for(site: &Site, name: &str) -> usize {
    let page = format!("/{name}");
    site.requests()
        .iter()
        .filter(|request| **request == page)
        .count()
}

#[tokio::test]
async fn downloaded_file_lands_in_place_and_counts_its_bytes() {
    let dir = scratch_dir("download-ok");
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
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn file_already_in_place_is_not_downloaded_again() {
    let dir = scratch_dir("download-skip");
    let server = serve(|_| (200, b"minecraft".to_vec())).await;
    let download = server.download(&dir, "client.jar", b"minecraft");
    std::fs::write(&download.path, b"minecraft").unwrap();
    let progress = Progress::new();

    downloader().fetch(vec![download], &progress).await.unwrap();

    assert_eq!(server.hits(), 0);
    assert_eq!(bytes(&progress), (9, 9));
    assert_eq!(files(&progress), (1, 1));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn wrong_file_in_place_is_replaced() {
    let dir = scratch_dir("download-replace");
    let server = serve(|_| (200, b"minecraft".to_vec())).await;
    let download = server.download(&dir, "client.jar", b"minecraft");
    std::fs::write(&download.path, b"minecrafT").unwrap();

    downloader()
        .fetch(vec![download.clone()], &Progress::new())
        .await
        .unwrap();

    assert_eq!(server.hits(), 1);
    assert_eq!(std::fs::read(&download.path).unwrap(), b"minecraft");
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn file_that_never_matches_fails_after_one_retry_and_leaves_nothing() {
    let dir = scratch_dir("download-mismatch");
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
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn second_mismatch_fails_the_file_even_after_a_passing_refusal_between() {
    let dir = scratch_dir("download-mismatch-apart");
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
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn file_corrupted_once_in_transfer_is_fetched_again() {
    let dir = scratch_dir("download-mismatch-once");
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
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn answer_longer_than_published_is_cut_off() {
    let dir = scratch_dir("download-too-long");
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
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn failed_download_is_retried() {
    let dir = scratch_dir("download-retry");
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
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn lasting_refusal_is_reported_with_its_status_without_a_retry() {
    let dir = scratch_dir("download-status");
    let server = serve(|_| (404, b"gone".to_vec())).await;
    let download = server.download(&dir, "client.jar", b"minecraft");

    let result = downloader().fetch(vec![download], &Progress::new()).await;

    assert!(matches!(
        failed_files(result).as_slice(),
        [DownloadError::Status { status: 404, .. }]
    ));
    assert_eq!(server.hits(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn passing_refusal_is_retried_until_the_retries_run_out() {
    let dir = scratch_dir("download-busy");
    let server = serve(|_| (503, b"busy".to_vec())).await;
    let download = server.download(&dir, "client.jar", b"minecraft");

    let result = downloader().fetch(vec![download], &Progress::new()).await;

    assert!(matches!(
        failed_files(result).as_slice(),
        [DownloadError::Status { status: 503, .. }]
    ));
    assert_eq!(server.hits(), 4);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn wait_the_server_asks_for_is_kept() {
    let dir = scratch_dir("download-asked-wait");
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
    assert_eq!(site.requests().len(), 2);
    assert_eq!(std::fs::read(&download.path).unwrap(), b"minecraft");
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn unreachable_server_is_a_network_error_that_keeps_the_address_out() {
    let dir = scratch_dir("download-network");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let download = Download {
        url: format!("http://{address}/client.jar?signature=secret"),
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
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn no_more_downloads_run_at_once_than_the_count_chosen() {
    let dir = scratch_dir("download-parallel");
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
    let _ = std::fs::remove_dir_all(&dir);
}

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
    let dir = scratch_dir("download-trickle");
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
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn body_smaller_than_the_pace_is_not_cut_when_it_comes_after_a_window() {
    let dir = scratch_dir("download-late-small");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let published = b"a small pack file".to_vec();
    tokio::spawn({
        let published = published.clone();
        async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            read_head(&mut stream).await;
            let head = format!(
                "HTTP/1.1 200 Answer\r\nContent-Length: {}\r\n\r\n",
                published.len()
            );
            stream.write_all(head.as_bytes()).await.unwrap();
            tokio::time::sleep(Duration::from_millis(700)).await;
            stream.write_all(&published).await.unwrap();
        }
    });
    let download = Download {
        url: format!("http://{address}/late"),
        hosts: Hosts::Any,
        path: dir.join("late"),
        size: published.len() as u64,
        sha1: Sha1::of(&published),
    };

    paced()
        .fetch(vec![download.clone()], &Progress::new())
        .await
        .unwrap();

    assert_eq!(std::fs::read(&download.path).unwrap(), published);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn download_that_keeps_pace_is_not_cut_however_long_it_takes() {
    let dir = scratch_dir("download-steady");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let published = vec![b'x'; 15 * 2048];
    tokio::spawn({
        let published = published.clone();
        async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            read_head(&mut stream).await;
            let head = format!(
                "HTTP/1.1 200 Answer\r\nContent-Length: {}\r\n\r\n",
                published.len()
            );
            stream.write_all(head.as_bytes()).await.unwrap();
            for piece in published.chunks(2048) {
                stream.write_all(piece).await.unwrap();
                tokio::time::sleep(Duration::from_millis(100)).await;
            }
        }
    });
    let download = Download {
        url: format!("http://{address}/steady"),
        hosts: Hosts::Any,
        path: dir.join("steady"),
        size: published.len() as u64,
        sha1: Sha1::of(&published),
    };
    let progress = Progress::new();

    paced()
        .fetch(vec![download.clone()], &progress)
        .await
        .unwrap();

    assert_eq!(std::fs::read(&download.path).unwrap(), published);
    assert_eq!(
        bytes(&progress),
        (published.len() as u64, published.len() as u64)
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn file_listed_twice_is_downloaded_once() {
    let dir = scratch_dir("download-twice");
    let server = serve(|_| (200, b"asset".to_vec())).await;
    let download = server.download(&dir, "asset", b"asset");
    let progress = Progress::new();

    downloader()
        .fetch(vec![download.clone(), download], &progress)
        .await
        .unwrap();

    assert_eq!(server.hits(), 1);
    assert_eq!(bytes(&progress), (5, 5));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn refused_file_does_not_stop_the_rest_of_the_batch() {
    let dir = scratch_dir("download-keep-going");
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

    assert_eq!(asked_for(&site, "gone.jar"), 2);
    for name in &names {
        assert_eq!(asked_for(&site, name), 1, "{name}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn every_file_that_failed_is_named() {
    let dir = scratch_dir("download-named");
    let site = Site::open().await;
    site.page("/create.jar", b"create.jar");
    site.page("/tampered.jar", b"something else");
    site.refuse("/busy.jar", 503, usize::MAX, None);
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
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn too_many_failed_files_stop_the_batch() {
    let dir = scratch_dir("download-limit");
    let site = Site::open().await;
    let downloads: Vec<_> = (0..40)
        .map(|index| published(&site, &dir, &format!("gone-{index}.jar")))
        .collect();

    let result = downloader().fetch(downloads, &Progress::new()).await;

    assert_eq!(failed_files(result).len(), FAILED_FILES_LIMIT);
    assert!(site.requests().len() < 40);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn failure_that_is_not_about_one_file_stops_the_batch_and_cleans_up() {
    let dir = scratch_dir("download-abort");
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
    until(|| progress.snapshot().done > 0).await;
    assert!(part_path(&slow.path).exists());
    release.store(true, Ordering::SeqCst);

    let result = batch.await.unwrap();
    assert!(matches!(result, Err(DownloadError::Io { .. })));
    assert!(!part_path(&slow.path).exists());
    assert_eq!(bytes(&progress), (0, STALLED_SIZE + 9));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn cancelled_batch_cleans_up_after_itself() {
    let dir = scratch_dir("download-cancel");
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
    until(|| progress.snapshot().done > 0).await;
    assert!(part.exists());
    batch.abort();
    let _ = batch.await;

    until(|| progress.snapshot().done == 0).await;
    assert!(!part.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn stopped_batch_has_cleaned_up_by_the_time_it_ends() {
    let dir = scratch_dir("download-stop");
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
        until(|| progress.snapshot().done > 0).await;
        assert!(part.exists());
    };

    let result = downloader()
        .fetch_unless(vec![download.clone()], &progress, stop)
        .await;

    assert!(matches!(result, Err(DownloadError::Cancelled)));
    assert!(!part.exists());
    assert!(!download.path.exists());
    assert_eq!(bytes(&progress), (0, STALLED_SIZE));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[tokio::test]
async fn names_that_differ_only_in_case_are_one_file_on_windows() {
    let dir = scratch_dir("download-case");
    let server = serve(|_| (200, b"asset".to_vec())).await;
    let downloads = vec![
        server.download(&dir, "Asset", b"asset"),
        server.download(&dir, "asset", b"asset"),
    ];
    let progress = Progress::new();

    downloader().fetch(downloads, &progress).await.unwrap();

    assert_eq!(server.hits(), 1);
    assert_eq!(bytes(&progress), (5, 5));
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[tokio::test]
async fn file_held_open_for_a_moment_is_still_replaced() {
    use std::os::windows::fs::OpenOptionsExt;

    let dir = scratch_dir("download-held");
    let server = serve(|_| (200, b"minecraft".to_vec())).await;
    let download = server.download(&dir, "client.jar", b"minecraft");
    std::fs::write(&download.path, b"minecrafT").unwrap();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&download.path)
        .unwrap();
    tokio::spawn(async move {
        tokio::time::sleep(MOVE_WAIT * 2).await;
        drop(held);
    });

    downloader()
        .fetch(vec![download.clone()], &Progress::new())
        .await
        .unwrap();

    assert_eq!(std::fs::read(&download.path).unwrap(), b"minecraft");
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn nothing_to_download_is_fine() {
    let progress = Progress::new();
    downloader().fetch(Vec::new(), &progress).await.unwrap();
    assert_eq!(bytes(&progress), (0, 0));
}

fn content_file(
    url: Option<String>,
    name: &str,
    sha1: &str,
    served_by: PackFileSource,
) -> ContentFile {
    let source = match served_by {
        PackFileSource::Modrinth => ProjectSource::Modrinth,
        _ => ProjectSource::Curseforge,
    };
    ContentFile {
        source,
        project_id: "p".into(),
        id: "f".into(),
        file_name: name.into(),
        size: name.len() as u64,
        sha1: sha1.into(),
        page_url: "https://example.com/p/files/f".into(),
        download: ContentDownload { served_by, url },
        display_name: name.into(),
        version: None,
        release_type: ReleaseType::Release,
        published_at: None,
        game_versions: Vec::new(),
        loaders: Vec::new(),
        dependencies: Vec::new(),
        downloads: None,
        changelog: None,
    }
}

fn served(site: &Site, name: &str, sha1: &str, served_by: PackFileSource) -> ContentFile {
    site.page(&format!("/{name}"), name.as_bytes());
    content_file(Some(site.url(&format!("/{name}"))), name, sha1, served_by)
}

#[tokio::test]
async fn content_file_from_either_site_is_refused_when_its_hash_does_not_match() {
    let dir = scratch_dir("download-content-mismatch");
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
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn content_file_with_the_published_hash_lands_in_its_folder() {
    let dir = scratch_dir("download-content-ok");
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
    let _ = std::fs::remove_dir_all(&dir);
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
    for name in [
        "../x.jar",
        "a/b.jar",
        "",
        ".",
        "..",
        "C:\\x.jar",
        "mod.jar:stream",
        with_control.as_str(),
    ] {
        let misnamed = content_file(url.clone(), name, &right, PackFileSource::Curseforge);
        assert_eq!(
            Download::of_content(&misnamed, folder).unwrap_err(),
            ContentDownloadError::Name,
            "{name:?}"
        );
    }
}

fn address(text: &str) -> Url {
    Url::parse(text).unwrap()
}

async fn redirecting(target: String) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            read_head(&mut stream).await;
            let head = format!(
                "HTTP/1.1 302 Found\r\nLocation: {target}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(head.as_bytes()).await;
        }
    });
    address
}

async fn redirecting_to_itself() -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server = Server {
        address: listener.local_addr().unwrap(),
        hits: Arc::default(),
        peak: Arc::default(),
    };
    let (address, hits) = (server.address, server.hits.clone());
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            hits.fetch_add(1, Ordering::SeqCst);
            read_head(&mut stream).await;
            let head = format!(
                "HTTP/1.1 302 Found\r\nLocation: http://{address}/again\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
            );
            let _ = stream.write_all(head.as_bytes()).await;
        }
    });
    server
}

fn refused(result: Result<(), DownloadError>) -> Vec<String> {
    failed_files(result)
        .into_iter()
        .map(|error| match error {
            DownloadError::Address { name } => name,
            other => panic!("expected a refused address, got {other:?}"),
        })
        .collect()
}

#[test]
fn hosts_are_those_of_the_source_the_app_names() {
    let sources = [
        (Some(PackFileSource::Curseforge), Hosts::Curseforge),
        (Some(PackFileSource::CurseforgeCdn), Hosts::Curseforge),
        (Some(PackFileSource::Modrinth), Hosts::Modrinth),
        (Some(PackFileSource::Storage), Hosts::Storage),
        (Some(PackFileSource::Manual), Hosts::Unknown),
        (Some(PackFileSource::Other("mirror".into())), Hosts::Unknown),
        (None, Hosts::Listed),
    ];
    for (source, hosts) in sources {
        assert_eq!(Hosts::of(source.as_ref()), hosts, "{source:?}");
    }

    let right = Sha1::of(b"x").to_string();
    let url = Some("https://cdn.modrinth.com/data/x/versions/y/x.jar".to_owned());
    let file = content_file(url, "x.jar", &right, PackFileSource::Modrinth);
    let download = Download::of_content(&file, Path::new("mods")).unwrap();
    assert_eq!(download.hosts, Hosts::Modrinth);
}

#[test]
fn only_https_on_a_host_of_the_source_is_asked() {
    let guard = Guard::default();
    let edge = "https://edge.forgecdn.net/files/1/2/a.jar";
    let media = "https://mediafilez.forgecdn.net/files/1/2/a.jar";
    let modrinth = "https://cdn.modrinth.com/data/a/versions/b/a.jar";
    let sandbox = "https://sandbox.createrington.com/files/7";
    let allowed = [
        (Hosts::Curseforge, edge),
        (Hosts::Curseforge, media),
        (
            Hosts::Curseforge,
            "https://edge.forgecdn.net:443/files/a.jar",
        ),
        (Hosts::Curseforge, "https://EDGE.forgecdn.net/files/a.jar"),
        (Hosts::Modrinth, modrinth),
        (Hosts::Storage, sandbox),
        (Hosts::Listed, edge),
        (Hosts::Listed, modrinth),
        (Hosts::Listed, sandbox),
        (Hosts::ModrinthPack, modrinth),
        (
            Hosts::ModrinthPack,
            "https://github.com/CaffeineMC/sodium/releases/download/v1/a.jar",
        ),
        (
            Hosts::ModrinthPack,
            "https://raw.githubusercontent.com/a/b/main/a.jar",
        ),
        (
            Hosts::ModrinthPack,
            "https://gitlab.com/a/b/-/releases/v1/downloads/a.jar",
        ),
        (Hosts::Any, "http://127.0.0.1:8080/a.jar"),
    ];
    for (hosts, text) in allowed {
        assert!(guard.allows(hosts, &address(text)), "{hosts:?} {text}");
    }
    let refused = [
        (Hosts::Curseforge, modrinth),
        (Hosts::Curseforge, sandbox),
        (Hosts::Modrinth, edge),
        (Hosts::Modrinth, "https://modrinth.com/a.jar"),
        (Hosts::Storage, "https://createrington.com/files/7"),
        (Hosts::Storage, media),
        (Hosts::Curseforge, "http://edge.forgecdn.net/files/a.jar"),
        (
            Hosts::Curseforge,
            "https://edge.forgecdn.net:8443/files/a.jar",
        ),
        (
            Hosts::Curseforge,
            "https://user@edge.forgecdn.net/files/a.jar",
        ),
        (
            Hosts::Curseforge,
            "https://edge.forgecdn.net@example.com/a.jar",
        ),
        (
            Hosts::Curseforge,
            "https://edge.forgecdn.net.example.com/a.jar",
        ),
        (Hosts::Curseforge, "https://forgecdn.net/files/a.jar"),
        (
            Hosts::Curseforge,
            "https://evil-edge.forgecdn.net/files/a.jar",
        ),
        (Hosts::Curseforge, "https://edge.forgecdn.net./files/a.jar"),
        (Hosts::Listed, "https://example.com/a.jar"),
        (Hosts::Listed, "https://127.0.0.1/a.jar"),
        (Hosts::Listed, "https://localhost/a.jar"),
        (Hosts::Listed, "http://127.0.0.1:8080/a.jar"),
        (Hosts::Listed, "ftp://cdn.modrinth.com/a.jar"),
        (
            Hosts::Listed,
            "https://github.com/a/b/releases/download/v1/a.jar",
        ),
        (Hosts::ModrinthPack, edge),
        (Hosts::ModrinthPack, sandbox),
        (Hosts::ModrinthPack, "https://modrinth.com/a.jar"),
        (Hosts::ModrinthPack, "https://gist.github.com/a/b/a.jar"),
        (
            Hosts::ModrinthPack,
            "http://github.com/a/b/releases/download/v1/a.jar",
        ),
        (Hosts::Unknown, edge),
        (Hosts::Unknown, modrinth),
        (Hosts::Unknown, sandbox),
    ];
    for (hosts, text) in refused {
        assert!(!guard.allows(hosts, &address(text)), "{hosts:?} {text}");
    }
    let github = address("https://github.com/a/b/releases/download/v1/a.jar");
    assert!(guard.follows(
        &github,
        &address("https://objects.githubusercontent.com/github-production-release-asset/1?x=y")
    ));
    assert!(guard.follows(
        &github,
        &address("https://release-assets.githubusercontent.com/github-production-release-asset/1")
    ));
    assert!(!guard.follows(&github, &address("https://example.com/a.jar")));
    assert!(!guard.follows(&address(modrinth), &github));

    let unreadable = Download {
        url: "edge.forgecdn.net/files/a.jar".into(),
        hosts: Hosts::Curseforge,
        path: PathBuf::from("a.jar"),
        size: 1,
        sha1: Sha1::of(b"a"),
    };
    assert!(!guard.admits(&unreadable));
    assert!(guard.admits(&Download {
        hosts: Hosts::Any,
        ..unreadable
    }));
}

#[test]
fn a_redirect_stays_with_the_hosts_of_the_source_it_started_from() {
    let guard = Guard::default();
    let edge = address("https://edge.forgecdn.net/files/1/2/a.jar");
    let media = address("https://mediafilez.forgecdn.net/files/1/2/a.jar");
    let modrinth = address("https://cdn.modrinth.com/data/a/versions/b/a.jar");
    let sandbox = address("https://sandbox.createrington.com/files/7");

    assert!(guard.follows(&edge, &media));
    assert!(guard.follows(&modrinth, &modrinth));
    assert!(guard.follows(&sandbox, &sandbox));
    assert!(!guard.follows(&edge, &modrinth));
    assert!(!guard.follows(&edge, &sandbox));
    assert!(!guard.follows(&modrinth, &media));
    assert!(!guard.follows(&sandbox, &address("https://example.com/7")));
    assert!(!guard.follows(
        &edge,
        &address("http://mediafilez.forgecdn.net/files/1/2/a.jar")
    ));
    assert!(!guard.follows(&edge, &address("http://127.0.0.1/a.jar")));
    assert!(!guard.follows(&address("https://example.com/a.jar"), &media));
}

#[tokio::test]
async fn an_address_off_the_list_is_refused_before_anything_is_asked() {
    let dir = scratch_dir("download-refused-address");
    let site = Site::open().await;
    site.page("/a.jar", b"a.jar");
    site.page("/b.jar", b"b.jar");
    let listed = |name: &str, hosts| Download {
        hosts,
        ..published(&site, &dir, name)
    };

    let strict = Downloader::guarded_for_tests(Guard::default(), None);
    let result = strict
        .fetch(
            vec![
                listed("a.jar", Hosts::Curseforge),
                listed("b.jar", Hosts::Listed),
            ],
            &Progress::new(),
        )
        .await;
    assert_eq!(refused(result), ["a.jar", "b.jar"]);

    let result = downloader()
        .fetch(vec![listed("a.jar", Hosts::Unknown)], &Progress::new())
        .await;
    assert_eq!(refused(result), ["a.jar"]);

    assert!(site.requests().is_empty(), "{:?}", site.requests());
    assert!(!dir.join("a.jar").exists());
    assert!(!dir.join("b.jar").exists());

    strict
        .fetch(vec![listed("a.jar", Hosts::Any)], &Progress::new())
        .await
        .unwrap();
    downloader()
        .fetch(vec![listed("b.jar", Hosts::Modrinth)], &Progress::new())
        .await
        .unwrap();
    assert_eq!(site.requests(), ["/a.jar", "/b.jar"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_redirect_to_another_host_is_refused_and_one_within_the_hosts_followed() {
    let dir = scratch_dir("download-redirect");
    let site = Site::open().await;
    site.page("/a.jar", b"a.jar");
    let target = site.url("/a.jar");
    let within = redirecting(target.clone()).await;
    let away = redirecting(target.replace("127.0.0.1", "localhost")).await;
    let through = |server: SocketAddr| Download {
        url: format!("http://{server}/a.jar"),
        hosts: Hosts::Curseforge,
        ..published(&site, &dir, "a.jar")
    };

    let result = downloader()
        .fetch(vec![through(away)], &Progress::new())
        .await;
    assert_eq!(refused(result), ["a.jar"]);
    assert!(site.requests().is_empty(), "{:?}", site.requests());
    assert!(!dir.join("a.jar").exists());

    downloader()
        .fetch(vec![through(within)], &Progress::new())
        .await
        .unwrap();
    assert_eq!(site.requests(), ["/a.jar"]);
    assert_eq!(std::fs::read(dir.join("a.jar")).unwrap(), b"a.jar");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn storage_files_are_taken_from_the_app_of_this_build() {
    let staging = Guard {
        app: Some(address("https://dev.createrington.com")),
        test_server: false,
    };
    let file = "https://dev.createrington.com/api/launcher/packs/files/7";
    let snapshot = "https://dev.createrington.com/api/launcher/packs/files/snapshot/3";
    let sandbox = "https://sandbox.createrington.com/files/7";
    for (hosts, text) in [
        (Hosts::Storage, file),
        (Hosts::Storage, snapshot),
        (Hosts::Storage, sandbox),
        (Hosts::Listed, file),
    ] {
        assert!(staging.allows(hosts, &address(text)), "{hosts:?} {text}");
    }
    let refused = [
        (
            Hosts::Storage,
            "https://createrington.com/api/launcher/packs/files/7",
        ),
        (
            Hosts::Storage,
            "http://dev.createrington.com/api/launcher/packs/files/7",
        ),
        (
            Hosts::Storage,
            "https://dev.createrington.com:8443/api/launcher/packs/files/7",
        ),
        (
            Hosts::Storage,
            "https://user@dev.createrington.com/api/launcher/packs/files/7",
        ),
        (
            Hosts::Storage,
            "https://dev.createrington.com.example.com/api/launcher/packs/files/7",
        ),
        (Hosts::Curseforge, file),
        (Hosts::Modrinth, file),
        (Hosts::ModrinthPack, file),
        (Hosts::Unknown, file),
    ];
    for (hosts, text) in refused {
        assert!(!staging.allows(hosts, &address(text)), "{hosts:?} {text}");
    }
    assert!(!staging.follows(&address(file), &address(snapshot)));
    assert!(staging.follows(&address(sandbox), &address(file)));
    assert!(!staging.follows(&address(file), &address("https://example.com/7")));
    assert!(!staging.follows(
        &address(file),
        &address("https://cdn.modrinth.com/data/a/versions/b/a.jar")
    ));

    let storage = |url: &str, hosts| Download {
        url: url.into(),
        hosts,
        path: PathBuf::from("7"),
        size: 1,
        sha1: Sha1::of(b"a"),
    };
    assert!(staging.asks_the_app(&storage(file, Hosts::Storage)));
    assert!(staging.asks_the_app(&storage(file, Hosts::Listed)));
    assert!(!staging.asks_the_app(&storage(sandbox, Hosts::Storage)));
    assert!(!staging.asks_the_app(&storage(file, Hosts::Curseforge)));
    assert!(!staging.asks_the_app(&storage(file, Hosts::Any)));

    let development = Guard {
        app: Some(address("http://localhost:5001")),
        test_server: false,
    };
    let local = "http://localhost:5001/api/launcher/packs/files/7";
    assert!(development.allows(Hosts::Storage, &address(local)));
    assert!(development.asks_the_app(&storage(local, Hosts::Storage)));
    assert!(!development.allows(
        Hosts::Storage,
        &address("http://localhost:5002/api/launcher/packs/files/7")
    ));
    assert!(!development.allows(
        Hosts::Storage,
        &address("https://localhost:5001/api/launcher/packs/files/7")
    ));
    assert!(!development.allows(Hosts::Storage, &address(file)));

    let without_app = Guard::default();
    assert!(!without_app.allows(Hosts::Storage, &address(file)));
    assert!(without_app.allows(Hosts::Storage, &address(sandbox)));
}

/// A session whose bearer is renewed each time the app refuses the current one.
struct Tokens(AtomicUsize);

impl Tokens {
    fn current(&self) -> String {
        format!("token-{}", self.0.load(Ordering::SeqCst))
    }
}

impl AppSession for Tokens {
    fn bearer(
        &self,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Option<String>> + Send + '_>> {
        Box::pin(async move { Some(self.current()) })
    }

    fn refused<'a>(
        &'a self,
        bearer: &'a str,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
        Box::pin(async move {
            if bearer == self.current() {
                self.0.fetch_add(1, Ordering::SeqCst);
            }
        })
    }
}

fn app_at(site: &Site) -> Downloader {
    let guard = Guard {
        app: Some(address(&site.url(""))),
        test_server: true,
    };
    let session: Arc<dyn AppSession> = Arc::new(Tokens(AtomicUsize::new(1)));
    Downloader::guarded_for_tests(guard, Some((build(), session)))
}

fn head_of(site: &Site, page: &str) -> Vec<String> {
    let line = format!("get {page} ");
    site.heads()
        .into_iter()
        .filter(|head| head.starts_with(&line))
        .collect()
}

#[tokio::test]
async fn storage_file_on_the_app_is_asked_for_as_the_player_and_a_curseforge_file_is_not() {
    let dir = scratch_dir("download-app-session");
    let site = Site::open().await;
    site.page("/files/7", b"storage.jar");
    site.page("/a.jar", b"a.jar");
    let storage = Download {
        url: site.url("/files/7"),
        hosts: Hosts::Storage,
        path: dir.join("storage.jar"),
        size: 11,
        sha1: Sha1::of(b"storage.jar"),
    };
    let curseforge = Download {
        hosts: Hosts::Curseforge,
        ..published(&site, &dir, "a.jar")
    };

    app_at(&site)
        .fetch(vec![storage.clone(), curseforge.clone()], &Progress::new())
        .await
        .unwrap();

    let [to_app] = head_of(&site, "/files/7").try_into().unwrap();
    assert!(
        to_app.contains("\r\nauthorization: bearer token-1\r\n"),
        "{to_app}"
    );
    assert!(
        to_app.contains("\r\nx-launcher-version: 0.2.0\r\n"),
        "{to_app}"
    );
    assert!(
        to_app.contains("\r\nx-launcher-platform: windows-x86_64\r\n"),
        "{to_app}"
    );
    let [to_curseforge] = head_of(&site, "/a.jar").try_into().unwrap();
    assert!(!to_curseforge.contains("authorization:"), "{to_curseforge}");
    assert!(!to_curseforge.contains("x-launcher-"), "{to_curseforge}");
    assert_eq!(std::fs::read(&storage.path).unwrap(), b"storage.jar");
    assert_eq!(std::fs::read(&curseforge.path).unwrap(), b"a.jar");
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn session_the_app_refuses_is_renewed_once() {
    let dir = scratch_dir("download-app-renew");
    let site = Site::open().await;
    site.page("/files/7", b"storage.jar");
    site.refuse("/files/7", 401, 1, None);
    let storage = Download {
        url: site.url("/files/7"),
        hosts: Hosts::Storage,
        path: dir.join("storage.jar"),
        size: 11,
        sha1: Sha1::of(b"storage.jar"),
    };

    app_at(&site)
        .fetch(vec![storage.clone()], &Progress::new())
        .await
        .unwrap();

    let [first, second] = head_of(&site, "/files/7").try_into().unwrap();
    assert!(
        first.contains("\r\nauthorization: bearer token-1\r\n"),
        "{first}"
    );
    assert!(
        second.contains("\r\nauthorization: bearer token-2\r\n"),
        "{second}"
    );
    assert_eq!(std::fs::read(&storage.path).unwrap(), b"storage.jar");

    site.refuse("/files/7", 401, usize::MAX, None);
    let again = Download {
        path: dir.join("again.jar"),
        ..storage
    };
    let result = app_at(&site).fetch(vec![again], &Progress::new()).await;

    assert!(matches!(
        failed_files(result).as_slice(),
        [DownloadError::Status { status: 401, .. }]
    ));
    assert_eq!(head_of(&site, "/files/7").len(), 4);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn storage_file_without_an_app_session_is_asked_for_once_without_a_bearer() {
    let dir = scratch_dir("download-app-no-session");
    let site = Site::open().await;
    site.page("/files/7", b"storage.jar");
    site.refuse("/files/7", 401, usize::MAX, None);
    let guard = Guard {
        app: Some(address(&site.url(""))),
        test_server: true,
    };
    let downloader = Downloader::guarded_for_tests(guard, Some((build(), Arc::new(NoSession))));
    let storage = Download {
        url: site.url("/files/7"),
        hosts: Hosts::Storage,
        path: dir.join("storage.jar"),
        size: 11,
        sha1: Sha1::of(b"storage.jar"),
    };

    let result = downloader
        .fetch(vec![storage.clone()], &Progress::new())
        .await;

    assert!(matches!(
        failed_files(result).as_slice(),
        [DownloadError::Status { status: 401, .. }]
    ));
    let [only] = head_of(&site, "/files/7").try_into().unwrap();
    assert!(!only.contains("authorization:"), "{only}");
    assert!(only.contains("\r\nx-launcher-version: 0.2.0\r\n"), "{only}");
    assert!(!storage.path.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_redirect_from_the_app_is_not_followed() {
    let dir = scratch_dir("download-app-redirect");
    let site = Site::open().await;
    site.page("/files/7", b"storage.jar");
    let app = redirecting(site.url("/files/7")).await;
    let guard = Guard {
        app: Some(address(&format!("http://{app}"))),
        test_server: true,
    };
    let session: Arc<dyn AppSession> = Arc::new(Tokens(AtomicUsize::new(1)));
    let downloader = Downloader::guarded_for_tests(guard, Some((build(), session)));
    let storage = Download {
        url: format!("http://{app}/files/7"),
        hosts: Hosts::Storage,
        path: dir.join("storage.jar"),
        size: 11,
        sha1: Sha1::of(b"storage.jar"),
    };

    let result = downloader.fetch(vec![storage], &Progress::new()).await;

    assert_eq!(refused(result), ["storage.jar"]);
    assert!(site.requests().is_empty(), "{:?}", site.requests());
    assert!(!dir.join("storage.jar").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_chain_of_redirects_is_given_up_after_the_limit_and_not_tried_again() {
    let dir = scratch_dir("download-redirect-limit");
    let server = redirecting_to_itself().await;
    let download = Download {
        hosts: Hosts::Curseforge,
        ..server.download(&dir, "a.jar", b"a.jar")
    };

    let result = downloader().fetch(vec![download], &Progress::new()).await;

    assert_eq!(refused(result), ["a.jar"]);
    assert_eq!(server.hits(), 1 + REDIRECT_LIMIT);
    assert!(!dir.join("a.jar").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

const WHOLE: &[u8] = b"0123456789abcdefghijklmnopqrstuvwxyz";
const CUT: usize = 20;
const RANGES: &str = "Accept-Ranges: bytes\r\nETag: \"v1\"\r\n";

type Asked = Arc<std::sync::Mutex<Vec<(String, u64)>>>;

async fn serve_raw<F>(progress: &Progress, answer: F) -> (Server, Asked)
where
    F: Fn(usize) -> Vec<u8> + Send + Sync + 'static,
{
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server = Server {
        address: listener.local_addr().unwrap(),
        hits: Arc::default(),
        peak: Arc::default(),
    };
    let asked = Asked::default();
    let (hits, answer) = (server.hits.clone(), Arc::new(answer));
    let (seen, progress) = (asked.clone(), progress.clone());
    tokio::spawn(async move {
        loop {
            let (mut stream, _) = listener.accept().await.unwrap();
            let hit = hits.fetch_add(1, Ordering::SeqCst);
            let (answer, seen, progress) = (answer.clone(), seen.clone(), progress.clone());
            tokio::spawn(async move {
                let head = read_head(&mut stream).await;
                let done = progress.snapshot().done;
                seen.lock().unwrap().push((head, done));
                let _ = stream.write_all(&answer(hit)).await;
            });
        }
    });
    (server, asked)
}

fn reply(status: &str, headers: &str, declared: usize, body: &[u8]) -> Vec<u8> {
    let mut reply = format!(
        "HTTP/1.1 {status}\r\nContent-Length: {declared}\r\n{headers}Connection: close\r\n\r\n"
    )
    .into_bytes();
    reply.extend_from_slice(body);
    reply
}

fn dropped_at_cut(headers: &str) -> Vec<u8> {
    reply("200 OK", headers, WHOLE.len(), &WHOLE[..CUT])
}

fn continued(from: usize, body: &[u8]) -> Vec<u8> {
    let range = format!(
        "Content-Range: bytes {from}-{}/{}\r\n",
        WHOLE.len() - 1,
        WHOLE.len()
    );
    reply("206 Partial Content", &range, WHOLE.len() - from, body)
}

fn header(head: &str, name: &str) -> Option<String> {
    head.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        key.eq_ignore_ascii_case(name)
            .then(|| value.trim().to_owned())
    })
}

fn ranges_asked(asked: &Asked) -> Vec<Option<String>> {
    asked
        .lock()
        .unwrap()
        .iter()
        .map(|(head, _)| header(head, "range"))
        .collect()
}

fn done_when_asked(asked: &Asked) -> Vec<u64> {
    asked
        .lock()
        .unwrap()
        .iter()
        .map(|(_, done)| *done)
        .collect()
}

fn range(from: usize) -> Option<String> {
    Some(format!("bytes={from}-"))
}

#[tokio::test]
async fn dropped_download_goes_on_where_it_stopped() {
    let dir = scratch_dir("download-resume");
    let progress = Progress::new();
    let (server, asked) = serve_raw(&progress, |hit| match hit {
        0 => dropped_at_cut(RANGES),
        _ => continued(CUT, &WHOLE[CUT..]),
    })
    .await;
    let download = server.download(&dir, "runtime.zip", WHOLE);

    downloader()
        .fetch(vec![download.clone()], &progress)
        .await
        .unwrap();

    assert_eq!(std::fs::read(&download.path).unwrap(), WHOLE);
    assert!(!part_path(&download.path).exists());
    assert_eq!(ranges_asked(&asked), [None, range(CUT)]);
    let second = asked.lock().unwrap()[1].0.clone();
    assert_eq!(header(&second, "if-range").as_deref(), Some("\"v1\""));
    assert_eq!(done_when_asked(&asked), [0, CUT as u64]);
    assert_eq!(bytes(&progress), (36, 36));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn validator_from_last_modified_is_sent_when_there_is_no_strong_etag() {
    let dir = scratch_dir("download-resume-modified");
    let modified = "Last-Modified: Tue, 10 Nov 2026 08:00:00 GMT\r\n";
    let headers = format!("Accept-Ranges: bytes\r\nETag: W/\"v1\"\r\n{modified}");
    let progress = Progress::new();
    let (server, asked) = serve_raw(&progress, move |hit| match hit {
        0 => dropped_at_cut(&headers),
        _ => continued(CUT, &WHOLE[CUT..]),
    })
    .await;
    let download = server.download(&dir, "runtime.zip", WHOLE);

    downloader()
        .fetch(vec![download.clone()], &progress)
        .await
        .unwrap();

    assert_eq!(std::fs::read(&download.path).unwrap(), WHOLE);
    let second = asked.lock().unwrap()[1].0.clone();
    assert_eq!(
        header(&second, "if-range").as_deref(),
        Some("Tue, 10 Nov 2026 08:00:00 GMT")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn file_that_changed_on_its_server_is_sent_whole_and_starts_over() {
    let dir = scratch_dir("download-resume-changed");
    let progress = Progress::new();
    let (server, asked) = serve_raw(&progress, |hit| match hit {
        0 => dropped_at_cut(RANGES),
        _ => reply(
            "200 OK",
            "Accept-Ranges: bytes\r\nETag: \"v2\"\r\n",
            WHOLE.len(),
            WHOLE,
        ),
    })
    .await;
    let download = server.download(&dir, "runtime.zip", WHOLE);

    downloader()
        .fetch(vec![download.clone()], &progress)
        .await
        .unwrap();

    assert_eq!(std::fs::read(&download.path).unwrap(), WHOLE);
    assert_eq!(ranges_asked(&asked), [None, range(CUT)]);
    assert_eq!(done_when_asked(&asked), [0, CUT as u64]);
    assert_eq!(bytes(&progress), (36, 36));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn server_without_ranges_or_a_strong_validator_is_asked_for_the_whole_file_again() {
    for (case, headers) in [
        ("none", ""),
        ("no-validator", "Accept-Ranges: bytes\r\n"),
        ("weak", "Accept-Ranges: bytes\r\nETag: W/\"v1\"\r\n"),
        ("not-bytes", "Accept-Ranges: none\r\nETag: \"v1\"\r\n"),
        (
            "encoded",
            "Accept-Ranges: bytes\r\nETag: \"v1\"\r\nContent-Encoding: gzip\r\n",
        ),
    ] {
        let dir = scratch_dir(&format!("download-resume-{case}"));
        let progress = Progress::new();
        let (server, asked) = serve_raw(&progress, move |hit| match hit {
            0 => dropped_at_cut(headers),
            _ => reply("200 OK", headers, WHOLE.len(), WHOLE),
        })
        .await;
        let download = server.download(&dir, "runtime.zip", WHOLE);

        downloader()
            .fetch(vec![download.clone()], &progress)
            .await
            .unwrap();

        assert_eq!(std::fs::read(&download.path).unwrap(), WHOLE, "{case}");
        assert_eq!(ranges_asked(&asked), [None, None], "{case}");
        assert_eq!(done_when_asked(&asked), [0, 0], "{case}");
        assert_eq!(bytes(&progress), (36, 36), "{case}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[tokio::test]
async fn resume_that_does_not_match_is_caught_by_the_hash_and_fetched_whole() {
    let dir = scratch_dir("download-resume-bad");
    let progress = Progress::new();
    let (server, asked) = serve_raw(&progress, |hit| match hit {
        0 => dropped_at_cut(RANGES),
        1 => continued(CUT, &[b'!'; 16]),
        _ => reply("200 OK", RANGES, WHOLE.len(), WHOLE),
    })
    .await;
    let download = server.download(&dir, "runtime.zip", WHOLE);

    downloader()
        .fetch(vec![download.clone()], &progress)
        .await
        .unwrap();

    assert_eq!(std::fs::read(&download.path).unwrap(), WHOLE);
    assert_eq!(ranges_asked(&asked), [None, range(CUT), None]);
    assert_eq!(done_when_asked(&asked), [0, CUT as u64, 0]);
    assert_eq!(bytes(&progress), (36, 36));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn answer_that_does_not_go_on_from_the_part_is_not_appended() {
    for (case, answer) in [
        ("wrong-start", continued(CUT - 4, &WHOLE[CUT - 4..])),
        (
            "unsatisfiable",
            reply("416 Range Not Satisfiable", "", 0, b""),
        ),
    ] {
        let dir = scratch_dir(&format!("download-resume-{case}"));
        let progress = Progress::new();
        let (server, asked) = serve_raw(&progress, move |hit| match hit {
            0 => dropped_at_cut(RANGES),
            1 => answer.clone(),
            _ => reply("200 OK", RANGES, WHOLE.len(), WHOLE),
        })
        .await;
        let download = server.download(&dir, "runtime.zip", WHOLE);

        downloader()
            .fetch(vec![download.clone()], &progress)
            .await
            .unwrap();

        assert_eq!(std::fs::read(&download.path).unwrap(), WHOLE, "{case}");
        assert_eq!(ranges_asked(&asked), [None, range(CUT), None], "{case}");
        assert_eq!(done_when_asked(&asked), [0, CUT as u64, 0], "{case}");
        assert_eq!(bytes(&progress), (36, 36), "{case}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[tokio::test]
async fn download_that_keeps_dropping_goes_on_each_time_and_leaves_nothing_when_it_fails() {
    let dir = scratch_dir("download-resume-fails");
    let progress = Progress::new();
    let (server, asked) = serve_raw(&progress, |hit| match hit {
        0 => dropped_at_cut(RANGES),
        _ => {
            let from = CUT + 4 * (hit - 1);
            continued(from, &WHOLE[from..from + 4])
        }
    })
    .await;
    let download = server.download(&dir, "runtime.zip", WHOLE);

    let result = downloader().fetch(vec![download.clone()], &progress).await;

    assert!(
        matches!(result, Err(DownloadError::Network { .. })),
        "{result:?}"
    );
    assert_eq!(
        ranges_asked(&asked),
        [None, range(CUT), range(CUT + 4), range(CUT + 8)]
    );
    assert_eq!(done_when_asked(&asked), [0, 20, 24, 28]);
    assert_eq!(server.hits(), RETRIES as usize + 1);
    assert!(!part_path(&download.path).exists());
    assert!(!download.path.exists());
    assert_eq!(bytes(&progress), (0, 36));
    let _ = std::fs::remove_dir_all(&dir);
}
