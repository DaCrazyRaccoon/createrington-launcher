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

use std::{collections::HashMap, time::Duration};

use launcher_install::{Instance, InstanceId, Layout};
use serde::Serialize;

use crate::{cache::CachedStatus, resolve::Resolver, store::Store};

pub use address::{InvalidAddress, ServerAddress, DEFAULT_PORT};
pub use error::{ServersError, ServersFailure};
pub use list::{read_server_list, ListedServer, SERVERS_FILE};
pub use motd::StyledText;
pub use ping::{PingError, SampledPlayer, Status};
pub use store::AddedServer;

const STORE_FILE: &str = "servers.sqlite";
const CACHE_FILE: &str = "servers.sqlite";
const PING_TIMEOUT: Duration = Duration::from_secs(5);
const SKIN_TIMEOUT: Duration = Duration::from_secs(5);
const USER_AGENT: &str = concat!("createrington-launcher/", env!("CARGO_PKG_VERSION"));
const PNG_DATA_URL: &str = "data:image/png;base64,";

/// Where a server in the list comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ServerOrigin {
    /// The game's own list of the modpack.
    Game,
    /// Added in the launcher, never written into the game's list.
    Launcher,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ServerState {
    Online,
    Offline,
    /// Never asked yet.
    Unknown,
}

/// A player a server named as online.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SeenPlayer {
    pub name: String,
    pub uuid: String,
    pub skin_url: Option<String>,
}

/// What a server last said, as the page draws it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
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
#[serde(rename_all = "camelCase")]
pub struct ServerRow {
    /// The address every server is told apart by.
    pub key: String,
    pub name: String,
    pub address: String,
    /// The icon the game's list holds, as a `data:` address.
    pub icon: Option<String>,
    /// The instances that list it, in the order they were given. Join starts one of them.
    pub instances: Vec<InstanceId>,
    pub origin: ServerOrigin,
    pub starred: bool,
    /// Hidden on the page by the player. It stays in the game's list.
    pub hidden: bool,
    pub status: ServerStatus,
}

/// The servers of every modpack and what the launcher keeps about them.
pub struct Servers {
    store: Store,
    cache: cache::Cache,
    resolver: Resolver,
    client: reqwest::Client,
}

impl Servers {
    pub fn new(layout: &Layout) -> Result<Self, ServersError> {
        let client = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(SKIN_TIMEOUT)
            .build()
            .map_err(ServersError::Client)?;
        Ok(Self {
            store: Store::open(&layout.data().join(STORE_FILE))?,
            cache: cache::Cache::open(&layout.cache().join(CACHE_FILE))?,
            resolver: Resolver::new(),
            client,
        })
    }

    /// Every server of these instances, in the order of their game lists, then the ones added in the launcher. A server that several instances list is one row that names them all: the first game entry gives the row its name and icon. Each row carries what the server last said.
    pub async fn list(&self, instances: &[Instance]) -> Result<Vec<ServerRow>, ServersError> {
        let stars = self.store.stars().await?;
        let hidden = self.store.hidden().await?;
        let statuses = self.cache.statuses().await?;
        let mut rows: Vec<ServerRow> = Vec::new();
        let mut at: HashMap<String, usize> = HashMap::new();
        let mut also = |rows: &mut Vec<ServerRow>, key: &str, instance: &InstanceId| {
            let Some(index) = at.get(key) else {
                at.insert(key.to_owned(), rows.len());
                return false;
            };
            let row = &mut rows[*index];
            if !row.instances.contains(instance) {
                row.instances.push(instance.clone());
            }
            true
        };
        for instance in instances {
            for listed in list::load(instance.folder()).await? {
                let Ok(address) = ServerAddress::parse(&listed.address) else {
                    continue;
                };
                let key = address.key();
                if also(&mut rows, &key, &instance.id) {
                    continue;
                }
                rows.push(ServerRow {
                    starred: stars.contains(&key),
                    hidden: hidden.contains(&key),
                    status: status_of(statuses.get(&key)),
                    key,
                    name: listed.name,
                    address: address.to_string(),
                    icon: listed.icon.map(|icon| format!("{PNG_DATA_URL}{icon}")),
                    instances: vec![instance.id.clone()],
                    origin: ServerOrigin::Game,
                });
            }
        }
        for added in self.store.added().await? {
            let Some(instance) = instances
                .iter()
                .find(|instance| instance.id.to_string() == added.instance)
            else {
                continue;
            };
            if also(&mut rows, &added.key, &instance.id) {
                continue;
            }
            rows.push(ServerRow {
                starred: stars.contains(&added.key),
                hidden: hidden.contains(&added.key),
                status: status_of(statuses.get(&added.key)),
                address: added.address,
                key: added.key,
                name: added.name,
                icon: None,
                instances: vec![instance.id.clone()],
                origin: ServerOrigin::Launcher,
            });
        }
        Ok(rows)
    }

    /// Asks the server with this key how it is doing right now and keeps the answer. A server that does not answer is offline.
    pub async fn check(&self, key: &str) -> Result<ServerStatus, ServersError> {
        let address = ServerAddress::parse(key)?;
        let (host, port) = self.resolver.target(&address).await;
        let checked_at = store::now().try_into().unwrap_or_default();
        let answer = ping::ping(&address.host, (&host, port), PING_TIMEOUT).await;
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
        self.cache.remember_status(key, status.clone()).await?;
        let players = self.heads_of(&status.sample).await?;
        Ok(ServerStatus {
            state: if status.online {
                ServerState::Online
            } else {
                ServerState::Offline
            },
            online: status.players_online,
            max: status.players_max,
            players,
            favicon: status.favicon,
            motd: status.motd,
            checked_at: Some(checked_at),
        })
    }

    pub async fn star(&self, key: &str, on: bool) -> Result<(), ServersError> {
        ServerAddress::parse(key)?;
        Ok(self.store.set_star(key, on).await?)
    }

    /// Hides a server on the page or shows it again. The game's list is not touched.
    pub async fn hide(&self, key: &str, on: bool) -> Result<(), ServersError> {
        ServerAddress::parse(key)?;
        Ok(self.store.set_hidden(key, on).await?)
    }

    /// Adds a server to the launcher's own list, for `instance`. Refused when any instance already lists its address.
    pub async fn add(
        &self,
        instances: &[Instance],
        instance: &InstanceId,
        name: &str,
        address: &str,
    ) -> Result<ServerRow, ServersError> {
        let parsed = ServerAddress::parse(address)?;
        let key = parsed.key();
        if self.list(instances).await?.iter().any(|row| row.key == key) {
            return Err(ServersError::AlreadyListed);
        }
        let name = name.trim();
        let added = AddedServer {
            key: key.clone(),
            name: if name.is_empty() {
                parsed.to_string()
            } else {
                name.to_owned()
            },
            address: parsed.to_string(),
            instance: instance.to_string(),
            added_at: store::now().try_into().unwrap_or_default(),
        };
        self.store.add(added.clone()).await?;
        let statuses = self.cache.statuses().await?;
        Ok(ServerRow {
            status: status_of(statuses.get(&key)),
            key,
            name: added.name,
            address: added.address,
            icon: None,
            instances: vec![instance.clone()],
            origin: ServerOrigin::Launcher,
            starred: false,
            hidden: false,
        })
    }

    /// Forgets a server added in the launcher.
    pub async fn remove(&self, key: &str) -> Result<(), ServersError> {
        if !self.store.remove(key).await? {
            return Err(ServersError::NotAdded);
        }
        Ok(())
    }

    async fn heads_of(&self, sample: &[SampledPlayer]) -> Result<Vec<SeenPlayer>, ServersError> {
        let uuids: Vec<String> = sample
            .iter()
            .filter(|player| heads::is_uuid(&player.uuid))
            .map(|player| player.uuid.clone())
            .collect();
        let mut skins = self.cache.skins(uuids.clone()).await?;
        let mut lookups = tokio::task::JoinSet::new();
        for uuid in uuids.into_iter().filter(|uuid| !skins.contains_key(uuid)) {
            let client = self.client.clone();
            lookups.spawn(async move {
                let found = heads::skin_url(&client, &uuid).await;
                (uuid, found)
            });
        }
        while let Some(joined) = lookups.join_next().await {
            let Ok((uuid, found)) = joined else {
                continue;
            };
            match found {
                Ok(skin) => {
                    self.cache.remember_skin(&uuid, skin.clone()).await?;
                    skins.insert(uuid, skin);
                }
                Err(error) => log::debug!("the skin of {uuid} could not be looked up: {error}"),
            }
        }
        Ok(sample
            .iter()
            .map(|player| SeenPlayer {
                name: player.name.clone(),
                uuid: player.uuid.clone(),
                skin_url: skins.get(&player.uuid).cloned().flatten(),
            })
            .collect())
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
    use std::path::{Path, PathBuf};

    use launcher_core::config::Channel;
    use launcher_install::Instances;

    use super::*;
    use crate::list::tests::file;

    fn scratch_dir(test: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("launcher-servers-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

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

    async fn instance_with_list(dir: &Path, entries: &[Vec<u8>]) -> Instance {
        let instances = Instances::new(dir, Channel::Dev);
        let instance = instances.list().await.unwrap().remove(0);
        std::fs::create_dir_all(instance.folder()).unwrap();
        std::fs::write(instance.folder().join(SERVERS_FILE), file(entries)).unwrap();
        instance
    }

    #[tokio::test]
    async fn the_games_servers_come_first_and_an_added_twin_is_one_row() {
        let dir = scratch_dir("list");
        let servers = servers_in(&dir);
        let instance = instance_with_list(
            &dir,
            &[
                entry("Test Server", "mc-test.createrington.com"),
                entry("Main", "MC.createrington.com:25565"),
            ],
        )
        .await;
        let instances = [instance.clone()];

        let twin = servers
            .add(&instances, &instance.id, "Twin", "mc.createrington.com")
            .await;
        assert!(matches!(twin, Err(ServersError::AlreadyListed)));
        let added = servers
            .add(&instances, &instance.id, "  ", "Play.Example.org:1234")
            .await
            .unwrap();
        assert_eq!(added.name, "play.example.org:1234");
        assert_eq!(added.origin, ServerOrigin::Launcher);
        servers.star("mc.createrington.com", true).await.unwrap();

        let rows = servers.list(&instances).await.unwrap();
        let keys: Vec<_> = rows.iter().map(|row| row.key.as_str()).collect();
        assert_eq!(
            keys,
            [
                "mc-test.createrington.com",
                "mc.createrington.com",
                "play.example.org:1234"
            ]
        );
        assert_eq!(rows[1].name, "Main");
        assert_eq!(rows[1].address, "mc.createrington.com");
        assert!(rows[1].starred);
        assert_eq!(rows[1].origin, ServerOrigin::Game);
        assert_eq!(
            rows[1].icon.as_deref(),
            Some("data:image/png;base64,aWNvbg==")
        );
        assert_eq!(rows[1].status, ServerStatus::unknown());
        assert_eq!(rows[2].instances, std::slice::from_ref(&instance.id));
        assert_eq!(rows[2].icon, None);

        servers.remove("play.example.org:1234").await.unwrap();
        assert!(matches!(
            servers.remove("mc.createrington.com").await,
            Err(ServersError::NotAdded)
        ));
        assert_eq!(servers.list(&instances).await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn a_server_that_two_modpacks_list_is_one_row_that_names_both() {
        let dir = scratch_dir("twice");
        let servers = servers_in(&dir);
        let first = instance_with_list(
            &dir,
            &[
                entry("Main", "mc.createrington.com"),
                entry("Only here", "a.example"),
            ],
        )
        .await;
        let other_dir = dir.join("other");
        let instances = Instances::new(&other_dir, Channel::Staging);
        let second = instances.list().await.unwrap().remove(0);
        std::fs::create_dir_all(second.folder()).unwrap();
        std::fs::write(
            second.folder().join(SERVERS_FILE),
            file(&[entry("Same server", "MC.createrington.com")]),
        )
        .unwrap();
        servers
            .add(
                &[first.clone(), second.clone()],
                &second.id,
                "Mine",
                "b.example",
            )
            .await
            .unwrap();

        let rows = servers
            .list(&[first.clone(), second.clone()])
            .await
            .unwrap();
        let keys: Vec<_> = rows.iter().map(|row| row.key.as_str()).collect();
        assert_eq!(keys, ["mc.createrington.com", "a.example", "b.example"]);
        assert_eq!(rows[0].name, "Main");
        assert_eq!(rows[0].instances, [first.id.clone(), second.id.clone()]);
        assert_eq!(rows[1].instances, std::slice::from_ref(&first.id));
        assert_eq!(rows[2].instances, std::slice::from_ref(&second.id));

        let rows = servers.list(&[second.clone(), first]).await.unwrap();
        assert_eq!(rows[0].name, "Same server");
        assert_eq!(rows[0].instances.len(), 2);
        assert_eq!(rows[0].instances[0], second.id);
    }

    #[tokio::test]
    async fn an_added_server_of_an_instance_that_is_gone_is_not_listed() {
        let dir = scratch_dir("gone");
        let servers = servers_in(&dir);
        let instance = instance_with_list(&dir, &[]).await;
        servers
            .add(
                std::slice::from_ref(&instance),
                &instance.id,
                "Mine",
                "a.example",
            )
            .await
            .unwrap();
        assert_eq!(servers.list(&[instance]).await.unwrap().len(), 1);
        assert_eq!(servers.list(&[]).await.unwrap().len(), 0);
    }

    #[tokio::test]
    async fn a_check_remembers_what_the_server_said_for_the_next_list() {
        let dir = scratch_dir("check");
        let servers = servers_in(&dir);
        let port = crate::ping::tests::fake_server(
            r#"{"players":{"max":20,"online":1,"sample":[{"name":"anon","id":"not-an-id"}]},"favicon":"data:image/png;base64,bmV3"}"#,
            "127.0.0.1",
        )
        .await;
        let key = format!("127.0.0.1:{port}");
        let instance = instance_with_list(&dir, &[entry("Local", &key)]).await;

        let status = servers.check(&key).await.unwrap();
        assert_eq!(status.state, ServerState::Online);
        assert_eq!((status.online, status.max), (1, 20));
        assert_eq!(status.players[0].name, "anon");
        assert_eq!(status.players[0].skin_url, None);
        assert_eq!(
            status.favicon.as_deref(),
            Some("data:image/png;base64,bmV3")
        );

        let rows = servers.list(std::slice::from_ref(&instance)).await.unwrap();
        assert_eq!(rows[0].status.state, ServerState::Online);
        assert_eq!(rows[0].status.online, 1);
        assert_eq!(
            rows[0].status.favicon.as_deref(),
            Some("data:image/png;base64,bmV3")
        );

        let offline = servers.check(&key).await.unwrap();
        assert_eq!(offline.state, ServerState::Offline);
        assert_eq!(offline.favicon, None);
        let rows = servers.list(&[instance]).await.unwrap();
        assert_eq!(rows[0].status.state, ServerState::Offline);
        assert_eq!(
            rows[0].status.favicon.as_deref(),
            Some("data:image/png;base64,bmV3")
        );
    }

    #[tokio::test]
    async fn a_star_or_a_check_needs_a_real_address() {
        let dir = scratch_dir("address");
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
