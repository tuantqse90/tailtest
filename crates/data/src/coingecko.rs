//! Solana DEX pools, from the CoinGecko API (onchain endpoints, network `solana`). Measured on 13 Dec 2026:
//!
//! * A market is one POOL, not a coin: the same pair trades in many pools (Raydium, Orca, Meteora...) at
//!   different prices and fees. The symbol carries the pool's address: `BONK-SOL-<address>` (the address is the
//!   part after the last `-`; base58 has no `-`). A bare address is taken too.
//! * `GET /networks/solana/pools` lists the top pools, 20 a page. `GET /search/pools?network=solana&query=` finds
//!   pools by name, token address or pool address, including pools that no longer trade: CoinGecko keeps them, which
//!   is what lets a test include the tokens that died (no survivorship bias).
//! * `GET /networks/solana/pools/{address}/ohlcv/{minute|hour|day}?aggregate=&limit=1000&before_timestamp=` answers
//!   the newest candles before a time (SECONDS), newest first, at most 1000. A stretch with no trade has no candle
//!   there; it is filled here with flat bars at the last close and no volume (see [`flat_fill`]).
//!   Volume is in USD; it is turned into coins here (`volume / close`), as every other venue stores it.
//!   An answer covers at most about 180 days whatever the limit (day candles: 184 an answer).
//! * Spot pools charge no funding: `funding` is always empty.
//!
//! Three ways in, picked from the key found (see [`Access`]):
//! * `COINGECKO_API_KEY` with `COINGECKO_PLAN=pro` (the default for a key): `pro-api.coingecko.com`, header
//!   `x-cg-pro-api-key`, the whole history of a pool (Analyst plan and up), 500 calls a minute.
//! * `COINGECKO_PLAN=demo`: `api.coingecko.com`, header `x-cg-demo-api-key`, 30 calls a minute.
//! * No key: the public onchain API (`api.geckoterminal.com/api/v2`, the same answers), 30 calls a minute, and
//!   candles of the past 180 days only (older ones answer 401).
//!
//! The key is read from the environment, else from `.env` in the data folder, else from `.env` in the folder the
//! app was started in. It is sent to CoinGecko's hosts only, never written anywhere, never shown.

use std::collections::HashMap;
use std::sync::Mutex;

use serde_json::Value;

use crate::net::{busiest_first, fig, json_of, lock, now_ms, num, patient, query, state_dir, wait_out, Limiter, Req};
use crate::{floor_to, step_ms, Bar, Error, Market, Venue, DAY, HOUR};

/// Candles asked in one call.
const PAGE: i64 = 1000;
/// The longest stretch one answer covers: an empty answer moves back by no more than this.
const WINDOW: i64 = 180 * DAY;
/// Pages of the top pools listed (20 pools a page).
const TOP_PAGES: usize = 10;
/// The top list keeps pools with at least this much liquidity (USD): below it the busiest pools of a day are
/// mostly launches that are gone a day later. Those are still found by search, which keeps everything.
const LIST_LIQUIDITY: f64 = 50_000.0;
/// Public plan: how far back candles are served.
const PUBLIC_REACH: i64 = 180 * DAY;

static FAST: Limiter = Limiter::new("solana", 150, None, None);
static SLOW: Limiter = Limiter::new("solana", 2_100, None, None);

/// How this app reaches CoinGecko.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Access {
    Pro(String),
    Demo(String),
    Public,
}

impl Access {
    fn base(&self) -> &'static str {
        match self {
            Access::Pro(_) => "https://pro-api.coingecko.com/api/v3/onchain",
            Access::Demo(_) => "https://api.coingecko.com/api/v3/onchain",
            Access::Public => "https://api.geckoterminal.com/api/v2",
        }
    }

    /// The API's root, for the endpoints that are not onchain (derivatives). The public API has them too.
    fn root(&self) -> &'static str {
        match self {
            Access::Pro(_) => "https://pro-api.coingecko.com/api/v3",
            _ => "https://api.coingecko.com/api/v3",
        }
    }

    fn pace(&self) -> &'static Limiter {
        match self {
            Access::Pro(_) => &FAST,
            _ => &SLOW,
        }
    }

    /// `"pro"`, `"demo"` or `"public"`: what the screens may say. The key itself never leaves this module.
    pub fn plan(&self) -> &'static str {
        match self {
            Access::Pro(_) => "pro",
            Access::Demo(_) => "demo",
            Access::Public => "public",
        }
    }
}

/// `KEY=value` lines of a `.env` file (comments, `export` and quotes allowed).
fn dotenv(text: &str) -> HashMap<String, String> {
    text.lines()
        .filter_map(|l| {
            let l = l.trim();
            let l = l.strip_prefix("export ").unwrap_or(l);
            if l.starts_with('#') {
                return None;
            }
            let (k, v) = l.split_once('=')?;
            let v = v.split(" #").next().unwrap_or("").trim().trim_matches(|c| c == '"' || c == '\'');
            Some((k.trim().to_string(), v.to_string()))
        })
        .collect()
}

fn access_from(key: Option<String>, plan: Option<String>) -> Access {
    match key.map(|k| k.trim().to_string()).filter(|k| !k.is_empty()) {
        None => Access::Public,
        Some(k) if plan.as_deref().map(str::trim) == Some("demo") => Access::Demo(k),
        Some(k) => Access::Pro(k),
    }
}

/// The access in use, found the first time it is asked and again after [`set_key`].
pub fn access() -> &'static Access {
    if let Some(a) = *lock(&ACCESS) {
        return a;
    }
    // a key saved again leaks the old one's few bytes: it happens when a person types a key, not in a loop
    let a: &'static Access = Box::leak(Box::new(find_access()));
    *lock(&ACCESS) = Some(a);
    a
}

static ACCESS: Mutex<Option<&'static Access>> = Mutex::new(None);

/// Save a key (or none: `""`) to `.env` in the data folder, readable by this user only, and use it from now on.
/// The environment's `COINGECKO_API_KEY`, when set, still comes first.
pub fn set_key(key: &str, plan: &str) -> Result<&'static str, Error> {
    let key = key.trim();
    if !key.is_empty() && (key.len() < 10 || key.len() > 100 || !key.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')) {
        return Err(Error::Unknown("That does not look like a CoinGecko API key: letters, digits, - and _ only.".into()));
    }
    let dir = state_dir().ok_or_else(|| Error::Unknown("The data folder is not open.".into()))?;
    let path = dir.join(".env");
    // keep every other line of the file
    let kept: Vec<String> = std::fs::read_to_string(&path).unwrap_or_default().lines()
        .filter(|l| { let k = l.trim().trim_start_matches("export ").split('=').next().unwrap_or("").trim(); k != "COINGECKO_API_KEY" && k != "COINGECKO_PLAN" })
        .map(String::from).collect();
    let mut text = kept.join("\n");
    if !key.is_empty() {
        if !text.is_empty() { text.push('\n'); }
        text.push_str(&format!("COINGECKO_API_KEY={key}\nCOINGECKO_PLAN={}\n", if plan == "demo" { "demo" } else { "pro" }));
    }
    std::fs::write(&path, text).map_err(|e| Error::Unknown(format!("The key could not be saved: {e}")))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600));
    }
    *lock(&ACCESS) = None;
    Ok(access().plan())
}

/// The last four characters of the key in use, to show which one it is; never the key.
pub fn key_hint() -> Option<String> {
    match access() {
        Access::Pro(k) | Access::Demo(k) => Some(k.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect()),
        Access::Public => None,
    }
}

fn find_access() -> Access {
    {
        let env = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty());
        if let Some(key) = env("COINGECKO_API_KEY") {
            return access_from(Some(key), env("COINGECKO_PLAN"));
        }
        let files = [state_dir().map(|d| d.join(".env")), std::env::current_dir().ok().map(|d| d.join(".env"))];
        for f in files.into_iter().flatten() {
            if let Ok(text) = std::fs::read_to_string(&f) {
                let vars = dotenv(&text);
                if let Some(key) = vars.get("COINGECKO_API_KEY").filter(|k| !k.trim().is_empty()) {
                    return access_from(Some(key.clone()), vars.get("COINGECKO_PLAN").cloned());
                }
            }
        }
        Access::Public
    }
}

/// The header that carries the key, for a request to one of CoinGecko's keyed hosts (`net` asks before each send).
pub(crate) fn header_for(url: &str) -> Option<(&'static str, String)> {
    match access() {
        Access::Pro(k) if url.starts_with("https://pro-api.coingecko.com/") => Some(("x-cg-pro-api-key", k.clone())),
        Access::Demo(k) if url.starts_with("https://api.coingecko.com/") => Some(("x-cg-demo-api-key", k.clone())),
        _ => None,
    }
}

/// When each pool was created (ms), learned from lists and pool answers.
static CREATED: Mutex<Option<HashMap<String, i64>>> = Mutex::new(None);

/// The Solana DEX client.
#[derive(Default)]
pub struct CoinGecko;

impl CoinGecko {
    pub fn new() -> CoinGecko {
        CoinGecko
    }

    fn get(&self, path: &str, q: &str) -> Result<Value, Error> {
        self.get_at(access().base(), path, q)
    }

    /// The tickers of one derivatives exchange CoinGecko lists (`GET /derivatives/exchanges/{id}?include_tickers=
    /// unexpired`): every perpetual with its last price, 24 h change, funding (percent an hour), open interest and
    /// volume in USD. A snapshot of now: CoinGecko keeps no history of derivatives.
    pub(crate) fn derivatives(&self, exchange: &str) -> Result<Vec<Value>, Error> {
        let v = self.get_at(access().root(), &format!("/derivatives/exchanges/{exchange}"), "include_tickers=unexpired")?;
        v["tickers"].as_array().cloned().ok_or_else(|| Error::Shape(format!("CoinGecko's answer for {exchange} has no tickers")))
    }

    fn get_at(&self, base: &str, path: &str, q: &str) -> Result<Value, Error> {
        let a = access();
        let url = format!("{base}{path}?{q}");
        let pace = a.pace();
        // A "too many" with a short wait is waited out and asked again (the public API counts over short windows).
        let ask = || pace.call(&Req { url: &url, body: None, cost: 0.0, gap_ms: 0 }, || Ok(()), |reply| {
            if reply.status == 401 && *a == Access::Public {
                return Err(Error::Unknown("CoinGecko's public API serves the past 180 days only. Set COINGECKO_API_KEY (see the README) for the whole history of a pool.".into()));
            }
            pace.body(reply, path)
        });
        let mut body = patient(&ask, wait_out("solana"));
        // The public API says "wait 1 second" and means longer: a few slow tries before giving up.
        for _ in 0..4 {
            match body {
                Err(Error::Limited { .. }) if *a == Access::Public => {
                    wait_out("solana")(15_000);
                    body = patient(&ask, wait_out("solana"));
                }
                _ => break,
            }
        }
        json_of(&body?)
    }

    /// Pools whose name, token or address matches `q`, the busiest first. Pools that stopped trading are kept.
    pub fn search(&self, q: &str) -> Result<Vec<Market>, Error> {
        let q = q.trim();
        if q.len() < 2 {
            return Ok(Vec::new());
        }
        let v = self.get("/search/pools", &format!("network=solana&include=dex&query={}", query(q)))?;
        let mut out = parse_pools(&v)?;
        busiest_first(&mut out);
        Ok(out)
    }

    /// Every Solana pool CoinGecko says was created in `[from, to)` (ms), with its creation time, as it stands
    /// today: the dead ones too (liquidity 0, no volume). `GET /onchain/pools/megafilter` with
    /// `pool_created_hour_min/max` (hours before now), newest first, 20 a page; measured 13 Dec 2026: about 300 pools
    /// a day, most of them PumpSwap. A paid key only (the Demo and public APIs have no megafilter).
    /// `on_page(found so far)` is told after each page; `false` stops.
    pub fn born(&self, from: i64, to: i64, on_page: &mut dyn FnMut(usize) -> bool) -> Result<Vec<(Market, i64)>, Error> {
        if !matches!(access(), Access::Pro(_)) {
            return Err(Error::Unknown("Finding every pool born on a day needs a paid CoinGecko key (COINGECKO_API_KEY with COINGECKO_PLAN=pro): the megafilter is not on the Demo or public API.".into()));
        }
        let now = now_ms();
        let (hmin, hmax) = (((now - to) / HOUR).max(0), (now - from + HOUR - 1) / HOUR);
        let mut out: Vec<(Market, i64)> = Vec::new();
        for page in 1..=100 {
            let v = self.get("/pools/megafilter", &format!("networks=solana&include=dex&sort=pool_created_at_desc&pool_created_hour_min={hmin}&pool_created_hour_max={hmax}&page={page}"))?;
            let rows = parse_pools(&v)?;
            if rows.is_empty() {
                break;
            }
            for m in rows {
                let created = lock(&CREATED).as_ref().and_then(|c| c.get(address_of(&m.symbol)).copied()).unwrap_or(0);
                if created >= from && created < to && !out.iter().any(|(x, _)| x.symbol == m.symbol) {
                    out.push((m, created));
                }
            }
            if !on_page(out.len()) {
                break;
            }
        }
        out.sort_by_key(|x| x.1);
        Ok(out)
    }

    /// One pool as it stands now (`GET /networks/solana/pools/{address}`): price, liquidity (`open_interest`, USD),
    /// the pool's own fee (`taker_fee`, a share; NaN when CoinGecko does not say), 24 h volume.
    pub fn pool(&self, symbol: &str) -> Result<Market, Error> {
        let address = address_of(symbol);
        if !is_address(address) {
            return Err(Error::Unknown(format!("{symbol} does not end with a Solana pool address.")));
        }
        let v = self.get(&format!("/networks/solana/pools/{address}"), "include=dex")?;
        if v["data"].is_null() {
            return Err(Error::Unknown(format!("CoinGecko knows no Solana pool at {address}.")));
        }
        parse_pools(&serde_json::json!({ "data": [v["data"].clone()] }))?.pop().ok_or_else(|| Error::Shape("CoinGecko's pool answer has no pool".into()))
    }

    /// When a pool was created, asking CoinGecko the first time.
    fn created(&self, address: &str) -> Result<i64, Error> {
        if let Some(t) = lock(&CREATED).as_ref().and_then(|m| m.get(address).copied()) {
            return Ok(t);
        }
        let v = self.get(&format!("/networks/solana/pools/{address}"), "")?;
        if v["data"].is_null() {
            return Err(Error::Unknown(format!("CoinGecko knows no Solana pool at {address}.")));
        }
        let t = created_ms(&v["data"]["attributes"]).unwrap_or(0);
        remember(address, t);
        Ok(t)
    }
}

fn remember(address: &str, created: i64) {
    lock(&CREATED).get_or_insert_with(HashMap::new).insert(address.to_string(), created);
}

/// The pool's address in a symbol: the part after the last `-`.
pub fn address_of(symbol: &str) -> &str {
    symbol.rsplit('-').next().unwrap_or(symbol)
}

fn is_address(s: &str) -> bool {
    (32..=44).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric() && !matches!(b, b'0' | b'O' | b'I' | b'l'))
}

/// `"Bonk / SOL 0.25%"` -> `"BONK-SOL"`: letters and digits of each side, in capitals, at most 30 characters.
fn pair_of(name: &str) -> String {
    let side = |s: &str| s.split_whitespace().next().unwrap_or("").chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>().to_uppercase();
    let mut parts = name.splitn(2, '/');
    let (a, b) = (side(parts.next().unwrap_or("")), side(parts.next().unwrap_or("")));
    let pair = match (a.is_empty(), b.is_empty()) {
        (false, false) => format!("{a}-{b}"),
        (false, true) => a,
        _ => "POOL".to_string(),
    };
    pair.chars().take(30).collect()
}

fn created_ms(attr: &Value) -> Option<i64> {
    let s = attr["pool_created_at"].as_str()?;
    // "2026-05-01T00:00:06Z": days from the civil date, then the time of day.
    let (date, time) = s.trim_end_matches('Z').split_once('T')?;
    let mut d = date.split('-').map(|x| x.parse::<i64>().ok());
    let (y, m, dd) = (d.next()??, d.next()??, d.next()??);
    let mut t = time.split(':').map(|x| x.split('.').next().and_then(|x| x.parse::<i64>().ok()));
    let (hh, mm, ss) = (t.next()??, t.next()??, t.next().flatten().unwrap_or(0));
    let (y2, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = y2.div_euclid(400);
    let yoe = y2 - era * 400;
    let doy = (153 * m2 + 2) / 5 + dd - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(((days * 86_400) + hh * 3600 + mm * 60 + ss) * 1000)
}

/// Decimals to print a price with: about five significant figures, at least two.
fn decimals_for(price: f64) -> u32 {
    if !(price > 0.0) {
        return 2;
    }
    (4 - price.log10().floor() as i32).clamp(2, 12) as u32
}

/// Markets out of a JSON:API list of pools (`{data: [{attributes, relationships}]}`).
fn parse_pools(v: &Value) -> Result<Vec<Market>, Error> {
    let rows = v["data"].as_array().ok_or_else(|| Error::Shape("CoinGecko's pool list has no data where one is expected".into()))?;
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let a = &r["attributes"];
        let Some(address) = a["address"].as_str().filter(|s| is_address(s)) else { continue };
        let name = a["name"].as_str().unwrap_or("");
        if let Some(t) = created_ms(a) {
            remember(address, t);
        }
        let price = fig(&a["base_token_price_usd"]);
        let fee = num(&a["pool_fee_percentage"]).map(|p| p / 100.0).unwrap_or(f64::NAN);
        let pair = pair_of(name);
        let dex = r["relationships"]["dex"]["data"]["id"].as_str().unwrap_or("");
        out.push(Market {
            venue: "solana".into(),
            symbol: format!("{pair}-{address}"),
            name: if dex.is_empty() { pair.replace('-', "/") } else { format!("{} · {}", pair.replace('-', "/"), dex_name(dex)) },
            price,
            change_24h: fig(&a["price_change_percentage"]["h24"]) / 100.0,
            volume_24h: fig(&a["volume_usd"]["h24"]),
            funding: f64::NAN,
            // A pool has no open interest: its liquidity is the figure a trader sizes against.
            open_interest: fig(&a["reserve_in_usd"]),
            taker_fee: fee,
            price_decimals: decimals_for(price),
            size_decimals: 2,
        });
    }
    Ok(out)
}

/// `"raydium-clmm"` -> `"Raydium CLMM"`.
fn dex_name(id: &str) -> String {
    id.split('-')
        .map(|w| match w {
            "clmm" | "cpmm" | "amm" | "dlmm" | "lb" | "v2" | "v3" => w.to_uppercase(),
            _ => {
                let mut c = w.chars();
                c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// A pool's candles with no hole: a bar in which nobody traded is the pool standing still, so it is the last
/// close, flat, with no volume (CoinGecko leaves such bars out). Holes inside `page` are filled, and after its last
/// bar up to `until` (the bar before the next, newer page). Leaving them out would make 140 bars mean 140 TRADES of a
/// quiet pool, not 140 hours, and a year of a dying pool look like a few weeks.
fn flat_fill(page: &[Bar], until: Option<i64>, step: i64) -> Vec<Bar> {
    let mut out: Vec<Bar> = Vec::with_capacity(page.len());
    for b in page {
        if let Some(prev) = out.last().copied() {
            let mut t = prev.t + step;
            while t < b.t {
                out.push(Bar { t, o: prev.c, h: prev.c, l: prev.c, c: prev.c, v: 0.0 });
                t += step;
            }
        }
        out.push(*b);
    }
    if let (Some(last), Some(until)) = (out.last().copied(), until) {
        let mut t = last.t + step;
        while t <= until {
            out.push(Bar { t, o: last.c, h: last.c, l: last.c, c: last.c, v: 0.0 });
            t += step;
        }
    }
    out
}

/// The OHLCV path and aggregate of a timeframe.
fn ohlcv_of(tf: &str) -> Option<(&'static str, u32)> {
    Some(match tf {
        "1m" => ("minute", 1),
        "5m" => ("minute", 5),
        "15m" => ("minute", 15),
        "1h" => ("hour", 1),
        "4h" => ("hour", 4),
        "1d" => ("day", 1),
        _ => return None,
    })
}

/// Candles out of `{data: {attributes: {ohlcv_list: [[t s, o, h, l, c, volume usd]]}}}`, oldest first.
fn parse_ohlcv(v: &Value) -> Result<Vec<Bar>, Error> {
    let rows = v["data"]["attributes"]["ohlcv_list"].as_array().ok_or_else(|| Error::Shape("CoinGecko's candles have no list where one is expected".into()))?;
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let x = |i: usize| num(&r[i]);
        match (x(0), x(1), x(2), x(3), x(4), x(5)) {
            (Some(t), Some(o), Some(h), Some(l), Some(c), Some(usd)) => {
                let v = if c > 0.0 { usd / c } else { 0.0 };
                out.push(Bar { t: t as i64 * 1000, o, h, l, c, v });
            }
            _ => return Err(Error::Shape("a CoinGecko candle lacks its time or one of its prices".into())),
        }
    }
    out.sort_by_key(|b| b.t);
    out.dedup_by_key(|b| b.t);
    Ok(out)
}

impl Venue for CoinGecko {
    fn id(&self) -> &'static str {
        "solana"
    }

    fn name(&self) -> &'static str {
        "Solana DEX"
    }

    fn timeframes(&self) -> &'static [&'static str] {
        &["1m", "5m", "15m", "1h", "4h", "1d"]
    }

    fn markets(&self) -> Result<Vec<Market>, Error> {
        let mut out: Vec<Market> = Vec::new();
        let pages = if matches!(access(), Access::Pro(_)) { TOP_PAGES } else { 3 };
        for page in 1..=pages {
            let got = match self.get("/networks/solana/pools", &format!("include=dex&sort=h24_volume_usd_desc&page={page}")) {
                Ok(v) => parse_pools(&v)?,
                // a later page that fails leaves the list of the pages that came
                Err(e) if out.is_empty() => return Err(e),
                Err(_) => break,
            };
            if got.is_empty() {
                break;
            }
            out.extend(got);
        }
        out.retain(|m| m.open_interest >= LIST_LIQUIDITY);
        busiest_first(&mut out);
        // one pool a pair in the list, the busiest: SOL / USDC trades in a dozen pools. Search finds the others.
        let mut seen = std::collections::HashSet::new();
        out.retain(|m| seen.insert(m.symbol.rsplit_once('-').map(|x| x.0.to_string()).unwrap_or_default()));
        Ok(out)
    }

    /// Asked newest first (the API pages backward from a time), handed over one page at a time, each page oldest
    /// first. The store sorts on merge, and a stopped download asks again for what it lacks.
    fn candles(&self, symbol: &str, tf: &str, from: i64, to: i64, on_page: &mut dyn FnMut(&[Bar]) -> bool) -> Result<(), Error> {
        let (Some(step), Some((path, agg))) = (step_ms(tf), ohlcv_of(tf)) else {
            return Err(Error::Unknown(format!("Solana DEX pools are not served on {tf} candles.")));
        };
        let address = address_of(symbol);
        if !is_address(address) {
            return Err(Error::Unknown(format!("{symbol} does not end with a Solana pool address.")));
        }
        let created = self.created(address)?;
        let floor = from.max(floor_to(created, step));
        // `before` is exclusive and in seconds: the bar opening at `to` is wanted.
        let mut before = floor_to(to.min(now_ms()), step) + step;
        // The first real bar of the page handed over last (the newer one): the bars up to it are flat. Before any
        // page, the end of the stretch: after a pool's last trade its price has not moved, up to the last closed bar.
        let end = floor_to(to.min(now_ms() - step), step);
        let mut newer: Option<i64> = Some(end + step);
        let mut oldest_open: Option<f64> = None;
        while before > floor {
            let v = self.get(&format!("/networks/solana/pools/{address}/ohlcv/{path}"), &format!("aggregate={agg}&limit={PAGE}&currency=usd&before_timestamp={}", before / 1000))?;
            let mut page = parse_ohlcv(&v)?;
            // fewer candles than asked, over a stretch one answer covers in full: there is nothing older to ask for
            let all_of_it = (page.len() as i64) < PAGE && before - floor <= WINDOW.min(PAGE * step);
            page.retain(|b| b.t >= from && b.t <= to && b.t < before);
            match page.first() {
                Some(first) => {
                    let (next, open) = (first.t, first.o);
                    let page = flat_fill(&page, newer.map(|t| t - step), step);
                    if !on_page(&page) {
                        return Ok(());
                    }
                    newer = Some(next);
                    oldest_open = Some(open);
                    before = next;
                    if all_of_it {
                        break;
                    }
                }
                // No trade in the stretch the answer covers: move back by that stretch, no more.
                None => before -= (PAGE * step).min(WINDOW),
            }
        }
        // From the start of the stretch to its first trade the pool stood at that trade's open.
        if let (Some(first), Some(open)) = (newer, oldest_open) {
            let a = crate::ceil_to(floor, step);
            if a < first {
                let lead: Vec<Bar> = (0..).map(|k| a + k * step).take_while(|t| *t < first).map(|t| Bar { t, o: open, h: open, l: open, c: open, v: 0.0 }).collect();
                for chunk in lead.chunks(PAGE as usize) {
                    if !on_page(chunk) {
                        return Ok(());
                    }
                }
            }
        }
        Ok(())
    }

    fn funding(&self, _symbol: &str, _from: i64, _to: i64) -> Result<Vec<(i64, f64)>, Error> {
        Ok(Vec::new())
    }

    /// No funding is ever asked of the network: one empty piece covers any stretch.
    fn funding_span(&self) -> i64 {
        100 * 365 * DAY
    }

    fn reach(&self, _tf: &str) -> Option<i64> {
        match access() {
            Access::Public => Some(PUBLIC_REACH),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn symbols_and_names() {
        assert_eq!(pair_of("Bonk / SOL 0.25%"), "BONK-SOL");
        assert_eq!(pair_of("SOL / USDC"), "SOL-USDC");
        assert_eq!(pair_of("$WIF / SOL"), "WIF-SOL");
        assert_eq!(address_of("BONK-SOL-5zpyutJu9ee6jFymDGoK7F6S5Kczqtc9FomP3ueKuyA9"), "5zpyutJu9ee6jFymDGoK7F6S5Kczqtc9FomP3ueKuyA9");
        assert_eq!(address_of("5zpyutJu9ee6jFymDGoK7F6S5Kczqtc9FomP3ueKuyA9"), "5zpyutJu9ee6jFymDGoK7F6S5Kczqtc9FomP3ueKuyA9");
        assert!(is_address("58oQChx4yWmvKdwLLZzBi4ChoCc2fqCUWBkwMihLYQo2") && !is_address("SOL") && !is_address("0OIl0OIl0OIl0OIl0OIl0OIl0OIl0OIl"));
        assert_eq!(dex_name("raydium-clmm"), "Raydium CLMM");
        assert_eq!(dex_name("orca"), "Orca");
        assert_eq!((decimals_for(57.5), decimals_for(0.00001234), decimals_for(45000.0)), (3, 9, 2));
        assert_eq!(created_ms(&json!({ "pool_created_at": "2026-05-01T00:00:06Z" })), Some(1_777_593_606_000));
        assert_eq!(created_ms(&json!({ "pool_created_at": "1970-01-01T00:00:00Z" })), Some(0));
    }

    #[test]
    fn pools_from_the_answer() {
        // One row of the answer of 13 Dec 2026, cut to the fields read.
        let v = json!({ "data": [{ "id": "solana_Czfq3xZZDmsdGdUyrNLtRhGc47cXcZtLG4crryfu44zE", "type": "pool", "attributes": {
            "base_token_price_usd": "57.5765", "address": "Czfq3xZZDmsdGdUyrNLtRhGc47cXcZtLG4crryfu44zE", "name": "SOL / USDC",
            "pool_created_at": "2026-05-01T00:00:06Z", "price_change_percentage": { "h24": "2.594" }, "volume_usd": { "h24": "42944161.2" },
            "reserve_in_usd": "14226735.2476", "pool_fee_percentage": null },
            "relationships": { "dex": { "data": { "id": "orca", "type": "dex" } } } }, { "attributes": { "address": "not an address" } }] });
        let list = parse_pools(&v).unwrap();
        assert_eq!(list.len(), 1);
        let m = &list[0];
        assert_eq!((m.venue.as_str(), m.symbol.as_str(), m.name.as_str()), ("solana", "SOL-USDC-Czfq3xZZDmsdGdUyrNLtRhGc47cXcZtLG4crryfu44zE", "SOL/USDC · Orca"));
        assert!((m.change_24h - 0.02594).abs() < 1e-12 && m.funding.is_nan() && m.taker_fee.is_nan() && m.price_decimals == 3);
        assert_eq!(lock(&CREATED).as_ref().unwrap().get("Czfq3xZZDmsdGdUyrNLtRhGc47cXcZtLG4crryfu44zE"), Some(&1_777_593_606_000));
    }

    #[test]
    fn candles_from_the_answer() {
        let v = json!({ "data": { "attributes": { "ohlcv_list": [
            [1797105600, 57.55, 57.73, 57.54, 57.5, 575.0], [1797102000, 57.52, 57.61, 57.29, 57.55, 0.0] ] } } });
        let bars = parse_ohlcv(&v).unwrap();
        assert_eq!(bars.iter().map(|b| b.t).collect::<Vec<_>>(), [1_797_102_000_000, 1_797_105_600_000]);
        assert!((bars[1].v - 10.0).abs() < 1e-12, "USD volume is turned into coins at the close");
        assert!(parse_ohlcv(&json!({ "errors": [] })).is_err());
    }

    #[test]
    fn a_quiet_pool_has_flat_bars() {
        let bar = |t: i64, c: f64| Bar { t, o: c, h: c + 1.0, l: c - 1.0, c, v: 5.0 };
        let out = flat_fill(&[bar(0, 10.0), bar(30, 12.0)], Some(50), 10);
        assert_eq!(out.iter().map(|b| b.t).collect::<Vec<_>>(), [0, 10, 20, 30, 40, 50]);
        assert_eq!((out[1].o, out[1].h, out[1].l, out[1].c, out[1].v), (10.0, 10.0, 10.0, 10.0, 0.0), "the last close, flat, no volume");
        assert_eq!((out[4].c, out[5].c, out[5].v), (12.0, 12.0, 0.0));
        assert_eq!(flat_fill(&[bar(0, 1.0)], None, 10).len(), 1, "nothing after the newest trade");
    }

    #[test]
    fn keys_and_plans() {
        let env = dotenv("# a comment\nexport COINGECKO_API_KEY=\"CG-abc\"\nCOINGECKO_PLAN=demo # the free one\n");
        assert_eq!(env.get("COINGECKO_API_KEY").map(String::as_str), Some("CG-abc"));
        assert_eq!(access_from(env.get("COINGECKO_API_KEY").cloned(), env.get("COINGECKO_PLAN").cloned()), Access::Demo("CG-abc".into()));
        assert_eq!(access_from(Some("CG-abc".into()), None), Access::Pro("CG-abc".into()));
        assert_eq!(access_from(Some("  ".into()), Some("pro".into())), Access::Public);
        assert_eq!(Access::Public.base(), "https://api.geckoterminal.com/api/v2");
    }
}
