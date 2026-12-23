//! The Heem server program: reads its options, starts the server and runs until Ctrl-C.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use heem_server::{ServerConfig, start};
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// The data folder when none is given.
const DEFAULT_DATA_DIR: &str = "/var/lib/heem";

/// Read the options: `--data-dir`, `--admin-dir`, `--https-port` and
/// `--http-port`. The data folder can also come from the `HEEM_DATA_DIR`
/// environment variable, and the admin panel's folder from `HEEM_ADMIN_DIR`.
fn read_config(
    mut arguments: impl Iterator<Item = String>,
    data_dir_from_environment: Option<String>,
    admin_dir_from_environment: Option<String>,
) -> Result<ServerConfig, String> {
    let mut data_dir = data_dir_from_environment.map(PathBuf::from);
    let mut admin_dir = admin_dir_from_environment.map(PathBuf::from);
    let mut https_port = 443;
    let mut http_port = 80;
    while let Some(argument) = arguments.next() {
        let mut value = |name: &str| {
            arguments
                .next()
                .ok_or_else(|| format!("{name} needs a value"))
        };
        match argument.as_str() {
            "--data-dir" => data_dir = Some(PathBuf::from(value("--data-dir")?)),
            "--admin-dir" => admin_dir = Some(PathBuf::from(value("--admin-dir")?)),
            "--https-port" => {
                https_port = value("--https-port")?
                    .parse()
                    .map_err(|_| "--https-port must be a port number".to_string())?;
            }
            "--http-port" => {
                http_port = value("--http-port")?
                    .parse()
                    .map_err(|_| "--http-port must be a port number".to_string())?;
            }
            other => return Err(format!("unknown option {other}")),
        }
    }
    let mut config = ServerConfig::new(data_dir.unwrap_or_else(|| PathBuf::from(DEFAULT_DATA_DIR)));
    config.https_port = https_port;
    config.http_port = http_port;
    config.admin_dir = admin_dir;
    Ok(config)
}

/// The `espeak-ng-data` folder the release puts next to the server, when
/// `ESPEAK_DATA_PATH` is not set and that folder exists.
fn bundled_espeak_data(
    executable: &Path,
    espeak_data_path_from_environment: Option<&OsStr>,
) -> Option<PathBuf> {
    if espeak_data_path_from_environment.is_some() {
        return None;
    }
    let data_dir = executable.parent()?.join("espeak-ng-data");
    data_dir.is_dir().then_some(data_dir)
}

fn main() {
    // Runs before the runtime starts any thread: changing the environment is
    // only safe while the program has one thread.
    let executable = std::env::current_exe().ok();
    let bundled = executable.as_deref().and_then(|executable| {
        bundled_espeak_data(executable, std::env::var_os("ESPEAK_DATA_PATH").as_deref())
    });
    if let Some(data_dir) = bundled {
        // SAFETY: the program is still single threaded here.
        unsafe { std::env::set_var("ESPEAK_DATA_PATH", data_dir) };
    }
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("start the async runtime")
        .block_on(run());
}

async fn run() {
    // The IMAP client traces the raw lines it sends and reads, a sign-in and
    // whole emails included: those lines are never written, at any level.
    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer())
        .with(heem_server::feedback::server_log_layer())
        .with(
            Targets::new()
                .with_default(LevelFilter::INFO)
                .with_target("async_imap", LevelFilter::OFF),
        )
        .init();
    let config = match read_config(
        std::env::args().skip(1),
        std::env::var("HEEM_DATA_DIR").ok(),
        std::env::var("HEEM_ADMIN_DIR").ok(),
    ) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("heem-server: {error}");
            std::process::exit(2);
        }
    };
    let server = match start(config).await {
        Ok(server) => server,
        Err(error) => {
            tracing::error!("the server could not start: {error}");
            std::process::exit(1);
        }
    };
    if let Err(error) = tokio::signal::ctrl_c().await {
        tracing::error!("cannot wait for Ctrl-C: {error}");
    }
    tracing::info!("stopping");
    server.shutdown().await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_espeak_data_is_used_only_when_present_and_unset() {
        let release_dir =
            std::env::temp_dir().join(format!("heem-espeak-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&release_dir);
        std::fs::create_dir_all(&release_dir).expect("create the release folder");
        let executable = release_dir.join("heem-server");

        // No folder next to the server.
        assert_eq!(bundled_espeak_data(&executable, None), None);

        std::fs::create_dir(release_dir.join("espeak-ng-data")).expect("create the data folder");
        assert_eq!(
            bundled_espeak_data(&executable, None),
            Some(release_dir.join("espeak-ng-data"))
        );
        // ESPEAK_DATA_PATH wins.
        assert_eq!(
            bundled_espeak_data(&executable, Some(OsStr::new("/elsewhere"))),
            None
        );
        let _ = std::fs::remove_dir_all(&release_dir);
    }
}
