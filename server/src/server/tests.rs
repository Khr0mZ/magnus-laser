use super::*;
use futures::{SinkExt, StreamExt};
use tokio_tungstenite::{
    connect_async, tungstenite::Message as Frame, MaybeTlsStream, WebSocketStream,
};

type Socket = WebSocketStream<MaybeTlsStream<tokio::net::TcpStream>>;

async fn send(socket: &mut Socket, msg: Value) {
    socket
        .send(Frame::Text(msg.to_string().into()))
        .await
        .unwrap();
}

async fn read(socket: &mut Socket) -> Value {
    let frame = timeout(Duration::from_secs(3), socket.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    serde_json::from_str(frame.to_text().unwrap()).unwrap()
}

async fn connect(info: &HostInfo, name: &str, role: &str, registration: Value) -> Socket {
    let (mut socket, _) = connect_async(&info.local_ws_url).await.unwrap();
    send(&mut socket, json!({"t":"HELLO", "name":name, "role":role})).await;
    send(&mut socket, registration).await;
    socket
}

async fn setup() -> (HostInfo, ServerHandle) {
    let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
    let info = HostInfo {
        code: "local-test".into(),
        host_id: "host".into(),
        host_token: "one-time".into(),
        public_url: String::new(),
        local_ws_url: format!("ws://{}/signal", listener.local_addr().unwrap()),
    };
    let server = start_server(listener, &info);
    (info, server)
}

#[tokio::test]
async fn host_requires_one_time_registration_and_unique_name() {
    let (info, server) = setup().await;
    let create = json!({"t":"CREATE_SESSION", "hostToken":info.host_token});
    let mut invalid = connect(
        &info,
        "Sam",
        "dm",
        json!({"t":"CREATE_SESSION","hostToken":"other"}),
    )
    .await;
    assert_eq!(read(&mut invalid).await["t"], "JOIN_DENY");
    let mut host = connect(&info, "Sam", "dm", create.clone()).await;
    assert_eq!(read(&mut host).await["hostId"], info.host_id);
    assert_eq!(read(&mut host).await["t"], "PRESENCE");
    let mut duplicate = connect(&info, "Other", "dm", create).await;
    assert_eq!(read(&mut duplicate).await["t"], "JOIN_DENY");
    let mut conflict = connect(
        &info,
        "Sam",
        "player",
        json!({"t":"JOIN_SESSION","code":info.code,"name":"Sam"}),
    )
    .await;
    assert_eq!(read(&mut conflict).await["t"], "JOIN_DENY");
    assert!(!server.kick(&info.host_id).await);
    assert_eq!(server.room.lock().await.peers.len(), 1);
    server.shutdown().await;
}

#[tokio::test]
async fn relay_binds_identity_enforces_roles_and_revokes_removed_players() {
    let (info, server) = setup().await;
    let mut host = connect(
        &info,
        "Sam",
        "dm",
        json!({"t":"CREATE_SESSION","hostToken":info.host_token}),
    )
    .await;
    assert_eq!(read(&mut host).await["t"], "SESSION_CREATED");
    assert_eq!(read(&mut host).await["t"], "PRESENCE");
    let mut player = connect(
        &info,
        "Lee",
        "player",
        json!({"t":"JOIN_SESSION","code":info.code,"name":"Lee"}),
    )
    .await;
    let joined = read(&mut player).await;
    let id = joined["youAre"]["id"].as_str().unwrap();
    assert_eq!(joined["youAre"]["name"], "Lee");
    assert!(!joined.to_string().contains(&info.host_token));
    assert_eq!(read(&mut player).await["t"], "PRESENCE");
    assert_eq!(read(&mut host).await["peers"].as_array().unwrap().len(), 2);

    send(
        &mut player,
        json!({"t":"ACTION","id":"a","actor":"untrusted","action":{}}),
    )
    .await;
    assert_eq!(read(&mut host).await["actor"], id);
    send(
        &mut player,
        json!({"t":"RTC_ICE","to":info.host_id,"from":"untrusted","candidate":{}}),
    )
    .await;
    assert_eq!(read(&mut host).await["from"], id);
    send(&mut player, json!({"t":"STATE_PATCH","base":1,"patch":{}})).await;
    assert_eq!(read(&mut player).await["code"], "FORBIDDEN");
    send(
        &mut host,
        json!({"t":"STATE_SNAPSHOT","snapshot":{"version":3}}),
    )
    .await;
    assert_eq!(read(&mut player).await["snapshot"]["version"], 3);
    assert!(server.kick(id).await);
    assert_eq!(read(&mut player).await["code"], "KICKED");
    assert_eq!(read(&mut host).await["peers"].as_array().unwrap().len(), 1);
    assert!(!server.kick(id).await);
    server.shutdown().await;
    assert_eq!(read(&mut host).await["code"], "HOST_LEFT");
}
