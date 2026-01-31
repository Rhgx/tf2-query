use std::net::{SocketAddr, SocketAddrV4};

use anyhow::Context;
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    routing::get,
    Json, Router,
};
use log::error;
use tokio::time::Duration;

use crate::api::{ApiClient, Server};
use crate::filter::{Filter, ServerListParams};

mod api;
mod filter;

#[derive(Clone)]
struct AppState {
    client: ApiClient,
}

#[derive(serde::Deserialize)]
struct ServersQuery {
    valve: Option<String>,
    valve_location: Option<String>,
    has_players: Option<String>,
    no_mvm: Option<String>,
    filter_name: Option<String>,
    get_players: Option<String>,
}

fn parse_bool(s: Option<&str>) -> bool {
    match s {
        Some(v) => v.eq_ignore_ascii_case("true") || v == "1",
        None => false,
    }
}

impl ServersQuery {
    fn to_params(&self) -> ServerListParams {
        ServerListParams {
            valve: parse_bool(self.valve.as_deref()),
            valve_location: self.valve_location.clone(),
            has_players: parse_bool(self.has_players.as_deref()),
            no_mvm: parse_bool(self.no_mvm.as_deref()),
            filter_name: self.filter_name.clone(),
        }
    }

    fn get_players(&self) -> bool {
        parse_bool(self.get_players.as_deref())
    }
}

#[derive(serde::Serialize)]
struct A2sPlayerResponse {
    name: String,
    score: i32,
    duration_secs: f32,
}

#[derive(serde::Serialize)]
struct A2sResponse {
    server_name: String,
    map: String,
    game: String,
    players: Vec<A2sPlayerResponse>,
}

async fn get_servers(
    State(state): State<AppState>,
    Query(query): Query<ServersQuery>,
) -> Result<Json<Vec<Server>>, (StatusCode, String)> {
    let params = query.to_params();
    let get_players = query.get_players();
    let server_filter = Filter::new(&params);

    let serverlist_unfiltered = state
        .client
        .serverlist_fragmented(server_filter.build_api_filter_expression())
        .await
        .map_err(|e| {
            error!("serverlist_fragmented: {e:#}");
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
        })?;

    let mut servers: Vec<Server> = Vec::with_capacity(serverlist_unfiltered.len());
    for server in serverlist_unfiltered {
        let server: Server = server.try_into().map_err(|e: anyhow::Error| {
            error!("parse server: {e:#}");
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
        })?;
        servers.push(server);
    }

    let mut filtered_servers: Vec<Server> = servers
        .into_iter()
        .filter(|s| server_filter.filter_server(s))
        .collect();

    if get_players {
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        for server in filtered_servers.iter_mut() {
            if server.num_players.is_positive() {
                interval.tick().await;
                if let Err(e) = server.fetch_players(&state.client).await {
                    error!("fetch_players: {e:#}");
                }
            }
        }
    }

    Ok(Json(filtered_servers))
}

#[derive(serde::Deserialize)]
struct AddrPath {
    addr: String,
}

async fn sdr_query(
    State(state): State<AppState>,
    Path(AddrPath { addr: addr_str }): Path<AddrPath>,
) -> Result<Json<Vec<crate::api::Player>>, (StatusCode, String)> {
    let addr = parse_socket_addr_v4(&addr_str)?;
    let players = state
        .client
        .sdr_playerlist_query(addr)
        .await
        .map_err(|e| {
            error!("sdr_playerlist_query: {e:#}");
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
        })?;
    Ok(Json(players))
}

async fn a2s_query(
    Path(AddrPath { addr: addr_str }): Path<AddrPath>,
) -> Result<Json<A2sResponse>, (StatusCode, String)> {
    let addr = parse_socket_addr(&addr_str)?;
    let mut a2s_client = a2s::A2SClient::new()
        .await
        .map_err(|e| {
            error!("A2SClient::new: {e:#}");
            (StatusCode::INTERNAL_SERVER_ERROR, e.to_string())
        })?;
    let a2s_client = a2s_client.app_id(440);

    let server_info = a2s_client.info(addr).await.map_err(|e| {
        error!("a2s info: {e:#}");
        (StatusCode::BAD_GATEWAY, e.to_string())
    })?;

    let players_list = a2s_client.players(addr).await.map_err(|e| {
        error!("a2s players: {e:#}");
        (StatusCode::BAD_GATEWAY, e.to_string())
    })?;

    let players: Vec<A2sPlayerResponse> = players_list
        .iter()
        .map(|p| A2sPlayerResponse {
            name: p.name.clone(),
            score: p.score,
            duration_secs: p.duration,
        })
        .collect();

    Ok(Json(A2sResponse {
        server_name: server_info.name,
        map: server_info.map,
        game: server_info.game,
        players,
    }))
}

fn parse_socket_addr(s: &str) -> Result<SocketAddr, (StatusCode, String)> {
    s.parse::<SocketAddr>().map_err(|_| {
        (
            StatusCode::BAD_REQUEST,
            format!("invalid address: expected host:port (e.g. 127.0.0.1:27015), got {s:?}"),
        )
    })
}

fn parse_socket_addr_v4(s: &str) -> Result<SocketAddrV4, (StatusCode, String)> {
    let addr = parse_socket_addr(s)?;
    match addr {
        SocketAddr::V4(v4) => Ok(v4),
        SocketAddr::V6(_) => Err((
            StatusCode::BAD_REQUEST,
            "SDR query requires IPv4 address".to_string(),
        )),
    }
}

/// Load .env from the directory containing the executable, if present.
/// Does not override variables already set in the environment.
fn load_dotenv_next_to_exe() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let Some(dir) = exe.parent() else {
        return;
    };
    let env_path = dir.join(".env");
    if env_path.exists() {
        let _ = dotenvy::from_path(&env_path);
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    load_dotenv_next_to_exe();
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();

    let key = std::env::var("STEAM_API_KEY").context("STEAM_API_KEY must be set")?;
    let client = ApiClient::new(key)?;

    let bind = std::env::var("BIND").unwrap_or_else(|_| "0.0.0.0:8080".to_string());
    let addr = bind
        .parse::<SocketAddr>()
        .context("BIND must be a valid socket address (e.g. 0.0.0.0:8080)")?;

    let app = Router::new()
        .route("/servers", get(get_servers))
        .route("/sdr-query/:addr", get(sdr_query))
        .route("/a2s-query/:addr", get(a2s_query))
        .with_state(AppState { client })
        .layer(tower_http::cors::CorsLayer::permissive());

    let listener = tokio::net::TcpListener::bind(addr).await?;
    log::info!("listening on http://{addr}");
    axum::serve(listener, app).await?;

    Ok(())
}
