use super::*;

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
    let dir = Scratch::new("download-resume");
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
}

#[tokio::test]
async fn validator_from_last_modified_is_sent_when_there_is_no_strong_etag() {
    let dir = Scratch::new("download-resume-modified");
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
}

#[tokio::test]
async fn file_that_changed_on_its_server_is_sent_whole_and_starts_over() {
    let dir = Scratch::new("download-resume-changed");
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
        let dir = Scratch::new(&format!("download-resume-{case}"));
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
    }
}

#[tokio::test]
async fn resume_that_does_not_match_is_caught_by_the_hash_and_fetched_whole() {
    let dir = Scratch::new("download-resume-bad");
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
        let dir = Scratch::new(&format!("download-resume-{case}"));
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
    }
}

#[tokio::test]
async fn download_that_keeps_dropping_goes_on_each_time_and_leaves_nothing_when_it_fails() {
    let dir = Scratch::new("download-resume-fails");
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
}
