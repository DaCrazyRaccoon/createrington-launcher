use serde::Serialize;

const PLAY: &str = "--play";
const SERVER: &str = "--server";
const WORLD: &str = "--world";

/// What a shortcut asks the launcher to start: an instance, and the server the game joins or the world it opens once it is up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct LaunchRequest {
    pub instance: String,
    pub server: Option<String>,
    /// The folder of the world under the instance's `saves`.
    pub world: Option<String>,
}

fn filled(value: Option<String>) -> Option<String> {
    value.filter(|value| !value.trim().is_empty())
}

impl LaunchRequest {
    /// Reads the request from a command line without the program's name. `None` when it names no instance.
    pub fn from_args<I, S>(args: I) -> Option<Self>
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let mut instance = None;
        let mut server = None;
        let mut world = None;
        let mut args = args.into_iter().map(Into::into);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                PLAY => instance = args.next(),
                SERVER => server = args.next(),
                WORLD => world = args.next(),
                _ => {}
            }
        }
        Some(Self {
            instance: filled(instance)?,
            server: filled(server),
            world: filled(world),
        })
    }

    /// The command line that asks for this request, as `from_args` reads it.
    pub fn args(&self) -> Vec<String> {
        let mut args = vec![PLAY.to_owned(), self.instance.clone()];
        if let Some(server) = &self.server {
            args.extend([SERVER.to_owned(), server.clone()]);
        }
        if let Some(world) = &self.world {
            args.extend([WORLD.to_owned(), world.clone()]);
        }
        args
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_an_instance_and_a_server() {
        let request = LaunchRequest::from_args(["--play", "abc", "--server", "mc.example.com"]);
        assert_eq!(
            request,
            Some(LaunchRequest {
                instance: "abc".into(),
                server: Some("mc.example.com".into()),
                world: None,
            })
        );
    }

    #[test]
    fn reads_an_instance_and_a_world() {
        let request = LaunchRequest::from_args(["--play", "abc", "--world", "New World (2)"]);
        assert_eq!(
            request,
            Some(LaunchRequest {
                instance: "abc".into(),
                server: None,
                world: Some("New World (2)".into()),
            })
        );
    }

    #[test]
    fn reads_an_instance_alone_between_other_arguments() {
        let request = LaunchRequest::from_args(["--minimized", "--play", "abc"]);
        assert_eq!(
            request,
            Some(LaunchRequest {
                instance: "abc".into(),
                server: None,
                world: None,
            })
        );
    }

    #[test]
    fn asks_for_nothing_without_an_instance() {
        assert_eq!(LaunchRequest::from_args(Vec::<String>::new()), None);
        assert_eq!(
            LaunchRequest::from_args(["--server", "mc.example.com"]),
            None
        );
        assert_eq!(LaunchRequest::from_args(["--play"]), None);
        assert_eq!(LaunchRequest::from_args(["--play", " "]), None);
    }

    #[test]
    fn writes_the_arguments_it_reads() {
        let request = LaunchRequest {
            instance: "abc".into(),
            server: Some("mc.example.com:25566".into()),
            world: None,
        };
        assert_eq!(LaunchRequest::from_args(request.args()), Some(request));
        let world = LaunchRequest {
            instance: "abc".into(),
            server: None,
            world: Some("New World".into()),
        };
        assert_eq!(world.args(), ["--play", "abc", "--world", "New World"]);
        assert_eq!(LaunchRequest::from_args(world.args()), Some(world));
        let alone = LaunchRequest {
            instance: "abc".into(),
            server: None,
            world: None,
        };
        assert_eq!(alone.args(), ["--play", "abc"]);
    }
}
