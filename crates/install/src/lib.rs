mod download;
mod error;
mod hash;
mod installer;
mod java;
mod layout;
mod lock;
pub mod marker;
mod metadata;
mod minecraft;
mod mojang;
mod profile;
mod progress;
mod rules;

pub use download::{Download, DownloadError, Downloader};
pub use error::{InstallError, InstallFailure};
pub use hash::{InvalidSha1, Sha1};
pub use installer::{InstallStatus, Installer, Step};
pub use java::JavaRuntime;
pub use layout::Layout;
pub use lock::SharedLock;
pub use marker::InstalledFile;
pub use profile::LaunchProfile;
pub use progress::{Progress, ProgressSnapshot};

#[cfg(test)]
pub(crate) mod testing {
    use std::{
        collections::HashMap,
        net::SocketAddr,
        path::PathBuf,
        sync::{Arc, Mutex},
    };

    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    #[derive(Default)]
    struct Pages {
        bodies: HashMap<String, Vec<u8>>,
        requests: Vec<String>,
    }

    pub(crate) struct Site {
        address: SocketAddr,
        pages: Arc<Mutex<Pages>>,
    }

    impl Site {
        pub(crate) async fn open() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let site = Self {
                address: listener.local_addr().unwrap(),
                pages: Arc::default(),
            };
            let pages = site.pages.clone();
            tokio::spawn(async move {
                loop {
                    let (mut stream, _) = listener.accept().await.unwrap();
                    let pages = pages.clone();
                    tokio::spawn(async move {
                        let mut request = Vec::new();
                        let mut chunk = [0u8; 1024];
                        while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                            let read = stream.read(&mut chunk).await.unwrap_or(0);
                            if read == 0 {
                                return;
                            }
                            request.extend_from_slice(&chunk[..read]);
                        }
                        let request = String::from_utf8_lossy(&request).into_owned();
                        let path = request.split(' ').nth(1).unwrap_or_default().to_owned();
                        let body = {
                            let mut pages = pages.lock().unwrap();
                            pages.requests.push(path.clone());
                            pages.bodies.get(&path).cloned()
                        };
                        let (status, body) = match body {
                            Some(body) => (200, body),
                            None => (404, Vec::new()),
                        };
                        let head = format!(
                            "HTTP/1.1 {status} Answer\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = stream.write_all(head.as_bytes()).await;
                        let _ = stream.write_all(&body).await;
                    });
                }
            });
            site
        }

        pub(crate) fn url(&self, path: &str) -> String {
            format!("http://{}{path}", self.address)
        }

        pub(crate) fn page(&self, path: &str, body: &[u8]) {
            let mut pages = self.pages.lock().unwrap();
            pages.bodies.insert(path.to_owned(), body.to_vec());
        }

        pub(crate) fn remove(&self, path: &str) {
            self.pages.lock().unwrap().bodies.remove(path);
        }

        pub(crate) fn requests(&self) -> Vec<String> {
            self.pages.lock().unwrap().requests.clone()
        }
    }

    pub(crate) fn scratch_dir(test: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("launcher-install-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
