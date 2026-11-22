use super::*;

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
    let dir = Scratch::new("download-app-session");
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
}

#[tokio::test]
async fn session_the_app_refuses_is_renewed_once() {
    let dir = Scratch::new("download-app-renew");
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

    site.answer("/files/7", 401, "", "");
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
}

#[tokio::test]
async fn storage_file_without_an_app_session_is_asked_for_once_without_a_bearer() {
    let dir = Scratch::new("download-app-no-session");
    let site = Site::open().await;
    site.page("/files/7", b"storage.jar");
    site.answer("/files/7", 401, "", "");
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
}

#[tokio::test]
async fn a_redirect_from_the_app_is_not_followed() {
    let dir = Scratch::new("download-app-redirect");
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
    assert!(site.targets().is_empty(), "{:?}", site.targets());
    assert!(!dir.join("storage.jar").exists());
}

#[tokio::test]
async fn a_chain_of_redirects_is_given_up_after_the_limit_and_not_tried_again() {
    let dir = Scratch::new("download-redirect-limit");
    let server = redirecting_to_itself().await;
    let download = Download {
        hosts: Hosts::Curseforge,
        ..server.download(&dir, "a.jar", b"a.jar")
    };

    let result = downloader().fetch(vec![download], &Progress::new()).await;

    assert_eq!(refused(result), ["a.jar"]);
    assert_eq!(server.hits(), 1 + REDIRECT_LIMIT);
    assert!(!dir.join("a.jar").exists());
}
