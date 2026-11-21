use super::*;

pub(crate) const SERVER_DELAY: Duration = Duration::from_millis(50);
pub(crate) const STALLED_SIZE: u64 = 200_000;

pub(crate) struct Server {
    pub(crate) address: SocketAddr,
    pub(crate) hits: Arc<AtomicUsize>,
    pub(crate) peak: Arc<AtomicUsize>,
}

impl Server {
    pub(crate) fn hits(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }

    pub(crate) fn download(&self, dir: &Path, name: &str, published: &[u8]) -> Download {
        Download {
            url: format!("http://{}/{name}", self.address),
            hosts: Hosts::Any,
            path: dir.join(name),
            size: published.len() as u64,
            sha1: Sha1::of(published),
        }
    }
}

pub(crate) async fn serve<F>(answer: F) -> Server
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

pub(crate) async fn read_head(stream: &mut TcpStream) -> String {
    let request = read_request(stream).await;
    request.map(|request| request.head).unwrap_or_default()
}

pub(crate) async fn stall_halfway(stream: &mut TcpStream) {
    let head = format!("HTTP/1.1 200 Answer\r\nContent-Length: {STALLED_SIZE}\r\n\r\n");
    stream.write_all(head.as_bytes()).await.unwrap();
    let half = vec![b'x'; STALLED_SIZE as usize / 2];
    stream.write_all(&half).await.unwrap();
    tokio::time::sleep(Duration::from_secs(60)).await;
}

pub(crate) fn stalled(address: SocketAddr, dir: &Path) -> Download {
    Download {
        url: format!("http://{address}/slow"),
        hosts: Hosts::Any,
        path: dir.join("slow"),
        size: STALLED_SIZE,
        sha1: Sha1::of(b"never reached"),
    }
}

pub(crate) fn downloader() -> Downloader {
    Downloader::for_tests()
}

pub(crate) fn paced() -> Downloader {
    Downloader::paced_for_tests()
}

pub(crate) fn bytes(progress: &Progress) -> (u64, u64) {
    let ProgressSnapshot { done, total, .. } = progress.snapshot();
    (done, total)
}

pub(crate) fn files(progress: &Progress) -> (u64, u64) {
    let snapshot = progress.snapshot();
    (snapshot.files_done, snapshot.files_total)
}

pub(crate) fn failed_files(result: Result<(), DownloadError>) -> Vec<DownloadError> {
    match result {
        Err(DownloadError::Files(failed)) => failed,
        other => panic!("expected failed files, got {other:?}"),
    }
}

pub(crate) fn published(site: &Site, dir: &Path, name: &str) -> Download {
    Download {
        url: site.url(&format!("/{name}")),
        hosts: Hosts::Any,
        path: dir.join(name),
        size: name.len() as u64,
        sha1: Sha1::of(name.as_bytes()),
    }
}

pub(crate) fn content_file(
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

pub(crate) fn address(text: &str) -> Url {
    Url::parse(text).unwrap()
}

pub(crate) async fn redirecting(target: String) -> SocketAddr {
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

pub(crate) async fn redirecting_to_itself() -> Server {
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

pub(crate) fn refused(result: Result<(), DownloadError>) -> Vec<String> {
    failed_files(result)
        .into_iter()
        .map(|error| match error {
            DownloadError::Address { name } => name,
            other => panic!("expected a refused address, got {other:?}"),
        })
        .collect()
}
