//! The perpetual DEXes on Solana that CoinGecko lists with live data (checked 13 Dec 2026, `GET
//! /derivatives/exchanges/list`): Pacifica (`pacifica`, about 80 perpetuals) and Phoenix (`phoenix`, about 117,
//! US stocks among them). GMX's Solana deployment is listed too but has no public candle API; Drift, Flash Trade
//! and Mango are listed with no tickers.
//!
//! * **The market list is CoinGecko's.** Each venue's markets, last price, 24 h change, funding now, open interest and
//!   volume in USD come from `GET /derivatives/exchanges/{id}?include_tickers=unexpired`. The venue's own symbol is
//!   the last part of the ticker's `trade_url` (`.../trade/kBONK` is `kBONK`).
//! * **History is the venue's own.** CoinGecko keeps no history of derivatives, so candles and past funding come
//!   from each venue's public API, no key:
//!   * Pacifica (`api.pacifica.fi/api/v1`, measured 13 Dec 2026): `GET /kline?symbol&interval&start_time&end_time
//!     &limit` (at most 4000 bars, and the stretch may hold no more bars than `limit`), oldest first, volume in
//!     coins. `GET /funding_rate/history?symbol&limit&cursor`: newest first, at most 4000 a page, `funding_rate` a
//!     SHARE for the hour, `created_at` a few seconds after the hour it settles. `GET /info`: every market with its
//!     listing time. Charged hourly; above zero longs pay. 100 credits a minute for an address with no key, a
//!     candle call costs several.
//!   * Phoenix (`perp-api.phoenix.trade`): `GET /v1/candles/{symbol}?timeframe&startTime&endTime&limit`: the newest
//!     `limit` bars of the stretch (both ends included), oldest first, volume in coins. `GET
//!     /v1/funding/{symbol}/rates?startTime&endTime&limit`: `timestamp` in SECONDS (the hour settled),
//!     `fundingRatePercentage` in PERCENT for the hour, a stretch of at most a year. Charged hourly; above zero longs
//!     pay. SOL is served from early December 2025.
//! * Funding follows the app's one rule: a payment is filed one minute before the hour that charged it, so it sits on
//!   the bar that closes then ([`filed_under`]).

use std::collections::HashMap;
use std::sync::Mutex;

use serde_json::Value;

use crate::coingecko::CoinGecko;
use crate::hyperliquid::filed_under;
use crate::net::{busiest_first, fig, int, json_of, lock, now_ms, num, patient, query, wait_out, Limiter, Req};
use crate::{ceil_to, floor_to, step_ms, Bar, Error, Market, Venue, DAY, HOUR};

const TFS: [&str; 6] = ["1m", "5m", "15m", "1h", "4h", "1d"];

/// Markets out of CoinGecko's tickers of one exchange: perpetuals only, the venue's symbol from `trade_url`.
/// `fee`: the venue's base taker fee as a share (CoinGecko does not publish fees).
fn markets_of(tickers: &[Value], venue: &str, fee: f64) -> Vec<Market> {
    let mut out = Vec::new();
    for t in tickers {
        if t["contract_type"].as_str() != Some("perpetual") || !t["expired_at"].is_null() {
            continue;
        }
        let symbol = t["trade_url"].as_str().and_then(|u| u.trim_end_matches('/').rsplit('/').next()).filter(|s| !s.is_empty() && !s.contains('?'))
            .map(String::from).or_else(|| t["base"].as_str().map(String::from));
        let Some(symbol) = symbol else { continue };
        let price = fig(&t["last"]);
        out.push(Market {
            venue: venue.to_string(),
            name: symbol.clone(),
            symbol,
            price,
            change_24h: fig(&t["h24_percentage_change"]) / 100.0,
            volume_24h: fig(&t["converted_volume"]["usd"]),
            // CoinGecko writes the funding of these venues in percent for the hour, as the app keeps it
            funding: fig(&t["funding_rate"]),
            open_interest: fig(&t["open_interest_usd"]),
            taker_fee: fee,
            price_decimals: decimals_for(price),
            size_decimals: 2,
        });
    }
    out.sort_by(|a, b| a.symbol.cmp(&b.symbol));
    out.dedup_by(|a, b| a.symbol == b.symbol);
    busiest_first(&mut out);
    out
}

fn decimals_for(price: f64) -> u32 {
    if !(price > 0.0) {
        return 2;
    }
    (4 - price.log10().floor() as i32).clamp(1, 10) as u32
}

/// One GET to a venue, its "too many" waited out when the wait is short.
fn get(pace: &'static Limiter, url: &str, path: &str) -> Result<Value, Error> {
    let body = patient(|| pace.call(&Req { url, body: None, cost: 0.0, gap_ms: 0 }, || Ok(()), |reply| pace.body(reply, path)), wait_out(pace.venue))?;
    json_of(&body)
}

// ---- Pacifica --------------------------------------------------------------------------------------------------

const PACIFICA: &str = "https://api.pacifica.fi/api/v1";
/// 100 credits a minute without a key, a candle call costs several: one call every 2 s.
static PACIFICA_PACE: Limiter = Limiter::new("pacifica", 2_000, None, None);
const PACIFICA_PAGE: i64 = 4000;
/// The base tier's taker fee.
const PACIFICA_TAKER: f64 = 0.0004;
static PACIFICA_LISTED: Mutex<Option<HashMap<String, i64>>> = Mutex::new(None);

/// The Pacifica client.
#[derive(Default)]
pub struct Pacifica;

impl Pacifica {
    pub fn new() -> Pacifica {
        Pacifica
    }

    fn get(&self, path: &str, q: &str) -> Result<Value, Error> {
        let v = get(&PACIFICA_PACE, &format!("{PACIFICA}{path}?{q}"), path)?;
        if v["success"].as_bool() == Some(false) {
            let said = v["error"].as_str().unwrap_or("no reason given");
            return Err(Error::Unknown(format!("Pacifica refused the request: {said}.")));
        }
        Ok(v)
    }

    /// When a market was listed (ms), from `/info`, asked once.
    fn listed(&self, symbol: &str) -> Result<i64, Error> {
        if let Some(t) = lock(&PACIFICA_LISTED).as_ref().and_then(|m| m.get(symbol).copied()) {
            return Ok(t);
        }
        let v = self.get("/info", "")?;
        let rows = v["data"].as_array().ok_or_else(|| Error::Shape("Pacifica's market info has no list".into()))?;
        let map: HashMap<String, i64> = rows.iter().filter_map(|r| Some((r["symbol"].as_str()?.to_string(), int(&r["created_at"]).unwrap_or(0)))).collect();
        let t = map.get(symbol).copied();
        *lock(&PACIFICA_LISTED) = Some(map);
        t.ok_or_else(|| Error::Unknown(format!("Pacifica has no perpetual named {symbol}.")))
    }
}

fn parse_pacifica_candles(v: &Value) -> Result<Vec<Bar>, Error> {
    let rows = v["data"].as_array().ok_or_else(|| Error::Shape("Pacifica's candles have no list".into()))?;
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        match (int(&r["t"]), num(&r["o"]), num(&r["h"]), num(&r["l"]), num(&r["c"]), num(&r["v"])) {
            (Some(t), Some(o), Some(h), Some(l), Some(c), Some(v)) => out.push(Bar { t, o, h, l, c, v }),
            _ => return Err(Error::Shape("a Pacifica candle lacks its time or one of its prices".into())),
        }
    }
    out.sort_by_key(|b| b.t);
    out.dedup_by_key(|b| b.t);
    Ok(out)
}

/// `(settled ms, percent for the hour)` out of a page of `/funding_rate/history`, with the page's cursor.
fn parse_pacifica_funding(v: &Value) -> Result<(Vec<(i64, f64)>, Option<String>), Error> {
    let rows = v["data"].as_array().ok_or_else(|| Error::Shape("Pacifica's funding history has no list".into()))?;
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        match (int(&r["created_at"]), num(&r["funding_rate"])) {
            (Some(t), Some(rate)) => out.push((t, rate * 100.0)),
            _ => return Err(Error::Shape("a Pacifica funding row lacks its time or rate".into())),
        }
    }
    let more = v["has_more"].as_bool().unwrap_or(false);
    Ok((out, v["next_cursor"].as_str().filter(|_| more).map(String::from)))
}

impl Venue for Pacifica {
    fn id(&self) -> &'static str {
        "pacifica"
    }

    fn name(&self) -> &'static str {
        "Pacifica"
    }

    fn timeframes(&self) -> &'static [&'static str] {
        &TFS
    }

    fn markets(&self) -> Result<Vec<Market>, Error> {
        Ok(markets_of(&CoinGecko::new().derivatives("pacifica")?, "pacifica", PACIFICA_TAKER))
    }

    fn candles(&self, symbol: &str, tf: &str, from: i64, to: i64, on_page: &mut dyn FnMut(&[Bar]) -> bool) -> Result<(), Error> {
        let step = step_ms(tf).filter(|_| TFS.contains(&tf)).ok_or_else(|| Error::Unknown(format!("Pacifica does not serve {tf} candles.")))?;
        let listed = self.listed(symbol)?;
        let mut a = ceil_to(from.max(floor_to(listed, step)), step);
        let b = floor_to(to.min(now_ms()), step);
        while a <= b {
            let n = ((b - a) / step + 1).min(PACIFICA_PAGE);
            let end = a + n * step - 1;
            let v = self.get("/kline", &format!("symbol={}&interval={tf}&start_time={a}&end_time={end}&limit={n}", query(symbol)))?;
            let mut page = parse_pacifica_candles(&v)?;
            page.retain(|x| x.t >= a && x.t <= end);
            if !page.is_empty() && !on_page(&page) {
                return Ok(());
            }
            a += n * step;
        }
        Ok(())
    }

    /// Pages from the newest back to `from` (the history takes no time range, only a cursor).
    fn funding(&self, symbol: &str, from: i64, to: i64) -> Result<Vec<(i64, f64)>, Error> {
        let mut out = Vec::new();
        let mut cursor: Option<String> = None;
        loop {
            let q = match &cursor {
                Some(c) => format!("symbol={}&limit=4000&cursor={}", query(symbol), query(c)),
                None => format!("symbol={}&limit=4000", query(symbol)),
            };
            let (page, next) = parse_pacifica_funding(&self.get("/funding_rate/history", &q)?)?;
            let oldest = page.iter().map(|e| e.0).min();
            out.extend(page.into_iter().map(|(t, pct)| (filed_under(t), pct)));
            match (next, oldest) {
                (Some(c), Some(o)) if filed_under(o) > from => cursor = Some(c),
                _ => break,
            }
        }
        out.retain(|e| e.0 >= from && e.0 <= to);
        out.sort_by_key(|e| e.0);
        out.dedup_by_key(|e| e.0);
        Ok(out)
    }

    fn reach(&self, _tf: &str) -> Option<i64> {
        None
    }

    /// One walk of the cursor covers any stretch.
    fn funding_span(&self) -> i64 {
        10 * 365 * DAY
    }
}

// ---- Phoenix ---------------------------------------------------------------------------------------------------

const PHOENIX: &str = "https://perp-api.phoenix.trade";
static PHOENIX_PACE: Limiter = Limiter::new("phoenix", 400, None, None);
const PHOENIX_PAGE: i64 = 2500;
/// `takerFee` of every market in `/exchange/markets` (13 Dec 2026).
const PHOENIX_TAKER: f64 = 0.00035;
/// The funding call takes a stretch of at most a year.
const PHOENIX_FUNDING_SPAN: i64 = 360 * DAY;
static PHOENIX_LISTED: Mutex<Option<HashMap<String, i64>>> = Mutex::new(None);

/// The Phoenix client.
#[derive(Default)]
pub struct Phoenix;

impl Phoenix {
    pub fn new() -> Phoenix {
        Phoenix
    }

    fn get(&self, path: &str, q: &str) -> Result<Value, Error> {
        let v = get(&PHOENIX_PACE, &format!("{PHOENIX}{path}?{q}"), path)?;
        if let Some(said) = v["error"].as_str() {
            return Err(Error::Unknown(format!("Phoenix refused the request: {said}.")));
        }
        Ok(v)
    }

    /// The first day a market has a candle: the venue publishes no listing time, its daily candles say it (one call).
    fn listed(&self, symbol: &str) -> Result<i64, Error> {
        if let Some(t) = lock(&PHOENIX_LISTED).as_ref().and_then(|m| m.get(symbol).copied()) {
            return Ok(t);
        }
        let v = self.get(&format!("/v1/candles/{}", query(symbol)), &format!("timeframe=1d&endTime={}&limit={PHOENIX_PAGE}", now_ms()))?;
        let first = parse_phoenix_candles(&v)?.first().map(|b| b.t).ok_or_else(|| Error::Unknown(format!("Phoenix has no candle of {symbol}.")))?;
        lock(&PHOENIX_LISTED).get_or_insert_with(HashMap::new).insert(symbol.to_string(), first);
        Ok(first)
    }
}

fn parse_phoenix_candles(v: &Value) -> Result<Vec<Bar>, Error> {
    let rows = v.as_array().ok_or_else(|| Error::Shape("Phoenix's candles are not a list".into()))?;
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        match (int(&r["time"]), num(&r["open"]), num(&r["high"]), num(&r["low"]), num(&r["close"]), num(&r["volume"])) {
            (Some(t), Some(o), Some(h), Some(l), Some(c), Some(v)) => out.push(Bar { t, o, h, l, c, v }),
            _ => return Err(Error::Shape("a Phoenix candle lacks its time or one of its prices".into())),
        }
    }
    out.sort_by_key(|b| b.t);
    out.dedup_by_key(|b| b.t);
    Ok(out)
}

/// `(settled ms, percent for the hour)` out of `{rates: [{timestamp (s), fundingRatePercentage}]}`.
fn parse_phoenix_funding(v: &Value) -> Result<Vec<(i64, f64)>, Error> {
    let rows = v["rates"].as_array().ok_or_else(|| Error::Shape("Phoenix's funding has no list".into()))?;
    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        match (int(&r["timestamp"]), num(&r["fundingRatePercentage"])) {
            (Some(s), Some(pct)) => out.push((s * 1000, pct)),
            _ => return Err(Error::Shape("a Phoenix funding row lacks its time or rate".into())),
        }
    }
    Ok(out)
}

impl Venue for Phoenix {
    fn id(&self) -> &'static str {
        "phoenix"
    }

    fn name(&self) -> &'static str {
        "Phoenix"
    }

    fn timeframes(&self) -> &'static [&'static str] {
        &TFS
    }

    fn markets(&self) -> Result<Vec<Market>, Error> {
        Ok(markets_of(&CoinGecko::new().derivatives("phoenix")?, "phoenix", PHOENIX_TAKER))
    }

    fn candles(&self, symbol: &str, tf: &str, from: i64, to: i64, on_page: &mut dyn FnMut(&[Bar]) -> bool) -> Result<(), Error> {
        let step = step_ms(tf).filter(|_| TFS.contains(&tf)).ok_or_else(|| Error::Unknown(format!("Phoenix does not serve {tf} candles.")))?;
        let listed = self.listed(symbol)?;
        let mut a = ceil_to(from.max(floor_to(listed, step)), step);
        let b = floor_to(to.min(now_ms()), step);
        while a <= b {
            let n = ((b - a) / step + 1).min(PHOENIX_PAGE);
            let end = a + (n - 1) * step;
            let v = self.get(&format!("/v1/candles/{}", query(symbol)), &format!("timeframe={tf}&startTime={a}&endTime={end}&limit={n}"))?;
            let mut page = parse_phoenix_candles(&v)?;
            page.retain(|x| x.t >= a && x.t <= end);
            if !page.is_empty() && !on_page(&page) {
                return Ok(());
            }
            a += n * step;
        }
        Ok(())
    }

    fn funding(&self, symbol: &str, from: i64, to: i64) -> Result<Vec<(i64, f64)>, Error> {
        // the stamps whose filed time is in [from, to]
        let (a, b) = (from + crate::MINUTE - 1, (to + crate::MINUTE).min(now_ms()));
        if a > b {
            return Ok(Vec::new());
        }
        let v = self.get(&format!("/v1/funding/{}/rates", query(symbol)), &format!("startTime={a}&endTime={b}&limit=10000"))?;
        let mut out: Vec<(i64, f64)> = parse_phoenix_funding(&v)?.into_iter().map(|(t, pct)| (filed_under(t), pct)).collect();
        out.retain(|e| e.0 >= from && e.0 <= to);
        out.sort_by_key(|e| e.0);
        out.dedup_by_key(|e| e.0);
        Ok(out)
    }

    fn reach(&self, _tf: &str) -> Option<i64> {
        None
    }

    fn funding_span(&self) -> i64 {
        PHOENIX_FUNDING_SPAN - HOUR
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn markets_from_coingecko_tickers() {
        // Two tickers of CoinGecko's answer for Pacifica on 13 Dec 2026, cut to the fields read, and a future.
        let t = json!([
            { "symbol": "SOL-PERP_USDC", "base": "SOL", "trade_url": "https://app.pacifica.fi/trade/SOL", "contract_type": "perpetual", "last": 57.55,
              "h24_percentage_change": 2.763, "funding_rate": 0.001, "open_interest_usd": 4826039.98, "converted_volume": { "usd": "9967967.76" }, "expired_at": null },
            { "symbol": "KBONK-PERP_USDC", "base": "KBONK", "trade_url": "https://app.pacifica.fi/trade/kBONK", "contract_type": "perpetual", "last": 0.0093,
              "h24_percentage_change": -1.0, "funding_rate": -0.002, "open_interest_usd": 1000.0, "converted_volume": { "usd": "50000" }, "expired_at": null },
            { "symbol": "BTC-0326", "base": "BTC", "trade_url": "x/BTC", "contract_type": "futures", "last": 1.0 } ]);
        let m = markets_of(t.as_array().unwrap(), "pacifica", PACIFICA_TAKER);
        assert_eq!(m.iter().map(|x| x.symbol.as_str()).collect::<Vec<_>>(), ["SOL", "kBONK"]);
        assert_eq!((m[0].venue.as_str(), m[0].price, m[0].funding, m[0].price_decimals), ("pacifica", 57.55, 0.001, 3));
        assert!((m[0].change_24h - 0.02763).abs() < 1e-12 && (m[0].volume_24h - 9967967.76).abs() < 1e-6);
    }

    #[test]
    fn pacifica_answers() {
        let v = json!({ "success": true, "data": [
            { "t": 1796853600000i64, "T": 1796857200000i64, "s": "SOL", "i": "1h", "o": "61.83", "c": "62.17", "h": "62.44", "l": "61.83", "v": "11589.38", "n": 657 },
            { "t": 1796850000000i64, "T": 1796853600000i64, "s": "SOL", "i": "1h", "o": "62.07", "c": "61.91", "h": "62.19", "l": "61.35", "v": "18803.96", "n": 1087 } ] });
        let bars = parse_pacifica_candles(&v).unwrap();
        assert_eq!(bars[0], Bar { t: 1796850000000, o: 62.07, h: 62.19, l: 61.35, c: 61.91, v: 18803.96 });
        let v = json!({ "success": true, "has_more": true, "next_cursor": "1111jKyuZ", "data": [
            { "oracle_price": "57.6", "funding_rate": "0.0000125", "next_funding_rate": "0.0000085", "created_at": 1797105604397i64 } ] });
        let (f, c) = parse_pacifica_funding(&v).unwrap();
        assert_eq!(c.as_deref(), Some("1111jKyuZ"));
        assert_eq!(f[0].0, 1797105604397);
        assert!((f[0].1 - 0.00125).abs() < 1e-12, "a share for the hour, kept in percent");
        // settled 4 s after the hour: filed one minute before it
        assert_eq!(filed_under(f[0].0), 1797105600000 - 60_000);
    }

    #[test]
    fn phoenix_answers() {
        let v = json!([{ "time": 1797098400000i64, "low": 57.26, "high": 57.84, "open": 57.8, "close": 57.44, "markOpen": 57.77, "volume": 2099.81, "volumeQuote": 120602.2, "tradeCount": 34 }]);
        assert_eq!(parse_phoenix_candles(&v).unwrap(), [Bar { t: 1797098400000, o: 57.8, h: 57.84, l: 57.26, c: 57.44, v: 2099.81 }]);
        let v = json!({ "marketId": 1, "symbol": "SOL", "rates": [{ "timestamp": 1797098400, "fundingRatePercentage": "0.001385" }] });
        assert_eq!(parse_phoenix_funding(&v).unwrap(), [(1797098400000, 0.001385)]);
        assert!(parse_phoenix_funding(&json!({ "error": "Market not found" })).is_err());
    }
}
