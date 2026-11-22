use super::*;

#[tokio::test]
async fn body_smaller_than_the_pace_is_not_cut_when_it_comes_after_a_window() {
    let dir = Scratch::new("download-late-small");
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
}

#[tokio::test]
async fn download_that_keeps_pace_is_not_cut_however_long_it_takes() {
    let dir = Scratch::new("download-steady");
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
}

#[tokio::test]
async fn file_listed_twice_is_downloaded_once() {
    let dir = Scratch::new("download-twice");
    let server = serve(|_| (200, b"asset".to_vec())).await;
    let download = server.download(&dir, "asset", b"asset");
    let progress = Progress::new();

    downloader()
        .fetch(vec![download.clone(), download], &progress)
        .await
        .unwrap();

    assert_eq!(server.hits(), 1);
    assert_eq!(bytes(&progress), (5, 5));
}
