use crate::HostInfo;
use axum::{
    extract::{
        ws::{Message, WebSocket},
        State, WebSocketUpgrade,
    },
    response::IntoResponse,
    routing::get,
    Router,
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::HashMap, sync::Arc, time::Duration};
use tokio::{
    net::TcpListener,
    sync::{mpsc, Mutex},
    task::JoinHandle,
    time::timeout,
};
use uuid::Uuid;

const MAX_PEERS: usize = 32;
// Only the DM sends full snapshots with embedded maps.
const MAX_MESSAGE: usize = 64 * 1024 * 1024;
const MAX_ACTION: usize = 1024 * 1024;
const MAX_QUEUE: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Role {
    Dm,
    Player,
}

#[derive(Deserialize)]
#[serde(tag = "t", rename_all = "SCREAMING_SNAKE_CASE")]
enum Inbound {
    Hello {
        name: String,
        role: Role,
    },
    CreateSession {
        #[serde(rename = "hostToken")]
        host_token: String,
    },
    JoinSession {
        code: String,
        name: String,
    },
    Action {
        id: String,
        action: Value,
    },
    StateSnapshot {
        snapshot: Value,
    },
    StatePatch {
        base: u64,
        patch: Value,
    },
    RtcOffer {
        to: String,
        sdp: Value,
    },
    RtcAnswer {
        to: String,
        sdp: Value,
    },
    RtcIce {
        to: String,
        candidate: Value,
    },
    Ping,
    Pong,
}

#[derive(Serialize)]
struct Peer {
    id: String,
    name: String,
    role: Role,
    connected: bool,
    #[serde(skip)]
    sender: mpsc::Sender<Message>,
}

// A listener serves one room. No control routes are mounted on it.
struct Room {
    code: String,
    host_id: String,
    host_token: Option<String>,
    peers: HashMap<String, Peer>,
}

fn message(value: Value) -> Message {
    Message::Text(value.to_string().into())
}

fn error(code: &str, description: &str) -> Message {
    message(json!({"t":"ERROR", "code":code, "message":description}))
}

impl Room {
    fn new(info: &HostInfo) -> Self {
        Self {
            code: info.code.clone(),
            host_id: info.host_id.clone(),
            host_token: Some(info.host_token.clone()),
            peers: HashMap::new(),
        }
    }

    fn register(
        &mut self,
        hello: (String, Role),
        request: Inbound,
        sender: mpsc::Sender<Message>,
    ) -> Result<String, Message> {
        let (name, role) = hello;
        let name = name.trim();
        let deny = |reason: &str| message(json!({"t":"JOIN_DENY", "reason":reason}));
        if name.is_empty() || name.len() > 128 || name.chars().any(char::is_control) {
            return Err(deny("Invalid display name"));
        }
        let id = match request {
            Inbound::CreateSession { host_token }
                if role == Role::Dm && self.host_token.as_ref() == Some(&host_token) =>
            {
                self.host_token = None;
                self.host_id.clone()
            }
            Inbound::JoinSession {
                code,
                name: requested,
            } if role == Role::Player
                && requested.trim() == name
                && code == self.code
                && self.peers.contains_key(&self.host_id) =>
            {
                if self.peers.len() >= MAX_PEERS {
                    return Err(deny("Room full"));
                }
                if self.peers.values().any(|peer| peer.name == name) {
                    return Err(deny("Display name already in use"));
                }
                Uuid::new_v4().to_string()
            }
            _ => return Err(deny("Session unavailable")),
        };

        self.peers.insert(
            id.clone(),
            Peer {
                id: id.clone(),
                name: name.into(),
                role,
                connected: role == Role::Dm,
                sender,
            },
        );
        let peers = self.peers.values().collect::<Vec<_>>();
        let reply = if role == Role::Dm {
            json!({"t":"SESSION_CREATED", "code":self.code, "hostId":id})
        } else {
            json!({"t":"JOIN_OK", "peers":peers, "youAre":self.peers[&id]})
        };
        let _ = self.peers[&id].sender.try_send(message(reply));
        self.presence();
        Ok(id)
    }

    fn broadcast(&self, msg: Message, except: Option<&str>) {
        for peer in self
            .peers
            .values()
            .filter(|p| Some(p.id.as_str()) != except)
        {
            let _ = peer.sender.try_send(msg.clone());
        }
    }

    fn presence(&self) {
        let peers = self.peers.values().collect::<Vec<_>>();
        self.broadcast(message(json!({"t":"PRESENCE","peers":peers})), None);
    }

    fn route(&self, id: &str, msg: Inbound) {
        let Some(peer) = self.peers.get(id) else {
            return;
        };
        let host = peer.role == Role::Dm;
        let direct = |target: &str, value: Value| {
            if let Some(other) = self
                .peers
                .get(target)
                .filter(|other| other.role != peer.role)
            {
                let _ = other.sender.try_send(message(value));
            }
        };
        // Sender identity is bound to the socket, never to fields in the payload.
        match msg {
            Inbound::Action {
                id: action_id,
                action,
            } if !host => direct(
                &self.host_id,
                json!({"t":"ACTION", "actor":id, "id":action_id, "action":action}),
            ),
            Inbound::StateSnapshot { snapshot } if host => self.broadcast(
                message(json!({"t":"STATE_SNAPSHOT", "snapshot":snapshot})),
                Some(id),
            ),
            Inbound::StatePatch { base, patch } if host => self.broadcast(
                message(json!({"t":"STATE_PATCH", "base":base, "patch":patch})),
                Some(id),
            ),
            Inbound::RtcOffer { to, sdp } if host => {
                direct(&to, json!({"t":"RTC_OFFER", "from":id, "to":to, "sdp":sdp}))
            }
            Inbound::RtcAnswer { to, sdp } if !host => direct(
                &to,
                json!({"t":"RTC_ANSWER", "from":id, "to":to, "sdp":sdp}),
            ),
            Inbound::RtcIce { to, candidate } => direct(
                &to,
                json!({"t":"RTC_ICE", "from":id, "to":to, "candidate":candidate}),
            ),
            Inbound::Ping => {
                let _ = peer.sender.try_send(message(json!({"t":"PONG"})));
            }
            Inbound::Pong => {}
            _ => {
                let _ = peer
                    .sender
                    .try_send(error("FORBIDDEN", "Invalid session operation"));
            }
        }
    }

    fn leave(&mut self, id: &str) {
        if self.peers.remove(id).is_none() {
            return;
        }
        if id == self.host_id {
            self.close();
        } else {
            self.presence();
        }
    }

    fn close(&mut self) {
        self.host_token = None;
        self.broadcast(error("HOST_LEFT", "Host closed the session"), None);
        self.peers.clear();
    }
}

type SharedRoom = Arc<Mutex<Room>>;

pub struct ServerHandle {
    room: SharedRoom,
    task: JoinHandle<()>,
}

impl ServerHandle {
    pub async fn kick(&self, id: &str) -> bool {
        let mut room = self.room.lock().await;
        if id == room.host_id {
            return false;
        }
        let Some(player) = room.peers.remove(id) else {
            return false;
        };
        let _ = player.sender.try_send(error("KICKED", "Removed by host"));
        room.presence();
        true
    }

    pub async fn shutdown(&self) {
        self.task.abort();
        self.room.lock().await.close();
    }
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub fn start_server(listener: TcpListener, info: &HostInfo) -> ServerHandle {
    let room = Arc::new(Mutex::new(Room::new(info)));
    let app = Router::new()
        .route("/signal", get(upgrade))
        .with_state(room.clone());
    let task = tokio::spawn(async move {
        if let Err(err) = axum::serve(listener, app).await {
            eprintln!("Signaling listener stopped: {err}");
        }
    });
    ServerHandle { room, task }
}

async fn upgrade(ws: WebSocketUpgrade, State(room): State<SharedRoom>) -> impl IntoResponse {
    ws.max_message_size(MAX_MESSAGE)
        .max_frame_size(MAX_MESSAGE)
        .on_upgrade(move |socket| handle_socket(room, socket))
}

async fn receive(socket: &mut WebSocket, limit: usize) -> Option<Inbound> {
    loop {
        match socket.recv().await?.ok()? {
            Message::Text(text) if text.len() <= limit => return serde_json::from_str(&text).ok(),
            Message::Ping(_) | Message::Pong(_) => continue,
            _ => return None,
        }
    }
}

async fn handle_socket(room: SharedRoom, mut socket: WebSocket) {
    let handshake = async {
        let Inbound::Hello { name, role } = receive(&mut socket, 1024).await? else {
            return None;
        };
        Some(((name, role), receive(&mut socket, 1024).await?))
    };
    let Ok(Some((hello, request))) = timeout(Duration::from_secs(15), handshake).await else {
        return;
    };
    let limit = if hello.1 == Role::Dm {
        MAX_MESSAGE
    } else {
        MAX_ACTION
    };
    let (sender, mut outgoing) = mpsc::channel(MAX_QUEUE);
    let registration = room.lock().await.register(hello, request, sender);
    let id = match registration {
        Ok(id) => id,
        Err(reason) => {
            let _ = socket.send(reason).await;
            let _ = socket.send(Message::Close(None)).await;
            return;
        }
    };
    loop {
        tokio::select! {
            queued = outgoing.recv() => {
                let Some(msg) = queued else { break };
                if !matches!(timeout(Duration::from_secs(10), socket.send(msg)).await, Ok(Ok(()))) { break; }
            }
            received = timeout(Duration::from_secs(2 * 60 * 60), receive(&mut socket, limit)) => {
                let Ok(Some(msg)) = received else { break };
                room.lock().await.route(&id, msg);
            }
        }
    }
    room.lock().await.leave(&id);
    let _ = socket.send(Message::Close(None)).await;
}

#[cfg(test)]
mod tests;
