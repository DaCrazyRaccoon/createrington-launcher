use super::*;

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
    let dir = Scratch::new("download-refused-address");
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

    assert!(site.targets().is_empty(), "{:?}", site.targets());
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
    assert_eq!(site.targets(), ["/a.jar", "/b.jar"]);
}

#[tokio::test]
async fn a_redirect_to_another_host_is_refused_and_one_within_the_hosts_followed() {
    let dir = Scratch::new("download-redirect");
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
    assert!(site.targets().is_empty(), "{:?}", site.targets());
    assert!(!dir.join("a.jar").exists());

    downloader()
        .fetch(vec![through(within)], &Progress::new())
        .await
        .unwrap();
    assert_eq!(site.targets(), ["/a.jar"]);
    assert_eq!(std::fs::read(dir.join("a.jar")).unwrap(), b"a.jar");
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
