use std::time::Duration;

use hickory_resolver::{proto::rr::RData, TokioResolver};
use tokio::sync::OnceCell;

use crate::address::ServerAddress;

const SRV_SERVICE: &str = "_minecraft._tcp";
const LOOKUP_TIMEOUT: Duration = Duration::from_secs(4);

/// Finds where a server really listens, as the game does: a DNS service record for an address without a port, otherwise the address itself.
pub(crate) struct Resolver {
    system: OnceCell<Option<TokioResolver>>,
}

impl Resolver {
    pub(crate) fn new() -> Self {
        Self {
            system: OnceCell::new(),
        }
    }

    /// The host and port to connect to for `address`.
    pub(crate) async fn target(&self, address: &ServerAddress) -> (String, u16) {
        let direct = (address.host.clone(), address.port_or_default());
        if !address.uses_srv() {
            return direct;
        }
        let Some(resolver) = self.system().await else {
            return direct;
        };
        let name = format!("{SRV_SERVICE}.{}.", address.host);
        let lookup = tokio::time::timeout(LOOKUP_TIMEOUT, resolver.srv_lookup(name)).await;
        let Ok(Ok(found)) = lookup else {
            return direct;
        };
        let best = found
            .answers()
            .iter()
            .filter_map(|record| match &record.data {
                RData::SRV(srv) => Some(srv),
                _ => None,
            })
            .min_by_key(|srv| (srv.priority, std::cmp::Reverse(srv.weight)));
        match best {
            Some(srv) => {
                let host = srv.target.to_utf8();
                let host = host.strip_suffix('.').unwrap_or(&host).to_owned();
                log::debug!("{} listens at {host}:{}", address.host, srv.port);
                (host, srv.port)
            }
            None => direct,
        }
    }

    async fn system(&self) -> Option<&TokioResolver> {
        self.system
            .get_or_init(|| async {
                let built = TokioResolver::builder_tokio().and_then(|builder| builder.build());
                match built {
                    Ok(resolver) => Some(resolver),
                    Err(error) => {
                        log::warn!("the system's DNS cannot be asked for service records: {error}");
                        None
                    }
                }
            })
            .await
            .as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_address_with_a_port_or_an_ip_is_its_own_target() {
        let resolver = Resolver::new();
        let with_port = ServerAddress::parse("mc.example.org:25566").unwrap();
        assert_eq!(
            resolver.target(&with_port).await,
            ("mc.example.org".to_owned(), 25566)
        );
        let ip = ServerAddress::parse("127.0.0.1").unwrap();
        assert_eq!(resolver.target(&ip).await, ("127.0.0.1".to_owned(), 25565));
    }
}
