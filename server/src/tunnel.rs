use regex::Regex;
use std::time::Duration;
use thiserror::Error;
use tokio::{io::AsyncBufReadExt, process::Child, time};

const CLOUDFLARED: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/cloudflared"));

#[derive(Debug, Error)]
pub enum TunnelError {
    #[error("failed to discover public url from tunnel")]
    UrlNotFound,
    #[error("command exited early")]
    CommandExited,
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

pub struct TunnelHandle {
    child: Child,
    pub public_url: String,
    _temp_dir: tempfile::TempDir,
}

impl TunnelHandle {
    pub async fn stop(&mut self) {
        let _ = self.child.kill().await;
        let _ = self.child.wait().await;
    }
}

pub async fn spawn_tunnel(target: &str) -> Result<TunnelHandle, TunnelError> {
    let mut directory = tempfile::Builder::new();
    directory.prefix("magnus-laser-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        directory.permissions(std::fs::Permissions::from_mode(0o700));
    }
    let temp_dir = directory.tempdir()?;
    let temp_path = temp_dir.path().join(if cfg!(windows) {
        "cloudflared.exe"
    } else {
        "cloudflared"
    });
    tokio::fs::write(&temp_path, CLOUDFLARED).await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        tokio::fs::set_permissions(&temp_path, std::fs::Permissions::from_mode(0o700)).await?;
    }

    let mut command = tokio::process::Command::new(&temp_path);
    command
        .kill_on_drop(true)
        .args(["tunnel", "--url", target, "--no-autoupdate"])
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());

    #[cfg(windows)]
    {
        // CREATE_NO_WINDOW flag to prevent console window from appearing
        command.creation_flags(0x08000000);
    }

    let mut child = command.spawn()?;

    let stdout = child.stdout.take().ok_or(TunnelError::CommandExited)?;
    let stderr = child.stderr.take().ok_or(TunnelError::CommandExited)?;

    let mut stdout_reader = tokio::io::BufReader::new(stdout).lines();
    let mut stderr_reader = tokio::io::BufReader::new(stderr).lines();

    let url_regex = Regex::new(r"https://[a-zA-Z0-9-]+\.trycloudflare\.com").unwrap();

    let public_url = time::timeout(Duration::from_secs(20), async {
        loop {
            tokio::select! {
                line = stdout_reader.next_line() => {
                    if let Some(line) = line? {
                        if let Some(found) = url_regex.find(&line) {
                            return Ok(found.as_str().to_string());
                        }
                    } else {
                        break;
                    }
                }
                line = stderr_reader.next_line() => {
                    if let Some(line) = line? {
                        if let Some(found) = url_regex.find(&line) {
                            return Ok(found.as_str().to_string());
                        }
                    } else {
                        break;
                    }
                }
            }
        }
        Err(TunnelError::UrlNotFound)
    })
    .await
    .map_err(|_| TunnelError::UrlNotFound)??;

    // Keep draining both pipes while the tunnel runs without logging join URLs.
    drain(stdout_reader.into_inner());
    drain(stderr_reader.into_inner());
    Ok(TunnelHandle {
        child,
        public_url,
        _temp_dir: temp_dir,
    })
}

fn drain(mut pipe: impl tokio::io::AsyncRead + Send + Unpin + 'static) {
    tokio::spawn(async move {
        let _ = tokio::io::copy(&mut pipe, &mut tokio::io::sink()).await;
    });
}
