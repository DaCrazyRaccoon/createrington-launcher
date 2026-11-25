use std::fmt;

use launcher_install::Instance;
use launcher_saves::{Saves, SavesError};
use launcher_servers::{InvalidAddress, ServerAddress};

/// Where the game goes once it is up instead of its title screen, when its version can. Outside this crate only `Target::checked` makes one, so the address is one a game can join and the world is one of the instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// Joins the server at this address, written as the game writes it.
    #[non_exhaustive]
    Server { address: String },
    /// Opens the world in this folder of the instance's `saves`.
    #[non_exhaustive]
    World { folder: String },
}

/// Why the game cannot go where it was asked to. The text is what the player reads.
#[derive(Debug, thiserror::Error)]
pub enum TargetRefused {
    #[error("This server address cannot be joined.")]
    Address(#[source] InvalidAddress),
    #[error("This world is no longer in the instance.")]
    World(#[source] SavesError),
    #[error("The game joins a server or opens a world, not both.")]
    Both,
}

impl Target {
    /// What a launch or a shortcut asks for with a server address or the folder of a world of `instance`. `None` with neither: the game shows its title screen.
    pub async fn checked(
        instance: &Instance,
        server: Option<String>,
        world: Option<String>,
        saves: &Saves,
    ) -> Result<Option<Self>, TargetRefused> {
        match (server, world) {
            (Some(_), Some(_)) => Err(TargetRefused::Both),
            (Some(server), None) => {
                let address = ServerAddress::parse(&server).map_err(TargetRefused::Address)?;
                Ok(Some(Self::Server {
                    address: address.to_string(),
                }))
            }
            (None, Some(folder)) => {
                saves
                    .world(instance, &folder)
                    .await
                    .map_err(TargetRefused::World)?;
                Ok(Some(Self::World { folder }))
            }
            (None, None) => Ok(None),
        }
    }

    pub fn server(&self) -> Option<&str> {
        match self {
            Self::Server { address } => Some(address),
            Self::World { .. } => None,
        }
    }

    pub fn world(&self) -> Option<&str> {
        match self {
            Self::World { folder } => Some(folder),
            Self::Server { .. } => None,
        }
    }

    pub(crate) fn feature(&self) -> &'static str {
        match self {
            Self::Server { .. } => "is_quick_play_multiplayer",
            Self::World { .. } => "is_quick_play_singleplayer",
        }
    }

    pub(crate) fn placeholder(&self) -> &'static str {
        match self {
            Self::Server { .. } => "quickPlayMultiplayer",
            Self::World { .. } => "quickPlaySingleplayer",
        }
    }

    pub(crate) fn place(&self) -> &str {
        match self {
            Self::Server { address } => address,
            Self::World { folder } => folder,
        }
    }
}

impl fmt::Display for Target {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Server { address } => write!(formatter, "on {address}"),
            Self::World { folder } => write!(formatter, "in the world {folder}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use launcher_testing::{remove, Scratch};

    use super::*;
    use crate::testing::instance_in;

    fn world_in(instance: &Instance, folder: &str) {
        let path = Saves::folder(instance).join(folder);
        std::fs::create_dir_all(&path).unwrap();
        std::fs::write(path.join("level.dat"), b"level").unwrap();
    }

    #[tokio::test]
    async fn a_server_is_kept_as_the_game_writes_its_address() {
        let dir = Scratch::new("target-server");
        let instance = instance_in(dir.path()).await;
        let saves = Saves::new(remove);

        let asked = Some(" MC.Example.com:25565 ".to_owned());
        let target = Target::checked(&instance, asked, None, &saves)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(target.server(), Some("mc.example.com"));
        assert_eq!(target.world(), None);
        assert_eq!(target.to_string(), "on mc.example.com");

        let other_port = Some("mc.example.com:25566".to_owned());
        let target = Target::checked(&instance, other_port, None, &saves)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(target.server(), Some("mc.example.com:25566"));
    }

    #[tokio::test]
    async fn a_world_has_to_be_in_the_instance() {
        let dir = Scratch::new("target-world");
        let instance = instance_in(dir.path()).await;
        let saves = Saves::new(remove);
        world_in(&instance, "New World");

        let there = Some("New World".to_owned());
        let target = Target::checked(&instance, None, there, &saves)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(target.world(), Some("New World"));
        assert_eq!(target.server(), None);
        assert_eq!(target.to_string(), "in the world New World");

        for gone in ["Deleted", "../New World", ""] {
            let refused = Target::checked(&instance, None, Some(gone.to_owned()), &saves)
                .await
                .unwrap_err();
            assert!(matches!(refused, TargetRefused::World(_)), "{gone}");
            assert_eq!(
                refused.to_string(),
                "This world is no longer in the instance."
            );
        }
    }

    #[tokio::test]
    async fn an_address_no_game_can_join_is_refused() {
        let dir = Scratch::new("target-address");
        let instance = instance_in(dir.path()).await;
        let saves = Saves::new(remove);

        for bad in ["", "mc example com", "mc.example.com:port"] {
            let refused = Target::checked(&instance, Some(bad.to_owned()), None, &saves)
                .await
                .unwrap_err();
            assert!(matches!(refused, TargetRefused::Address(_)), "{bad}");
            assert_eq!(refused.to_string(), "This server address cannot be joined.");
        }
    }

    #[tokio::test]
    async fn a_server_and_a_world_together_are_refused_and_neither_is_the_title_screen() {
        let dir = Scratch::new("target-both");
        let instance = instance_in(dir.path()).await;
        let saves = Saves::new(remove);
        world_in(&instance, "New World");

        let none = Target::checked(&instance, None, None, &saves).await;
        assert_eq!(none.unwrap(), None);

        let server = Some("mc.example.com".to_owned());
        let world = Some("New World".to_owned());
        let refused = Target::checked(&instance, server, world, &saves)
            .await
            .unwrap_err();
        assert!(matches!(refused, TargetRefused::Both));
        assert_eq!(
            refused.to_string(),
            "The game joins a server or opens a world, not both."
        );
    }
}
