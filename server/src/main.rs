mod api;

use clap::Parser;
use magnus_laser_server::HostState;
use std::{net::IpAddr, sync::Arc};

#[derive(Parser)]
#[command(version, about = "Companion server for Magnus Laser")]
struct Args {
    /// Local address for the management API
    #[arg(long, default_value = "127.0.0.1")]
    host: IpAddr,
    #[arg(short, long, default_value_t = 8080)]
    port: u16,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse();
    if !args.host.is_loopback() {
        return Err("The host API requires a loopback address".into());
    }
    let listener = tokio::net::TcpListener::bind((args.host, args.port)).await?;
    let addr = listener.local_addr()?;
    println!("Management API listening on http://{addr}");
    let host = Arc::new(HostState::default());
    axum::serve(listener, api::router(addr.port(), host.clone())).await?;
    host.stop().await;
    Ok(())
}
