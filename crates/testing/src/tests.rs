use std::sync::atomic::{AtomicUsize, Ordering};

use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpStream,
};

use super::*;

async fn send(site: &Site, request: &str) -> String {
    let mut stream = TcpStream::connect(site.address()).await.unwrap();
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();
    answer
}

#[test]
fn scratch_folder_is_empty_and_goes_away_with_its_value() {
    let scratch = Scratch::new("testing-scratch");
    let other = Scratch::new("testing-scratch");
    assert_ne!(scratch.path(), other.path());
    assert_eq!(std::fs::read_dir(&*scratch).unwrap().count(), 0);
    std::fs::create_dir_all(scratch.join("deep/folder")).unwrap();
    std::fs::write(scratch.join("deep/folder/file"), b"x").unwrap();
    let path = scratch.to_path_buf();

    drop(scratch);

    assert!(!path.exists());
    assert!(other.exists());
}

#[test]
fn scratch_folder_goes_away_when_the_test_fails() {
    let path = std::thread::spawn(|| {
        let scratch = Scratch::new("testing-failed");
        let path = scratch.to_path_buf();
        std::panic::panic_any(path);
    })
    .join()
    .unwrap_err();

    let path = path.downcast_ref::<std::path::PathBuf>().unwrap();
    assert!(!path.exists());
}

#[tokio::test]
async fn body_is_read_as_far_as_its_length() {
    let site = Site::open().await;
    site.page("/files", r#"{"ok":true}"#);
    let first = "POST /files?x=1 HTTP/1.1\r\nHost: a\r\nContent-Length: 11\r\n\r\n";

    let mut stream = TcpStream::connect(site.address()).await.unwrap();
    stream.write_all(first.as_bytes()).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    stream.write_all(b"hello world").await.unwrap();
    let mut answer = String::new();
    stream.read_to_string(&mut answer).await.unwrap();

    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    assert!(answer.ends_with(r#"{"ok":true}"#), "{answer}");
    let requests = site.requests();
    assert_eq!(requests[0].method, "POST");
    assert_eq!(requests[0].target, "/files?x=1");
    assert_eq!(requests[0].path(), "/files");
    assert_eq!(requests[0].header("CONTENT-length"), Some("11"));
    assert_eq!(requests[0].body_text(), "hello world");
}

#[tokio::test]
async fn answers_go_out_once_then_by_page() {
    let site = Site::open().await;
    site.page("/a", "page");
    site.once("/a", 500, "", "first");
    site.once("/a", 429, "Retry-After: 0\r\n", "");

    let get = "GET /a?q HTTP/1.1\r\n\r\n";
    assert!(send(&site, get).await.starts_with("HTTP/1.1 500 "));
    let limited = send(&site, get).await;
    assert!(limited.starts_with("HTTP/1.1 429 "), "{limited}");
    assert!(limited.contains("Retry-After: 0\r\n"));
    assert!(send(&site, get).await.ends_with("page"));
    assert!(send(&site, "GET /b HTTP/1.1\r\n\r\n")
        .await
        .starts_with("HTTP/1.1 404 "));
    assert_eq!(site.asked_for("/a?q"), 3);
    assert_eq!(site.asked_for("/a"), 0);
    assert_eq!(site.targets(), ["/a?q", "/a?q", "/a?q", "/b"]);
}

#[tokio::test]
async fn held_page_is_answered_once_released() {
    let site = Site::open().await;
    site.page("/slow", "done");
    site.hold("/slow");
    let answered = std::sync::Arc::new(AtomicUsize::new(0));
    let request = tokio::spawn({
        let (address, answered) = (site.address(), answered.clone());
        async move {
            let mut stream = TcpStream::connect(address).await.unwrap();
            stream
                .write_all(b"GET /slow HTTP/1.1\r\n\r\n")
                .await
                .unwrap();
            let mut answer = String::new();
            stream.read_to_string(&mut answer).await.unwrap();
            answered.fetch_add(1, Ordering::SeqCst);
            answer
        }
    });
    until("the request", || site.requests().len() == 1).await;
    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    assert_eq!(answered.load(Ordering::SeqCst), 0);

    site.release("/slow");

    assert!(request.await.unwrap().ends_with("done"));
}

#[tokio::test]
async fn unreachable_url_refuses_the_connection() {
    let url = unreachable_url();
    let address = url.strip_prefix("http://").unwrap();
    assert!(TcpStream::connect(address).await.is_err());
}

#[tokio::test]
async fn site_in_turn_closes_after_its_last_answer() {
    let site = Site::in_turn([(200, "", "one"), (503, "", "")]).await;

    assert!(send(&site, "GET /x HTTP/1.1\r\n\r\n")
        .await
        .ends_with("one"));
    let posted = send(&site, "POST /y HTTP/1.1\r\nContent-Length: 2\r\n\r\nhi").await;
    assert!(posted.starts_with("HTTP/1.1 503 "), "{posted}");

    assert!(TcpStream::connect(site.address()).await.is_err());
    assert_eq!(site.targets(), ["/x", "/y"]);
    assert_eq!(site.requests()[1].body_text(), "hi");
}
