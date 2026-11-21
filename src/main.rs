mod config;

use crate::config::Config;
use futures::future::try_join_all;
use tokio::time::{interval, Duration};
use tracing_log::log;

const DYNDNS_ENDPOINT: &str = "https://api.domeneshop.no/v0/dyndns/update";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

async fn update_domain(
    client: &reqwest::Client,
    domain: &str,
    config: &Config,
) -> anyhow::Result<()> {
    log::info!("Updating domain: '{}'", domain);
    let mut query: Vec<(&str, &str)> = vec![("hostname", domain)];
    if let Some(myip) = &config.myip {
        query.push(("myip", myip));
    }

    let result = client
        .get(DYNDNS_ENDPOINT)
        .query(&query)
        .basic_auth(&config.token, Some(&config.secret))
        .send()
        .await;

    match result {
        Ok(response) => {
            if response.status().is_success() {
                log::info!("Successfully updated domain: '{}'", domain);
            } else {
                log::error!("Failed to update domain: '{}'", domain);
                log::error!("Response: {:?}", response);
            }
        }
        Err(err) => {
            log::error!("Failed to update domain: '{}'", domain);
            log::error!("Error: {:?}", err);
        }
    }

    Ok(())
}

async fn update_domains(client: &reqwest::Client, config: &Config) {
    log::info!("---- Updating domains ----");
    let futures = config
        .domains
        .iter()
        .map(|domain| update_domain(client, domain, config));
    if let Err(e) = try_join_all(futures).await {
        log::error!("Failed to update domains: {}", e)
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter("domeneshop_ddns=debug")
        .init();

    let config = Config::from_env();
    // Without a timeout, a request whose response is lost (e.g. when the
    // public IP changes mid-flight) waits forever and stalls every later update.
    let client = reqwest::Client::builder()
        .connect_timeout(CONNECT_TIMEOUT)
        .timeout(REQUEST_TIMEOUT)
        .build()?;
    let mut interval = interval(Duration::from_secs(config.interval));
    interval.tick().await;
    loop {
        update_domains(&client, &config).await;
        interval.tick().await;
    }
}
