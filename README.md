<div align="center">

# Tailtest

**Backtests for the long tail of Solana, dead pools included.**

Write a trading bot in Python, test it on the real history of any Solana DEX pool from the CoinGecko API,
and pay the pool fee, the slippage and the exit you could never make.

[![Licence: Apache 2.0](https://img.shields.io/badge/licence-Apache%202.0-1f6feb)](LICENSE)
[![Data: CoinGecko API](https://img.shields.io/badge/data-CoinGecko%20API-8dc63f)](https://www.coingecko.com/en/api)
[![Chain: Solana](https://img.shields.io/badge/chain-Solana-9945ff)](https://solana.com)
[![macOS](https://img.shields.io/badge/app-macOS%20Apple%20silicon-555)](https://github.com/tuantqse90/tailtest/releases/tag/v0.1.0)
[![Tests: 148 passing](https://img.shields.io/badge/tests-148%20passing-2ea043)](#tests)

**[Website](https://tailtest.nerfdev.com)** ·
**[Demo video, 2 min 53 s](https://github.com/tuantqse90/tailtest/releases/download/v0.1.0/Tailtest-demo.mp4)** ·
**[Download for macOS](https://github.com/tuantqse90/tailtest/releases/tag/v0.1.0)** ·
**[How CoinGecko is used](#how-the-coingecko-api-is-used)**

Built for [Long Tail](https://superteam.fun/earn/hackathon/long-tail), the CoinGecko API x Superteam hackathon on Solana.
Track: **Trading & Financial Markets**.

<a href="https://github.com/tuantqse90/tailtest/releases/download/v0.1.0/Tailtest-demo.mp4"><img src="docs/img/demo.jpg" alt="Watch the demo: a bot on the WIF / SOL pool, in Tailtest" width="880"></a>

</div>

---

## The problem

Almost every backtest of a Solana token runs on tokens that are still alive, because those are the only ones a
data feed still shows. The thousands of pools that pumped and died are missing, so any rule that "buys the
breakout" looks better than it ever was. That is survivorship bias, and on the long tail it is not a rounding
error: it is the whole result.

CoinGecko keeps the dead pools. Tailtest is built on that.

## The finding

Every Solana pool CoinGecko lists as created on **1 September 2026**, bought the morning after and held 30 days,
$1,000 in each, the pool fee and slippage paid both ways:

| | Pools | Return | Median pool | Lost 90% or more | Could not be sold at the end |
| --- | ---: | ---: | ---: | ---: | ---: |
| What a test on today's tokens sees: the survivors | 8 | **+116.7%** | -15.2% | 0 | $2,190 |
| What the day really paid: every pool you could buy | 54 | **-57.5%** | -97.5% | 31 | $27,136 |

- **1,971** pools were born that day. **1,224** traded $10,000 or more in their first 24 hours.
- **1,170** of those never traded again after day one. There was nothing to buy at hour 24.
- A test on the survivors is wrong by **174 points**. The same 54 pools with a moving-average bot: -10.6%.

The app ships with this run, so the **Long tail** screen opens on these figures before you add a key.

![Long tail: survivors against the whole day](docs/img/longtail.jpg)

## Contents

- [What you can do](#what-you-can-do)
- [How the CoinGecko API is used](#how-the-coingecko-api-is-used)
- [How Solana is used](#how-solana-is-used)
- [Architecture](#architecture)
- [The numbers: what a test assumes](#the-numbers-what-a-test-assumes)
- [Quick start](#quick-start)
- [Tests](#tests)
- [Built during the hackathon](#built-during-the-hackathon)
- [Repository layout](#repository-layout)
- [Network and privacy](#network-and-privacy)
- [Status and limits](#status-and-limits)
- [Licence](#licence)

## What you can do

| | |
| --- | --- |
| **Find any pool.** Search every Solana pool CoinGecko knows by token, pair or address, dead ones included. Download its candles, 1 minute to 1 day, back to its first trade. | ![Search](docs/img/solana-search.jpg) |
| **Write a bot.** One short Python file: a class with `on_bar` and numbers you can drag. Every save tests it again; drag a yellow number and the result follows. | ![Code](docs/img/code.jpg) |
| **Read the truth.** The Report: net after the pool fee and slippage, the slippage this pool's depth implies today, where the money went, and four questions every result must answer. | ![Report](docs/img/report.jpg) |
| **Test a whole day.** Long tail runs one strategy on every pool born on a day and splits the result: the survivors, and everything. | ![Every pool](docs/img/longtail-pools.jpg) |

Also in the app: 37 starter bots with their real result on the market you pick, replay bar by bar, a two-number
optimiser with days kept unseen, Solana perps on **Pacifica** and **Phoenix** with hourly funding, paper trading on
live prices, 140 indicators, and a Docs page you can hand to an AI assistant to write bots for you.

```python
from tailtest import Bot, Param, ema, cross_up, cross_down

class MaCross(Bot):
    fast = Param(15, 5, 60)        # drag it in the editor: the test runs again
    slow = Param(140, 40, 260)
    stop = Param("2%")
    take = Param("4%")

    def on_bar(self, bar):
        fast, slow = ema(self.fast), ema(self.slow)
        if cross_up(fast, slow):
            self.close()
            self.buy(self.cash, stop=self.stop, take=self.take)
        if cross_down(fast, slow):
            self.close()
            self.sell(self.cash, stop=self.stop, take=self.take)   # on a pool: closes the long, never shorts
```

## How the CoinGecko API is used

CoinGecko is the only source of Solana data in Tailtest. Every Solana figure on every screen comes from it
(`crates/data/src/coingecko.rs`, `crates/data/src/solperps.rs`).

| Endpoint | What Tailtest does with it |
| --- | --- |
| `GET /onchain/networks/solana/pools?sort=h24_volume_usd_desc` | The Solana DEX market list: 10 pages of the busiest pools, one per pair, at least $50k of liquidity |
| `GET /onchain/search/pools?network=solana&query=` | The search box: a token, a pair, a token address or a pool address, dead pools included |
| `GET /onchain/networks/solana/pools/{address}` | When the pool was created (a download starts at its first trade), and its liquidity today (the slippage estimate on the Report) |
| `GET /onchain/networks/solana/pools/{address}/ohlcv/{minute,hour,day}` | The candles: 1m to 1d, 1,000 a call, paged backward with `before_timestamp` to the pool's first day |
| `GET /onchain/pools/megafilter?networks=solana&pool_created_hour_min=&pool_created_hour_max=` | Long tail: every Solana pool created on one day, about 2,000 a day, with its liquidity today (alive or dead). Paid key |
| `GET /derivatives/exchanges/list`, `GET /derivatives/exchanges/{pacifica,phoenix}?include_tickers=unexpired` | The Solana perp venues CoinGecko tracks, and their markets: price, 24 h change, funding, open interest, volume |

How the data is treated:

- **A quiet hour is a flat bar, not a gap.** CoinGecko has no candle for an hour nobody traded. The price did not
  move, so Tailtest fills it at the last close with zero volume. Without that, a 140-bar average on a dying pool
  spans 140 trades instead of 140 hours, and a dead pool's year looks like a few weeks.
- **Paced and resumable.** Calls are 0.15 s apart with a paid key and 2.1 s on the free ones, a "too many" is
  waited out, and a download is stored page by page so a stop keeps what arrived.
- **Three ways in.** A paid key (`pro-api.coingecko.com`, the whole history), the free Demo key, or no key at all
  (the public onchain API, the past 180 days). The key lives in the app's data folder; only its last four
  characters are ever shown.
- **Attribution.** "Data by CoinGecko", linked to coingecko.com, is on the chart of every Solana pool and perp and in
  Add data whenever a Solana venue is picked.

## How Solana is used

- **Every Solana DEX market is a Solana pool**: Raydium (AMM, CLMM, CPMM), Orca, Meteora (DLMM, DAMM), PumpSwap and
  the rest CoinGecko indexes on network `solana`. The pool's on-chain address is part of the market's name
  (`WIF-SOL-EP2ib6dYdEeqD8MfE2ezHCxX3kP3K2eLKkirfPm5eyMx`), so a test says exactly which pool it ran on.
- **The candles are the pool's on-chain swaps**, aggregated by CoinGecko.
- **The tester treats a pool as what it is on Solana: a spot AMM.** Long only, 1x, the pool fee and slippage on
  both sides, and you can only sell what the pool will take.
- **Solana perps.** Pacifica and Phoenix are order-book perpetual exchanges on Solana. The market list is
  CoinGecko's; CoinGecko keeps no derivatives history, so the candles and hourly funding come from each venue's
  public API. A perp test is long and short, with leverage, the venue's taker fee and its funding. On 13 Dec 2026
  Drift, Flash Trade and Mango were listed with no live tickers, and GMX on Solana has no public candle API.

## Architecture

### The system

One desktop process holds the window and the host. Bots never run inside it: each test is its own Python process.
The maths exists once, in a Rust crate with no I/O, and everything else calls it.

```mermaid
flowchart LR
  subgraph app["Tailtest.app"]
    direction TB
    ui["Screens<br/>React 19 + TypeScript"]
    shell["Tauri 2 shell<br/>one command: rpc"]
    host["tailtest-host<br/>dispatch(area.verb, json)"]
    ui --> shell --> host
  end

  subgraph engine["The maths, no I/O"]
    core["tailtest-core<br/>indicators, rules, bar engine"]
  end

  subgraph bots["One process per test"]
    worker["python -m tailtest.worker"]
    lib["tailtest library<br/>Bot, Param, 140 indicators"]
    ext["tailtest._core<br/>PyO3"]
    worker --> lib --> ext
  end

  host -->|"JSON lines"| worker
  ext --> core
  host --> core
  host --> data["tailtest-data<br/>venue clients, the store"]
  host --> live["tailtest-live<br/>live books, recordings"]
  host --> fill["tailtest-fill<br/>true fill"]
  fill --> monte["Monte<br/>order book simulator"]

  data -->|"HTTPS"| cg[("CoinGecko API<br/>Solana pools, candles,<br/>megafilter, perp tickers")]
  data -->|"HTTPS"| perps[("Pacifica, Phoenix<br/>candles, funding")]
  data -->|"HTTPS"| cex[("Lighter, Hyperliquid,<br/>Binance, OKX")]
  live -->|"WebSocket"| cex
  data --> disk[("Data folder<br/>bars, funding, tests")]
```

### A Solana pool, from search to candles

```mermaid
sequenceDiagram
  participant U as You
  participant H as Host
  participant CG as CoinGecko API
  participant S as Store on disk
  U->>H: search "LIBRA"
  H->>CG: /onchain/search/pools?network=solana
  CG-->>H: pools, dead ones included
  U->>H: download LIBRA/SOL, 1h, everything
  H->>CG: /onchain/networks/solana/pools/{address}
  CG-->>H: created at, liquidity today
  loop back to the pool's first day, 1,000 bars a call
    H->>CG: /ohlcv/hour?before_timestamp=...
    CG-->>H: candles, price and volume in USD
    H->>H: fill quiet hours with flat bars, volume into coins
    H->>S: write the page, so a stop keeps what arrived
  end
```

### Long tail: one strategy on every pool of a day

```mermaid
flowchart TB
  A["CoinGecko megafilter<br/>every Solana pool created that UTC day"] --> B["Candles of each pool<br/>from birth to day one + holding time<br/>8 at a time, kept on disk"]
  B --> C{"Traded $10k+<br/>in its first 24 h?"}
  C -->|no| Q["skipped: quiet"]
  C -->|yes| D["Busy on day one<br/>what a trader could list the next morning"]
  D --> E["Clean the bars<br/>an hour under $100 stands flat at the last close"]
  E --> F{"Traded at all<br/>from hour 24?"}
  F -->|no| N["never traded again<br/>counted apart, not bought"]
  F -->|yes| G["Buy at the first real hour from hour 24<br/>hold, or run your Python bot"]
  G --> H["Sell at the end, no more than<br/>the pool traded in its last 24 h"]
  H --> I["Split by liquidity today<br/>alive at $10k+, else dead"]
  I --> J["Survivors only"]
  I --> K["Whole day"]
```

Whether a pool survived is used only for the split, never to decide whether it is bought. The code and its tests
are in `crates/host/src/cmd/tail.rs`.

### How a test runs

```mermaid
sequenceDiagram
  participant S as Screen
  participant H as Host (Rust)
  participant W as Worker (Python process)
  participant C as tailtest._core (Rust, in the worker)
  S->>H: rpc test.run {file, market, params}
  H->>H: read bars and funding from the store, write the market as a .tfd file
  H->>W: {"cmd": "test", file, data, params, cap, fee, lev, funding}
  W->>C: Session.load(data), configure
  loop every closed bar
    C->>W: bot.on_bar(bar)
    W->>C: indicator reads, buy / sell / close
  end
  C-->>W: trades, balance line, statistics
  W-->>H: {ok, result} or {ok: false, error: {type, message, line}}
  H-->>S: the whole range, the tuned stretch, the unseen days, the four checks
```

- **A bot never runs inside the app.** A process that hangs or dies is killed and replaced; the app waits with a
  limit (30 s for a click, longer for a job).
- **A mistake in a bot is an answer, not a crash**: the editor shows "Line 18" and a sentence.
- **A bot only sees closed bars.** No test trades the bar that is still forming.
- **A test is three runs** of the same bot: the whole range, the stretch you tuned on, and the last days kept
  unseen (100 by default).

### The parts

| Part | What it owns |
| --- | --- |
| `crates/core` | Rolling maths, the indicator registry, rules and votes, the bar engine and its statistics, the file formats. No I/O, no clock, no threads: the same input always gives the same output |
| `crates/py` | `tailtest._core`, the compiled half of the Python library (PyO3, abi3, Python 3.10+): one market's bars, the engine, every indicator with the code the chart draws |
| `python/tailtest` | The public library: `Bot`, `Param`, `Indicator`, every indicator by name, the worker, the command line, and its own description (`tailtest.docs()`) |
| `crates/data` | One client per venue (CoinGecko Solana pools, Pacifica, Phoenix, Lighter, Hyperliquid, Binance, OKX), the store on disk, downloads page by page, gaps |
| `crates/host` | Everything the window can ask, behind `dispatch(cmd, json)`: one file per area in `src/cmd/` (`tail.rs` is Long tail), the pool of Python workers, long jobs, the bell |
| `crates/live`, `crates/fill` | Live order books over public WebSockets and their recordings; true fill, which replays a test's orders on a recording through Monte |
| `crates/dev` | The host over HTTP on `127.0.0.1`, so every screen can be opened in a browser. Never shipped |
| `app/` | The screens (React 19, TypeScript, Vite, CodeMirror, a canvas chart of its own) in a Tauri 2 shell |
| `bots/` | The starter bots, compiled into the host |

### Rules the code keeps

- **One implementation of every formula**, in `tailtest-core`. The chart, the tester, the Python library and paper
  bots all call it. **The UI never computes a figure.**
- **Nothing a bot reads at a bar may change when later bars arrive.** An indicator that redraws its past is
  refused to bots.
- **The bar engine's contract** (`crates/core/src/engine.rs`): an order decided when bar `i - 1` closes fills at the
  open of bar `i`; the fee is paid at entry and exit; inside a bar a stop is checked before a take; a position still
  open at the end closes at the last close; on a spot market a sell closes the long and opens nothing.
- **Nothing asks for an account**, and requests carry nothing about the user.

## The numbers: what a test assumes

The track asks whether the numbers are right and the risk visible. Each of these is shown on the screen:

| Assumption | Where it is held |
| --- | --- |
| **Spot, long only, 1x** on a pool. A short closes the long (reason `Sell`) | `engine.rs`, test `a_spot_market_never_shorts` |
| **Costs on both sides: 0.30% pool fee + 0.30% slippage**, editable | Report, "Pool fee + slippage" and "Where the money went" |
| **Slippage from the pool's depth today.** Buying X dollars against Q dollars on the other side of a constant-product pool pays about X / Q more (Q = half the liquidity CoinGecko reports). $10,000 in the $3.2M WIF / SOL pool: 0.62%. In a $50k meme pool: 40% | Report, under the cost field, with a button that applies it |
| **A dust swap does not set the price.** An hour under $100 traded stands flat | Long tail; on 1 Sep one pool "rose 7,500,000x" on a single $15 swap. Test `a_dust_swap_does_not_set_the_price` |
| **You cannot sell more than the pool traded** in its last 24 hours; the rest counts as nothing | Long tail, "could not be sold". Test `the_exit_is_no_bigger_than_the_last_day_traded` |
| **Dead pools are in.** Their candles end flat at the last price | Search, Long tail |
| **Funding is zero** on a pool, and shown as zero | Report |
| **No profit is promised.** Most starter bots lose after costs on memecoin pools, and their cards say so | Bots, Report "Can you trust it" |

## Quick start

**The app:** [download the .dmg](https://github.com/tuantqse90/tailtest/releases/tag/v0.1.0) (Apple silicon, Python
inside). It is not signed with an Apple Developer ID, so right-click it and choose **Open** the first time.

**From source** (macOS or Linux, Rust 1.85+, [uv](https://docs.astral.sh/uv/), [Bun](https://bun.sh), Node):

```bash
git clone https://github.com/tuantqse90/tailtest && cd tailtest
cp .env.example .env                  # your CoinGecko key, optional

# the Python library that runs the bots
uv venv .venv --python 3.13 && VIRTUAL_ENV=$PWD/.venv uvx maturin develop --release
node golden/export.mjs                # reference figures the tests compare against

# the host over HTTP, and the screens in a browser
cargo run -p tailtest-dev -- --root "$PWD/target/dev-root" --python "$PWD/.venv/bin/python" --port 4710
cd app && bun install && bun run dev  # open http://127.0.0.1:5310
```

Then **Data → Add data → Solana DEX**, type `WIF`, `BONK` or `LIBRA` (or paste a pool address), pick a timeframe,
**Download**, and **Test a bot here**. Or open **Long tail** and press **Run** on another day.

The desktop window: `cd app && bun run tauri dev`. The library without the app:

```bash
.venv/bin/python -m tailtest test bots/ma_cross.py --data crates/host/assets/sample_sol_lighter_1h.tfd
.venv/bin/python -m tailtest docs     # the whole library as one Markdown page
```

**The key.** Paste it in **Account → Settings → CoinGecko API key**, or set `COINGECKO_API_KEY` (and
`COINGECKO_PLAN=pro` or `demo`) in `.env`. Long tail on a new day needs a paid key (the megafilter); everything
else works without one. Never commit `.env`: it is in `.gitignore`.

A release build: `sh scripts/bundle_python.sh`, then `cd app && bunx tauri build --bundles app --config
src-tauri/tauri.bundle.conf.json`, then `sh scripts/make_dmg.sh`.

## Tests

148 Rust tests pass on 13 Dec 2026, plus the Python library's own suite; 17 more run by hand against the live APIs.

```bash
node golden/export.mjs
cargo test -p tailtest-core -p tailtest-data -p tailtest-fill -p tailtest-live -p tailtest-host
.venv/bin/python python/tests/test_golden.py && .venv/bin/python python/tests/test_api.py
cargo test -p tailtest-data --test live -- --ignored      # against the real CoinGecko, Pacifica and Phoenix APIs
```

| What | Where | What it holds |
| --- | --- | --- |
| Golden figures | `crates/core` | Every indicator and the engine equal a reference implementation to 1e-9. MaCross on the bundled sample: +$5,066.73 in 118 trades |
| No future | `crates/core/tests/no_future.rs` | Every indicator a bot may call gives the same values on the whole data and on its first bars only |
| Spot | `crates/core/src/engine.rs` | A spot market never shorts |
| Long tail | `crates/host/src/cmd/tail.rs` | Dust hours stand flat, the exit is capped by the last 24 h traded, the sums of a group |
| Starters | `crates/host/tests/starters.rs` | Every starter bot runs on the sample without a mistake and trades |
| Paper | `crates/host/tests/paper.rs` | Pause, Resume and Close by hand, replayed, equal a plain test |
| Live APIs | `crates/data/tests/live.rs` | Search, pools, candles and funding from CoinGecko, Pacifica and Phoenix, run by hand |
| The library | `python/tests` | The Python library against the reference, and every example in its own docs runs |

## Built during the hackathon

Tailtest started from Truefill, a perp strategy tester built from 11 Dec 2026 inside the hackathon window (the
app, the Python library, the bar engine). For Long Tail it became Tailtest, and the Solana lane was added on
13 Dec:

- **The Solana DEX venue on the CoinGecko API**: pools, search with dead pools, candles back to the first day, flat
  bars for quiet hours, three ways in (`crates/data/src/coingecko.rs`).
- **Spot mode in the engine**: long only, 1x, a short closes the long.
- **Costs that match a pool**: pool fee + slippage on the Report, and the slippage this pool's depth implies today.
- **The Long tail screen**: every pool born on a day, survivors against the whole day (`crates/host/src/cmd/tail.rs`,
  `app/src/screens/tail`).
- **Solana perps**: Pacifica and Phoenix, the market list from CoinGecko's derivatives data
  (`crates/data/src/solperps.rs`).
- **The CoinGecko key in Settings**, "Data by CoinGecko" on every Solana screen, live tests against the real APIs,
  and the website.

## Repository layout

```
crates/core   the maths: series, indicators, rules, the bar engine, file formats (no I/O)
crates/py     the compiled core of the Python library
python/       the Python library `tailtest`: Bot, Param, every indicator, the worker, the command line
crates/data   venue clients (CoinGecko, Pacifica, Phoenix, Lighter, Hyperliquid, Binance, OKX) and the store
crates/host   everything the window can ask, behind one function; Long tail is src/cmd/tail.rs
crates/live   public WebSockets and order book recordings
crates/fill   true fill through Monte
crates/dev    the host over HTTP for development
app/          the window: React + TypeScript in a Tauri 2 shell
bots/         the starter bots
golden/       the reference maths the tests compare against
scripts/      bundling Python, making the disk image
site/         the website, tailtest.nerfdev.com
docs/img/     the pictures of this page
```

## Network and privacy

- Solana data comes from the CoinGecko API (`pro-api.coingecko.com` with a key, `api.geckoterminal.com` without).
  The key is sent to CoinGecko only.
- Perp data comes from the venues' **public** endpoints (Pacifica, Phoenix, Lighter, Hyperliquid, Binance, OKX),
  plus an archive of old Hyperliquid candles (`api.getchord.xyz/v1/hl/candles`, no key). Nothing else.
- No account, no telemetry. Bots, tests and data stay in one folder
  (`~/Library/Application Support/xyz.tailtest.app`), and "Export everything" hands them to you as one zip.

## Status and limits

- **No live trading.** v0.1 is the tester and paper trading; no code path signs or sends an order.
- **Slippage is estimated from today's depth.** CoinGecko gives a pool's liquidity now, not as it was then.
- **macOS only so far**, and the build is unsigned.
- True fill (order book replay) works on venues with an order book and a recording; it does not apply to AMM pools.

## Licence

Apache 2.0, the whole repository: see [`LICENSE`](LICENSE). True fill uses
[Monte](https://github.com/monad-xyz/monte) (Apache 2.0) as an unmodified library; Tailtest is not affiliated with
its authors. Market data by [CoinGecko](https://www.coingecko.com). The logos in `app/public/coins/` belong to
their owners and only name a market.
