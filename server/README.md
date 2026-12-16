# Magnus Laser companion server

The browser client can host a session through this local API. The Tauri desktop app uses the same Rust library directly and needs no separate service.

## Run locally

Use Rust 1.91 or later. Run these commands from the repository root.

```sh
cargo test --locked --manifest-path server/Cargo.toml
cargo run --locked --manifest-path server/Cargo.toml
```

The management API listens on `127.0.0.1:8080`. The client expects this port. The optional `--host` and `--port` arguments are for local testing. Browser requests are allowed from HTTP localhost or 127.0.0.1 on Vite ports 5173 and 4173. Native processes on this computer can also manage a session. The management API must stay local.

The build downloads the platform-specific Cloudflare release pinned in `build.rs`, checks its SHA-256 digest and embeds it. For upgrades, change the version and corresponding release asset hashes together. No tunnel is opened by the tests.

## Session lifecycle

| Local endpoint | Result |
| --- | --- |
| `GET /health` | Returns the service name and readiness |
| `POST /api/host/start` | Stops any previous room and returns `code`, `hostId`, `hostToken`, `publicUrl` and `localWsUrl` |
| `GET /api/host/status` | Returns current session details without the registration credential |
| `POST /api/host/kick` | Removes the player identified by the JSON field `peerId` |
| `POST /api/host/stop` | Ends the session and closes the tunnel |

Update the companion and frontend together. The host connects to `localWsUrl`, sends `HELLO` and then `CREATE_SESSION` with its single-use `hostToken`. Only the separate signaling listener at `/signal` is exposed through Cloudflare. Players send `HELLO` followed by `JOIN_SESSION` with their name and the invite code.

Only share the invitation with trusted players. Anyone with the invitation can join using an available name and receive the shared board data. Kicking a connection does not ban future connections. To revoke the invitation, end the session and start a new one.
