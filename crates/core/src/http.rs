use std::time::Duration;

/// How the launcher names itself to every server it asks: the project, its version and where its makers are found, in the form Modrinth asks of a client.
pub const USER_AGENT: &str = concat!(
    "matejhozlar/createrington-launcher/",
    env!("CARGO_PKG_VERSION"),
    " (createrington.com)"
);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);

/// What every HTTP client of the launcher starts from: its name, and ten seconds to reach a server. The caller adds its own timeout for the whole request and what else it needs.
pub fn client_builder() -> reqwest::ClientBuilder {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(CONNECT_TIMEOUT)
}

#[cfg(test)]
mod tests {
    use launcher_testing::Site;

    use super::*;

    #[test]
    fn the_name_carries_the_version_and_where_to_ask() {
        let version = env!("CARGO_PKG_VERSION");
        assert_eq!(
            USER_AGENT,
            format!("matejhozlar/createrington-launcher/{version} (createrington.com)")
        );
    }

    #[tokio::test]
    async fn a_client_names_the_launcher_to_the_server() {
        let site = Site::open().await;
        site.page("/", "ok");
        let client = client_builder().build().unwrap();

        client.get(site.url("/")).send().await.unwrap();

        assert_eq!(site.requests()[0].header("user-agent"), Some(USER_AGENT));
    }
}
