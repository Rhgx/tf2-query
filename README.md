# TF2Query

An HTTP API for querying data about currently online Team Fortress 2 servers from the Steam API, including fetching their online players (currently only supported for servers behind SDR, so all Valve servers and some community servers).

## Configuration

You can set options via environment variables or via a **`.env` file** placed in the same directory as the executable. The `.env` file is loaded at startup; variables already set in the environment are not overridden.

- **STEAM_API_KEY** (required): Steam API key. Get one from <https://steamcommunity.com/dev/apikey>.
- **BIND** (optional): Socket address to listen on. Default: `0.0.0.0:8080`.

Example `.env` next to the exe:

```env
STEAM_API_KEY=your_key_here
BIND=0.0.0.0:8080
```

I have tried to ensure rate limits are respected, but you are responsible for ensuring that you comply with the Steam API terms of service.

## API Endpoints

### GET /servers

Returns a list of TF2 servers, optionally filtered and optionally with player lists.

**Query parameters** (all optional):

| Parameter        | Description                                                                 |
|------------------|-----------------------------------------------------------------------------|
| valve            | Filter to Valve servers only. Use `true` or `1`.                           |
| valve_location   | Valve datacenter code (e.g. `syd`). Implies Valve-only. See list below.     |
| has_players      | Only servers with at least one player. Use `true` or `1`.                  |
| no_mvm           | Exclude MvM servers. Use `true` or `1`.                                    |
| filter_name      | Server name pattern (`*` is a wildcard). Ignored if valve/valve_location set. |
| get_players      | Fetch player list for each server (SDR only; can be slow). Use `true` or `1`. |

**Example:** `GET /servers?valve=1&valve_location=syd&has_players=1`

### GET /sdr-query/:addr

Returns the player list for a server behind Steam Datagram Relay (Fake IP). Address must be IPv4.

**Path:** `addr` = `host:port` (e.g. `169.254.125.252:31312`).

**Example:** `GET /sdr-query/169.254.125.252:31312`

### GET /a2s-query/:addr

Returns server info and player list by querying the server directly (A2S). The server will see your IP.

**Path:** `addr` = `host:port` (e.g. `127.0.0.1:27015`).

**Example:** `GET /a2s-query/127.0.0.1:27015`

## Valve server locations

For `valve_location`, use the datacenter airport code. Known codes (from in-game matchmaking settings):

- Seattle, USA: `sea`
- Los Angeles, USA: `lax`
- Chicago, USA: `ord`
- Dallas, USA: `dfw`
- Atlanta, USA: `atl`
- Sterling, Virginia, USA: `iad`
- Lima, Peru: `lim`
- Sao Paulo, Brazil: `gru`
- Santiago, Chile: `scl`
- Buenos Aires, Argentina: `eze`
- London, England: `lhr`
- Madrid, Spain: `mad`
- Frankfurt, Germany: `fra`
- Falkenstein, Germany: `fsn`
- Vienna, Austria: `vie`
- Warsaw, Poland: `waw`
- Stockholm, Sweden: `sto`
- Helsinki, Finland: `hel`
- Dubai, UAE: `dxb`
- Johannesburg, South Africa: `jnb`
- Ambattur, Chennai, India: `maa`
- Mumbai, India: `bom`
- Singapore: `sgp`
- Hong Kong: `hkg`
- Seoul, South Korea: `seo`
- Tokyo, Japan: `tyo`
- Sydney, Australia: `syd`
