//! `tail.*`: the graveyard test. One bot (or plain holding) on EVERY Solana pool born on one day, the dead ones
//! included, and the same figure on the pools that are still alive today: the gap between the two is what a test
//! on today's survivors hides.
//!
//! The rules, each one decided with what a trader could know at the time:
//! * **Born that day**: every pool CoinGecko says was created in the UTC day (`CoinGecko::born`, megafilter).
//! * **Busy on day one**: the pools that traded at least `min_volume` USD in their first 24 hours (from their own
//!   candles). That is the list a trader could have drawn up the next morning; how the pool ends is not used.
//! * **Traded from hour 24 for `days` days**, hourly bars, the Solana pool cost (pool fee + slippage) on each side,
//!   long only, 1x, the same money (`cap`) in each pool.
//! * **Alive today**: liquidity today of at least `ALIVE_USD`. Only the split of the results uses it.
//!
//! Candles are kept in `tail/bars/<address>.json` (the past does not change), the last run of each day and bot in
//! `tail/runs/<day>-<bot>.json`.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{json, Value};
use tailtest_core::{dataset, Data};
use tailtest_data::{Bar, CoinGecko, Market, Venue};

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;
fn floor_to(x: i64, step: i64) -> i64 { x.div_euclid(step) * step }

use crate::ctx::{bad, failed, num_or, now_ms, safe_name, Fail, Host, Res};

/// Liquidity (USD) today that counts a pool as alive.
pub const ALIVE_USD: f64 = 10_000.0;
/// Pools fetched and tested at once.
const AT_ONCE: usize = 8;

pub fn call(h: &Arc<Host>, verb: &str, a: &Value) -> Res {
    match verb {
        "start" => start(h, a),
        "last" => last(h, a),
        "runs" => Ok(runs(h)),
        _ => super::unknown("tail", verb),
    }
}

struct Ask {
    day: i64,
    file: Option<String>,
    min_volume: f64,
    days: i64,
    cap: f64,
    fee: f64,
}

impl Ask {
    fn read(h: &Host, a: &Value) -> Result<Ask, Fail> {
        let day = floor_to(a["day"].as_i64().ok_or_else(|| bad("day is the UTC day as ms"))?, DAY);
        let days = num_or(a, "days", 30.0).round() as i64;
        if !(3..=90).contains(&days) { return Err(bad("Hold for 3 to 90 days.")); }
        if day + (days + 2) * DAY > now_ms() { return Err(bad(format!("Pick a day at least {} days ago, so every pool has its {days} days behind it.", days + 2))); }
        if day < 1_609_459_200_000 { return Err(bad("Pick a day from 2021 on.")); }
        let file = match a["file"].as_str().filter(|s| !s.is_empty()) { Some(f) => Some(safe_name(f, ".py")?), None => None };
        let set = super::app::settings(h);
        Ok(Ask { day, file, min_volume: num_or(a, "min_volume", 10_000.0).max(0.0), days, cap: num_or(a, "cap", 1_000.0).max(1.0),
            fee: a["fee"].as_f64().or_else(|| set["fees"]["solana"].as_f64()).unwrap_or(0.006) })
    }
    /// The file of a run: the day, the bot, the day-one volume and the days held (each of them changes the answer).
    fn name(&self) -> String { format!("{}-{}-{}-{}", self.day, self.file.as_deref().map(|f| f.trim_end_matches(".py")).unwrap_or("hold"), self.min_volume.round(), self.days) }
}

/// A run made on 13 Dec 2026 (buy and hold on the pools born on 1 Sep 2026), so the screen opens on a real
/// result on a Mac with no CoinGecko key. Written once, when the folder has no run.
const SAMPLE: &[u8] = include_bytes!("../../sample_tail_run.json");

pub fn seed(h: &Host) {
    let dir = h.path("tail/runs");
    if std::fs::read_dir(&dir).map(|mut d| d.next().is_some()).unwrap_or(false) { return; }
    let Ok(v) = serde_json::from_slice::<Value>(SAMPLE) else { return };
    let (Some(day), file) = (v["day"].as_i64(), v["file"].as_str()) else { return };
    let ask = Ask { day, file: file.map(String::from), min_volume: v["min_volume"].as_f64().unwrap_or(0.0), days: v["days"].as_i64().unwrap_or(0), cap: 0.0, fee: 0.0 };
    let _ = h.write(&format!("tail/runs/{}.json", ask.name()), &v);
}

/// The saved runs, newest first: what each one asked, not its pools.
fn runs(h: &Host) -> Value {
    let mut out: Vec<Value> = std::fs::read_dir(h.path("tail/runs")).into_iter().flatten().flatten()
        .filter_map(|e| serde_json::from_slice::<Value>(&std::fs::read(e.path()).ok()?).ok())
        .map(|v| json!({ "day": v["day"], "file": v["file"], "days": v["days"], "min_volume": v["min_volume"], "ran": v["ran"], "n": v["all"]["n"] }))
        .collect();
    out.sort_by_key(|v| -v["ran"].as_i64().unwrap_or(0));
    Value::Array(out)
}

/// The last run of a day and bot, if any.
fn last(h: &Host, a: &Value) -> Res {
    let ask = Ask::read(h, a)?;
    Ok(h.read::<Value>(&format!("tail/runs/{}.json", ask.name())).unwrap_or(Value::Null))
}

fn start(h: &Arc<Host>, a: &Value) -> Res {
    let ask = Ask::read(h, a)?;
    if let Some(f) = &ask.file { if !super::bots::path(h, f)?.exists() { return Err(bad(format!("there is no bot file {f}"))); } }
    let about = json!({ "day": ask.day, "file": ask.file });
    let id = h.jobs.start(h, "tail", about, move |h, job| {
        let cg = CoinGecko::new();
        job.progress(json!({ "stage": "find", "done": 0, "total": 0 }));
        let born = cg.born(ask.day, ask.day + DAY, &mut |n| { job.progress(json!({ "stage": "find", "done": n, "total": 0 })); !job.cancelled() })?;
        if job.cancelled() { return Err(Fail::new("cancelled", "Stopped")); }
        if born.is_empty() { return Err(failed("CoinGecko lists no Solana pool born on that day.")); }

        // the candles of every pool, from its birth to the end of the stretch
        let total = born.len();
        let done = AtomicUsize::new(0);
        let bars: Vec<Mutex<Option<Result<Vec<Bar>, String>>>> = born.iter().map(|_| Mutex::new(None)).collect();
        let next = AtomicUsize::new(0);
        std::thread::scope(|s| {
            for _ in 0..AT_ONCE {
                s.spawn(|| loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= total || job.cancelled() { break; }
                    let (m, created) = &born[i];
                    let got = candles(h, &cg, m, *created, ask.days).map_err(|e| e.message);
                    *bars[i].lock().unwrap() = Some(got);
                    let k = done.fetch_add(1, Ordering::Relaxed) + 1;
                    job.progress(json!({ "stage": "candles", "done": k, "total": total }));
                });
            }
        });
        if job.cancelled() { return Err(Fail::new("cancelled", "Stopped")); }

        // who was busy on day one, then the test of each
        let mut picked: Vec<(usize, Vec<Bar>, f64)> = Vec::new();
        let mut skipped = json!({ "quiet": 0, "short": 0, "failed": 0 });
        for (i, cell) in bars.into_iter().enumerate() {
            match cell.into_inner().unwrap() {
                Some(Ok(b)) => {
                    let first = b.iter().take(24).map(|x| x.v * x.c).sum::<f64>();
                    if b.len() < 24 + 24 { bump(&mut skipped, "short"); }
                    else if first < ask.min_volume { bump(&mut skipped, "quiet"); }
                    else { picked.push((i, b, first)); }
                }
                _ => bump(&mut skipped, "failed"),
            }
        }
        let total = picked.len();
        let done = AtomicUsize::new(0);
        let rows: Mutex<Vec<Value>> = Mutex::new(Vec::new());
        let next = AtomicUsize::new(0);
        let bot_path = match &ask.file { Some(f) => Some(super::bots::path(h, f)?.display().to_string()), None => None };
        std::thread::scope(|s| {
            for _ in 0..AT_ONCE {
                s.spawn(|| loop {
                    let k = next.fetch_add(1, Ordering::Relaxed);
                    if k >= total || job.cancelled() { break; }
                    let (i, b, first) = &picked[k];
                    let (m, created) = &born[*i];
                    let row = test_one(h, &ask, bot_path.as_deref(), m, *created, b, *first);
                    rows.lock().unwrap().push(row);
                    let d = done.fetch_add(1, Ordering::Relaxed) + 1;
                    job.progress(json!({ "stage": "test", "done": d, "total": total }));
                });
            }
        });
        if job.cancelled() { return Err(Fail::new("cancelled", "Stopped")); }
        let mut rows = rows.into_inner().unwrap();
        rows.sort_by(|a, b| b["first_day"].as_f64().unwrap_or(0.0).total_cmp(&a["first_day"].as_f64().unwrap_or(0.0)));
        let never = rows.iter().filter(|r| r["traded"] == false).count();
        let ok: Vec<&Value> = rows.iter().filter(|r| r["error"].is_null() && r["traded"] == true).collect();
        let alive: Vec<&Value> = ok.iter().copied().filter(|r| r["alive"] == true).collect();
        let out = json!({
            "day": ask.day, "file": ask.file, "days": ask.days, "cap": ask.cap, "fee": ask.fee, "min_volume": ask.min_volume, "alive_usd": ALIVE_USD,
            "born": born.len(), "skipped": skipped, "never": never, "picked": rows.len(), "dust_usd": DUST_USD, "ran": now_ms(),
            "all": sums(&ok, ask.cap), "alive": sums(&alive, ask.cap), "rows": rows,
        });
        h.write(&format!("tail/runs/{}.json", ask.name()), &out)?;
        Ok(out)
    });
    Ok(json!({ "job": id }))
}

fn bump(v: &mut Value, k: &str) { v[k] = json!(v[k].as_u64().unwrap_or(0) + 1); }

/// A pool's hourly candles from its birth hour for `days` + 1 days, kept on disk after the first download.
fn candles(h: &Host, cg: &CoinGecko, m: &Market, created: i64, days: i64) -> Result<Vec<Bar>, Fail> {
    let addr = tailtest_data::coingecko_address(&m.symbol).to_string();
    let rel = format!("tail/bars/{addr}.json");
    let (a, z) = (floor_to(created, HOUR), floor_to(created, HOUR) + (days + 1) * DAY);
    if let Some((to, b)) = h.read::<(i64, Vec<Bar>)>(&rel) { if to >= z { return Ok(b.into_iter().filter(|x| x.t <= z).collect()); } }
    let mut out: Vec<Bar> = Vec::new();
    cg.candles(&m.symbol, "1h", a, z, &mut |p| { out.extend_from_slice(p); true })?;
    out.sort_by_key(|b| b.t);
    out.dedup_by_key(|b| b.t);
    h.write(&rel, &(z, &out))?;
    Ok(out)
}

/// One pool: holding it from hour 24, and the bot on the same stretch when one is picked.
/// An hour with less than this traded (USD) does not set the price: a few dollars swapped at an absurd price in a
/// pool nobody trades is not a price anyone could have sold at (measured 13 Dec 2026: the "best" pool of 1 Sep 2026
/// went up 7,500,000 times on one $15 swap).
pub const DUST_USD: f64 = 100.0;

/// The pool's bars as the test reads them: an hour under [`DUST_USD`] stands flat at the last close (its volume
/// kept). Also how many hours were flattened.
fn cleaned(b: &[Bar]) -> (Vec<Bar>, usize) {
    let mut out = b.to_vec();
    let mut n = 0;
    for i in 1..out.len() {
        if out[i].v * out[i].c < DUST_USD {
            let p = out[i - 1].c;
            if out[i].c != p || out[i].h != p || out[i].l != p { n += 1; }
            out[i] = Bar { t: out[i].t, o: p, h: p, l: p, c: p, v: out[i].v };
        }
    }
    (out, n)
}

/// What can be sold at the end: no more than the pool traded (USD) in the last 24 hours of the stretch.
fn room(b: &[Bar], i1: usize) -> f64 {
    b[i1.saturating_sub(24)..i1].iter().map(|x| x.v * x.c).sum()
}

/// One pool. The buy is at the close of the first hour from hour 24 on in which the pool really traded (a pool that
/// never traded again after its first day is not bought: it is counted apart). The position is sold at the end, at
/// the last close, and no more of it than the pool traded in the last 24 hours; the rest is counted as worth nothing.
/// A bot is tested from hour 24 on the same bars, and the part of a position still open at the end that the pool
/// could not take counts as nothing too.
fn test_one(h: &Arc<Host>, ask: &Ask, bot: Option<&str>, m: &Market, created: i64, raw: &[Bar], first_day: f64) -> Value {
    let (b, flat) = cleaned(raw);
    let i1 = (24 + (ask.days * 24) as usize).min(b.len());
    let start = (24..i1).find(|i| b[*i].v * b[*i].c >= DUST_USD);
    let room = room(&b, i1);
    let mut row = json!({
        "symbol": m.symbol, "name": m.name, "created": created, "first_day": first_day,
        "liquidity": m.open_interest, "volume_24h": m.volume_24h, "alive": m.open_interest >= ALIVE_USD,
        "flat_hours": flat, "room": room, "traded": start.is_some(), "error": Value::Null, "n": Value::Null,
    });
    let Some(i0) = start else {
        row["hold"] = json!(0.0); row["net"] = json!(0.0); row["stuck"] = json!(0.0);
        return row;
    };
    let (p0, p1) = (b[i0].c, b[i1 - 1].c);
    let coins = ask.cap * (1.0 - ask.fee) / p0;
    let worth = coins * p1;
    let sold = worth.min(room);
    let hold = sold * (1.0 - ask.fee) - ask.cap;
    let low = b[i0..i1].iter().map(|x| x.l).fold(f64::INFINITY, f64::min);
    row["p0"] = json!(p0); row["p1"] = json!(p1); row["bought"] = json!(b[i0].t);
    row["worst"] = json!(low / p0 - 1.0);
    row["hold"] = json!(hold); row["net"] = json!(hold); row["stuck"] = json!(worth - sold);
    if let Some(path) = bot {
        match run_bot(h, ask, path, m, &b, 24, i1, room) {
            Ok((net, n, stuck)) => { row["net"] = json!(net); row["n"] = json!(n); row["stuck"] = json!(stuck); }
            Err(e) => row["error"] = json!(e),
        }
    }
    row
}

fn run_bot(h: &Arc<Host>, ask: &Ask, path: &str, m: &Market, b: &[Bar], i0: usize, i1: usize, room: f64) -> Result<(f64, u64, f64), String> {
    let col = |f: fn(&Bar) -> f64| -> Vec<f64> { b.iter().map(f).collect() };
    let d = Data::new(b.iter().map(|x| x.t).collect(), col(|x| x.o), col(|x| x.h), col(|x| x.l), col(|x| x.c), col(|x| x.v));
    let addr = tailtest_data::coingecko_address(&m.symbol);
    let p = h.path("cache").join("tail").join(format!("{addr}.tfd"));
    std::fs::create_dir_all(p.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&p, dataset::to_bytes(&d, &json!({ "venue": "solana", "symbol": m.symbol, "tf": "1h" }))).map_err(|e| e.to_string())?;
    let cmd = json!({ "cmd": "test", "file": path, "data": p.display().to_string(), "params": {}, "i0": i0, "i1": i1, "cap": ask.cap, "fee": ask.fee, "lev": 1.0, "funding": false });
    let a = h.workers.call(&cmd, Duration::from_secs(60), None, &mut |_| {}).map_err(|e| e.message)?;
    if a["ok"] != true { return Err(a["error"]["message"].as_str().unwrap_or("the bot stopped with an error").to_string()); }
    let r = &a["result"];
    // the position the test closed at the end ("End") is sold only as far as the pool's last 24 hours allow
    let end = r["trades"].as_array().and_then(|t| t.iter().rev().find(|x| x["why"] == "End")).map(|x| x["q"].as_f64().unwrap_or(0.0) * x["out"].as_f64().unwrap_or(0.0)).unwrap_or(0.0);
    let stuck = (end - room).max(0.0);
    Ok((r["net"].as_f64().unwrap_or(0.0) - stuck * (1.0 - ask.fee), r["n"].as_u64().unwrap_or(0), stuck))
}

/// The figures of a group of pools with the same money in each.
fn sums(rows: &[&Value], cap: f64) -> Value {
    let n = rows.len();
    if n == 0 { return json!({ "n": 0 }); }
    let f = |k: &str| -> Vec<f64> { rows.iter().map(|r| r[k].as_f64().unwrap_or(0.0)).collect() };
    let net = f("net");
    let hold = f("hold");
    let mut pct: Vec<f64> = net.iter().map(|x| x / cap).collect();
    pct.sort_by(f64::total_cmp);
    let median = if n % 2 == 1 { pct[n / 2] } else { (pct[n / 2 - 1] + pct[n / 2]) / 2.0 };
    let sum: f64 = net.iter().sum();
    json!({ "n": n, "net": sum, "put": cap * n as f64, "ret": sum / (cap * n as f64), "median": median,
        "won": net.iter().filter(|x| **x > 0.0).count(), "wiped": pct.iter().filter(|x| **x <= -0.9).count(),
        "stuck": rows.iter().map(|r| r["stuck"].as_f64().unwrap_or(0.0)).sum::<f64>(),
        "hold": hold.iter().sum::<f64>(), "hold_ret": hold.iter().sum::<f64>() / (cap * n as f64) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_of_a_group() {
        let r = [json!({ "net": 500.0, "hold": 500.0 }), json!({ "net": -950.0, "hold": -990.0 }), json!({ "net": 100.0, "hold": 0.0 })];
        let s = sums(&r.iter().collect::<Vec<_>>(), 1_000.0);
        assert_eq!((s["n"].as_u64(), s["won"].as_u64(), s["wiped"].as_u64()), (Some(3), Some(2), Some(1)));
        assert!((s["ret"].as_f64().unwrap() - (-350.0 / 3000.0)).abs() < 1e-12);
        assert!((s["median"].as_f64().unwrap() - 0.1).abs() < 1e-12);
        assert_eq!(sums(&[], 1_000.0)["n"], 0);
    }

    fn bar(t: i64, c: f64, usd: f64) -> Bar { Bar { t, o: c, h: c * 1.1, l: c * 0.9, c, v: usd / c } }

    #[test]
    fn a_dust_swap_does_not_set_the_price() {
        let (b, n) = cleaned(&[bar(0, 1.0, 500.0), bar(1, 7_500_000.0, 15.0), bar(2, 1.2, 300.0)]);
        assert_eq!((b[1].c, b[1].h, b[1].l, n), (1.0, 1.0, 1.0, 1));
        assert_eq!(b[2].c, 1.2);
    }

    #[test]
    fn the_exit_is_no_bigger_than_the_last_day_traded() {
        let b: Vec<Bar> = (0..48).map(|i| bar(i, 1.0, if i < 40 { 1_000.0 } else { 10.0 })).collect();
        // hours 24..47: 16 hours of $1,000 and 8 of $10
        assert!((room(&b, 48) - 16_080.0).abs() < 1e-6);
        assert_eq!(room(&b, 10), 10_000.0);
    }
}
