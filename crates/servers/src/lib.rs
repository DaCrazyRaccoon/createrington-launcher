mod address;
mod cache;
mod error;
mod heads;
mod list;
mod motd;
mod nbt;
mod ping;
mod resolve;
mod store;

use std::{
    collections::{BTreeSet, HashMap},
    time::Duration,
};

use launcher_core::time::seconds_now;
use launcher_install::{Instance, InstanceId, Layout};
use serde::Serialize;
use tokio::sync::Semaphore;

use crate::{
    cache::{CachedStatus, Kept},
    ping::SampledPlayer,
    resolve::Resolver,
    store::Store,
};

pub use address::{InvalidAddress, ServerAddress};
pub use error::{ServersError, ServersFailure, ServersFailureKind};
pub use motd::StyledText;

const STORE_FILE: &str = "servers.sqlite";
const CACHE_FILE: &str = "servers.sqlite";
const PING_TIMEOUT: Duration = Duration::from_secs(5);
const CHECKS_AT_ONCE: usize = 8;
const SKIN_TIMEOUT: Duration = Duration::from_secs(5);
pub(crate) const PNG_DATA_URL: &str = "data:image/png;base64,";
/// The longest icon that is kept, as the base64 of its PNG: more than any picture of the 64 by 64 pixels the game takes comes to.
pub(crate) const MAX_ICON_BASE64: usize = 32 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum ServerState {
    Online,
    Offline,
    /// Never asked yet.
    Unknown,
}

/// A player a server named as online.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct SeenPlayer {
    pub name: String,
    pub uuid: String,
    pub skin_url: Option<String>,
}

/// What a server last said, as the page draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ServerStatus {
    pub state: ServerState,
    pub online: u32,
    pub max: u32,
    pub players: Vec<SeenPlayer>,
    /// The icon the server sent, as a `data:` address. Newer than the one in the game's list.
    pub favicon: Option<String>,
    /// The message of the day the server last sent, line by line. An offline server keeps the one it showed before.
    pub motd: Vec<Vec<StyledText>>,
    /// In seconds since 1970, `None` until the server was asked once.
    pub checked_at: Option<u64>,
}

impl ServerStatus {
    fn unknown() -> Self {
        Self {
            state: ServerState::Unknown,
            online: 0,
            max: 0,
            players: Vec::new(),
            favicon: None,
            motd: Vec::new(),
            checked_at: None,
        }
    }
}

/// One row of the Servers page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ServerRow {
    /// The address every server is told apart by.
    pub key: String,
    pub name: String,
    pub address: String,
    /// The icon the game's list holds, as a `data:` address.
    pub icon: Option<String>,
    /// The instances whose game lists hold it, in the order they were given. Join starts one of them.
    pub instances: Vec<InstanceId>,
    pub starred: bool,
    pub status: ServerStatus,
}

/// The servers of every modpack and what the launcher keeps about them.
pub struct Servers {
    store: Store,
    cache: cache::Cache,
    resolver: Resolver,
    client: reqwest::Client,
    checks: Semaphore,
}

impl Servers {
    pub fn new(layout: &Layout) -> Result<Self, ServersError> {
        let client = launcher_core::http::client_builder()
            .timeout(SKIN_TIMEOUT)
            .build()
            .map_err(ServersError::Client)?;
        Ok(Self {
            store: Store::open(&layout.data().join(STORE_FILE))?,
            cache: cache::Cache::open(&layout.cache().join(CACHE_FILE))?,
            resolver: Resolver::new(),
            client,
            checks: Semaphore::new(CHECKS_AT_ONCE),
        })
    }

    /// Every server of these instances, in the order of their game lists, the first `MAX_LISTED` of each. A server that several instances list is one row that names them all: the first entry gives the row its name and icon. Each row carries what the server last said. An instance whose list cannot be read contributes nothing.
    pub async fn list(&self, instances: &[Instance]) -> Result<Vec<ServerRow>, ServersError> {
        let stars = self.store.stars().await?;
        let statuses = self.cache.statuses().await?;
        let mut rows: Vec<ServerRow> = Vec::new();
        let mut at: HashMap<String, usize> = HashMap::new();
        for instance in instances {
            let listed = match list::load(instance.folder()).await {
                Ok(listed) => listed,
                Err(error) => {
                    log::warn!("the server list of {} is skipped: {error}", instance.id);
                    continue;
                }
            };
            for listed in listed {
                let Ok(address) = ServerAddress::parse(&listed.address) else {
                    continue;
                };
                let key = address.key();
                if let Some(index) = at.get(&key) {
                    let row = &mut rows[*index];
                    if !row.instances.contains(&instance.id) {
                        row.instances.push(instance.id.clone());
                    }
                    continue;
                }
                at.insert(key.clone(), rows.len());
                rows.push(ServerRow {
                    starred: stars.contains(&key),
                    status: status_of(statuses.get(&key)),
                    key,
                    name: listed.name,
                    address: address.to_string(),
                    icon: listed.icon.map(|icon| format!("{PNG_DATA_URL}{icon}")),
                    instances: vec![instance.id.clone()],
                });
            }
        }
        Ok(rows)
    }

    /// Asks the server with this key how it is doing right now and keeps the answer. A server that does not answer is offline. Only a few servers are asked at once (`CHECKS_AT_ONCE`): a check beyond them waits its turn.
    pub async fn check(&self, key: &str) -> Result<ServerStatus, ServersError> {
        let address = ServerAddress::parse(key)?;
        let key = address.key();
        let _turn = self.checks.acquire().await.ok();
        let (host, port) = self.resolver.target(&address).await;
        let checked_at = seconds_now();
        let answer = ping::ping(
            (&address.host, address.port_or_default()),
            (&host, port),
            PING_TIMEOUT,
        )
        .await;
        let status = match answer {
            Ok(status) => CachedStatus {
                online: true,
                players_online: status.online,
                players_max: status.max,
                sample: status.sample,
                favicon: status.favicon,
                motd: status.motd,
                checked_at,
            },
            Err(error) => {
                log::debug!("{key} did not answer: {error}");
                CachedStatus {
                    online: false,
                    players_online: 0,
                    players_max: 0,
                    sample: Vec::new(),
                    favicon: None,
                    motd: Vec::new(),
                    checked_at,
                }
            }
        };
        let kept = match self.cache.remember_status(&key, status.clone()).await {
            Ok(kept) => kept,
            Err(error) => {
                log::warn!("what {key} answered could not be kept: {error}");
                Kept {
                    favicon: status.favicon.clone(),
                    motd: status.motd.clone(),
                }
            }
        };
        let players = self.heads_of(&status.sample).await;
        Ok(ServerStatus {
            state: if status.online {
                ServerState::Online
            } else {
                ServerState::Offline
            },
            online: status.players_online,
            max: status.players_max,
            players,
            favicon: kept.favicon,
            motd: kept.motd,
            checked_at: Some(checked_at),
        })
    }

    pub async fn star(&self, key: &str, on: bool) -> Result<(), ServersError> {
        let key = ServerAddress::parse(key)?.key();
        Ok(self.store.set_star(&key, on).await?)
    }

    async fn heads_of(&self, sample: &[SampledPlayer]) -> Vec<SeenPlayer> {
        let uuids: BTreeSet<String> = sample
            .iter()
            .filter(|player| heads::is_uuid(&player.uuid))
            .map(|player| player.uuid.clone())
            .collect();
        let uuids: Vec<String> = uuids.into_iter().collect();
        let mut skins = match self.cache.skins(uuids.clone()).await {
            Ok(skins) => skins,
            Err(error) => {
                log::warn!("the skins kept could not be read: {error}");
                HashMap::new()
            }
        };
        let mut lookups = tokio::task::JoinSet::new();
        for uuid in uuids.into_iter().filter(|uuid| !skins.contains_key(uuid)) {
            let client = self.client.clone();
            lookups.spawn(async move {
                let found = heads::skin_url(&client, heads::SESSION_PROFILE_URL, &uuid).await;
                (uuid, found)
            });
        }
        while let Some(joined) = lookups.join_next().await {
            let Ok((uuid, found)) = joined else {
                continue;
            };
            match found {
                Ok(skin) => {
                    if let Err(error) = self.cache.remember_skin(&uuid, skin.clone()).await {
                        log::warn!("the skin of {uuid} could not be kept: {error}");
                    }
                    skins.insert(uuid, skin);
                }
                Err(error) => log::debug!("the skin of {uuid} could not be looked up: {error}"),
            }
        }
        sample
            .iter()
            .map(|player| SeenPlayer {
                name: player.name.clone(),
                uuid: player.uuid.clone(),
                skin_url: skins.get(&player.uuid).cloned().flatten(),
            })
            .collect()
    }
}

fn status_of(cached: Option<&CachedStatus>) -> ServerStatus {
    let Some(cached) = cached else {
        return ServerStatus::unknown();
    };
    ServerStatus {
        state: if cached.online {
            ServerState::Online
        } else {
            ServerState::Offline
        },
        online: cached.players_online,
        max: cached.players_max,
        players: cached
            .sample
            .iter()
            .map(|player| SeenPlayer {
                name: player.name.clone(),
                uuid: player.uuid.clone(),
                skin_url: None,
            })
            .collect(),
        favicon: cached.favicon.clone(),
        motd: cached.motd.clone(),
        checked_at: Some(cached.checked_at),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use launcher_core::config::Channel;
    use launcher_install::Instances;
    use launcher_testing::Scratch;

    use super::*;
    use crate::list::{tests::file, SERVERS_FILE};

    fn servers_in(dir: &Path) -> Servers {
        Servers::new(&Layout::new(dir)).unwrap()
    }

    fn entry(name: &str, address: &str) -> Vec<u8> {
        use crate::nbt::tests::string;
        let mut bytes = Vec::new();
        for (field, value) in [("name", name), ("ip", address), ("icon", "aWNvbg==")] {
            bytes.push(8);
            bytes.extend(string(field));
            bytes.extend(string(value));
        }
        bytes.push(0);
        bytes
    }

    async fn instance_with_list(dir: &Path, channel: Channel, entries: &[Vec<u8>]) -> Instance {
        let instances = Instances::new(dir, channel);
        let instance = instances.list().await.unwrap().remove(0);
        std::fs::create_dir_all(instance.folder()).unwrap();
        std::fs::write(instance.folder().join(SERVERS_FILE), file(entries)).unwrap();
        instance
    }

    #[tokio::test]
    async fn the_games_servers_are_listed_in_order_with_their_stars() {
        let dir = Scratch::new("list");
        let servers = servers_in(&dir);
        let instance = instance_with_list(
            &dir,
            Channel::Dev,
            &[
                entry("Test Server", "mc-test.createrington.com"),
                entry("Main", "MC.createrington.com:25565"),
                entry("Main again", "mc.createrington.com"),
            ],
        )
        .await;
        servers
            .star("MC.createrington.com:25565", true)
            .await
            .unwrap();

        let rows = servers.list(std::slice::from_ref(&instance)).await.unwrap();
        let keys: Vec<_> = rows.iter().map(|row| row.key.as_str()).collect();
        assert_eq!(keys, ["mc-test.createrington.com", "mc.createrington.com"]);
        assert_eq!(rows[1].name, "Main");
        assert_eq!(rows[1].address, "mc.createrington.com");
        assert!(rows[1].starred);
        assert!(!rows[0].starred);
        assert_eq!(
            rows[1].icon.as_deref(),
            Some("data:image/png;base64,aWNvbg==")
        );
        assert_eq!(rows[1].status, ServerStatus::unknown());
        assert_eq!(rows[1].instances, std::slice::from_ref(&instance.id));
        assert!(servers.list(&[]).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_server_that_two_modpacks_list_is_one_row_that_names_both() {
        let dir = Scratch::new("twice");
        let servers = servers_in(&dir);
        let first = instance_with_list(
            &dir,
            Channel::Dev,
            &[
                entry("Main", "mc.createrington.com"),
                entry("Only here", "a.example"),
            ],
        )
        .await;
        let second = instance_with_list(
            &dir.join("other"),
            Channel::Staging,
            &[entry("Same server", "MC.createrington.com")],
        )
        .await;

        let rows = servers
            .list(&[first.clone(), second.clone()])
            .await
            .unwrap();
        let keys: Vec<_> = rows.iter().map(|row| row.key.as_str()).collect();
        assert_eq!(keys, ["mc.createrington.com", "a.example"]);
        assert_eq!(rows[0].name, "Main");
        assert_eq!(rows[0].instances, [first.id.clone(), second.id.clone()]);
        assert_eq!(rows[1].instances, std::slice::from_ref(&first.id));

        let rows = servers.list(&[second.clone(), first]).await.unwrap();
        assert_eq!(rows[0].name, "Same server");
        assert_eq!(rows[0].instances.len(), 2);
        assert_eq!(rows[0].instances[0], second.id);
    }

    #[tokio::test]
    async fn a_modpack_whose_list_cannot_be_read_is_skipped() {
        let dir = Scratch::new("skipped");
        let servers = servers_in(&dir);
        let broken = instance_with_list(&dir, Channel::Dev, &[]).await;
        std::fs::write(broken.folder().join(SERVERS_FILE), [0x1f, 0x8b, 0x08]).unwrap();
        let fine = instance_with_list(
            &dir.join("other"),
            Channel::Staging,
            &[entry("Main", "mc.createrington.com")],
        )
        .await;

        let rows = servers.list(&[broken, fine.clone()]).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].instances, std::slice::from_ref(&fine.id));
    }

    #[tokio::test]
    async fn a_check_remembers_what_the_server_said_for_the_next_list() {
        let dir = Scratch::new("check");
        let servers = servers_in(&dir);
        let port = crate::ping::tests::fake_server(
            r#"{"players":{"max":20,"online":1,"sample":[{"name":"matej","id":"069a79f4-44e9-4726-a5be-fca90e38aaf5"},{"name":"§7Hidden","id":"00000000-0000-0000-0000-000000000000"}]},"favicon":"data:image/png;base64,bmV3","description":"§6Hi"}"#,
            "127.0.0.1",
            None,
        )
        .await;
        let key = format!("127.0.0.1:{port}");
        let instance = instance_with_list(&dir, Channel::Dev, &[entry("Local", &key)]).await;
        servers
            .cache
            .remember_skin(
                "069a79f444e94726a5befca90e38aaf5",
                Some("https://textures.minecraft.net/texture/abc".into()),
            )
            .await
            .unwrap();

        let status = servers.check(&key).await.unwrap();
        assert_eq!(status.state, ServerState::Online);
        assert_eq!((status.online, status.max), (1, 20));
        assert_eq!(status.players.len(), 1);
        assert_eq!(status.players[0].name, "matej");
        assert_eq!(
            status.players[0].skin_url.as_deref(),
            Some("https://textures.minecraft.net/texture/abc")
        );
        assert_eq!(
            status.favicon.as_deref(),
            Some("data:image/png;base64,bmV3")
        );
        assert_eq!(status.motd[0][0].text, "Hi");
        assert_eq!(status.motd[0][0].color.as_deref(), Some("#ffaa00"));

        let rows = servers.list(std::slice::from_ref(&instance)).await.unwrap();
        assert_eq!(rows[0].status.state, ServerState::Online);
        assert_eq!(rows[0].status.online, 1);
        assert_eq!(
            rows[0].status.favicon.as_deref(),
            Some("data:image/png;base64,bmV3")
        );

        let offline = servers.check(&key).await.unwrap();
        assert_eq!(offline.state, ServerState::Offline);
        assert_eq!(
            offline.favicon.as_deref(),
            Some("data:image/png;base64,bmV3")
        );
        assert_eq!(offline.motd[0][0].text, "Hi");
        let rows = servers.list(&[instance]).await.unwrap();
        assert_eq!(rows[0].status.state, ServerState::Offline);
        assert_eq!(rows[0].status.motd[0][0].text, "Hi");
    }

    #[tokio::test]
    async fn only_a_few_servers_are_asked_at_once_and_the_rest_wait_their_turn() {
        use std::sync::{
            atomic::{AtomicUsize, Ordering},
            Arc,
        };

        const ASKED: usize = 40;
        let dir = Scratch::new("at-once");
        let servers = Arc::new(servers_in(&dir));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let key = format!("127.0.0.1:{}", listener.local_addr().unwrap().port());
        let open = Arc::new(AtomicUsize::new(0));
        let most = Arc::new(AtomicUsize::new(0));
        let (counted_open, counted_most) = (open.clone(), most.clone());
        let server = tokio::spawn(async move {
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                let (open, most) = (counted_open.clone(), counted_most.clone());
                tokio::spawn(async move {
                    most.fetch_max(open.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    open.fetch_sub(1, Ordering::SeqCst);
                    drop(stream);
                });
            }
        });

        let mut checks = tokio::task::JoinSet::new();
        for _ in 0..ASKED {
            let (servers, key) = (servers.clone(), key.clone());
            checks.spawn(async move { servers.check(&key).await.unwrap().state });
        }
        let states = checks.join_all().await;

        server.abort();
        assert_eq!(states, vec![ServerState::Offline; ASKED]);
        let most = most.load(Ordering::SeqCst);
        assert!((2..=CHECKS_AT_ONCE).contains(&most), "{most} at once");
    }

    #[tokio::test]
    async fn a_star_or_a_check_needs_a_real_address() {
        let dir = Scratch::new("address");
        let servers = servers_in(&dir);
        assert!(matches!(
            servers.star("not an address", true).await,
            Err(ServersError::Address(_))
        ));
        assert!(matches!(
            servers.check("").await,
            Err(ServersError::Address(InvalidAddress::Empty))
        ));
    }
}
