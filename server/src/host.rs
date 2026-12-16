use crate::server::{start_server, ServerHandle};
use crate::tunnel::{spawn_tunnel, TunnelHandle};
use serde::Serialize;
use std::time::Instant;
use tokio::sync::Mutex;
use uuid::Uuid;

#[derive(Default)]
pub struct HostState {
    active: Mutex<Option<ActiveHost>>,
}

struct ActiveHost {
    server: ServerHandle,
    tunnel: TunnelHandle,
    status: HostStatus,
    started_at: Instant,
}

#[derive(Debug, thiserror::Error)]
pub enum HostError {
    #[error("Unable to start the tunnel: {0}")]
    Tunnel(#[from] crate::tunnel::TunnelError),
    #[error("Unable to start signaling: {0}")]
    Server(#[from] std::io::Error),
    #[error("Player not found")]
    UnknownPlayer,
}

// Only the start response carries the one-time registration credential.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostInfo {
    pub code: String,
    pub host_id: String,
    pub host_token: String,
    pub public_url: String,
    pub local_ws_url: String,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HostStatus {
    pub running: bool,
    pub code: Option<String>,
    pub host_id: Option<String>,
    pub public_url: Option<String>,
    pub local_ws_url: Option<String>,
    pub provider: Option<String>,
    pub uptime_seconds: Option<u64>,
}

impl HostState {
    pub async fn start(&self) -> Result<HostInfo, HostError> {
        let mut active = self.active.lock().await;
        if let Some(previous) = active.take() {
            previous.stop().await;
        }

        // Only this per-session listener is exposed through the tunnel.
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0)).await?;
        let addr = listener.local_addr()?;
        let tunnel = spawn_tunnel(&format!("http://{addr}")).await?;
        let code = tunnel
            .public_url
            .strip_prefix("https://")
            .and_then(|host| host.strip_suffix(".trycloudflare.com"))
            .ok_or(crate::tunnel::TunnelError::UrlNotFound)?
            .to_owned();
        let info = HostInfo {
            code,
            host_id: Uuid::new_v4().to_string(),
            host_token: Uuid::new_v4().to_string(),
            public_url: tunnel.public_url.clone(),
            local_ws_url: format!("ws://{addr}/signal"),
        };
        *active = Some(ActiveHost {
            server: start_server(listener, &info),
            tunnel,
            started_at: Instant::now(),
            status: HostStatus {
                running: true,
                code: Some(info.code.clone()),
                host_id: Some(info.host_id.clone()),
                public_url: Some(info.public_url.clone()),
                local_ws_url: Some(info.local_ws_url.clone()),
                provider: Some("cloudflared".into()),
                uptime_seconds: Some(0),
            },
        });
        Ok(info)
    }

    pub async fn stop(&self) {
        let mut active = self.active.lock().await;
        if let Some(previous) = active.take() {
            previous.stop().await;
        }
    }

    pub async fn status(&self) -> HostStatus {
        let active = self.active.lock().await;
        match active.as_ref() {
            Some(host) => HostStatus {
                uptime_seconds: Some(host.started_at.elapsed().as_secs()),
                ..host.status.clone()
            },
            None => HostStatus::default(),
        }
    }

    pub async fn kick_player(&self, id: &str) -> Result<(), HostError> {
        let active = self.active.lock().await;
        let host = active.as_ref().ok_or(HostError::UnknownPlayer)?;
        if host.server.kick(id).await {
            Ok(())
        } else {
            Err(HostError::UnknownPlayer)
        }
    }
}

impl ActiveHost {
    async fn stop(mut self) {
        self.server.shutdown().await;
        self.tunnel.stop().await;
    }
}
