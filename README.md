# Tailtest

**A strategy tester for the long tail of Solana: test a trading bot on real DEX pool history, dead pools included,
with the pool fee and slippage charged on every trade.**

Built for [Long Tail](https://superteam.fun/earn/hackathon/long-tail), the CoinGecko API x Superteam hackathon on
Solana, Trading & Financial Markets track.

**[tailtest.nerfdev.com](https://tailtest.nerfdev.com)** · **[Watch the demo (2 min 53 s)](https://github.com/tuantqse90/tailtest/releases/download/v0.1.0/Tailtest-demo.mp4)** ·
**[Download for macOS (Apple silicon, Python inside)](https://github.com/tuantqse90/tailtest/releases/tag/v0.1.0)**:
not signed with an Apple Developer ID, so right-click the app and choose Open the first time.

![The Chart on the WIF / SOL pool on Raydium, candles from the CoinGecko API](docs/img/solana-chart.jpg)

Most backtests of Solana tokens are run on the tokens that are still alive. That is survivorship bias: the
thousands of pools that pumped and died are not in the data, so a rule that "buys the breakout" looks better than
it ever was. CoinGecko keeps those pools. Tailtest lets you search any Solana pool by name, token or address,
including the ones that stopped trading, download its candles, and run a Python bot on them as a spot trade: long
only, 1x, pool fee and slippage paid on both sides. The result is not meant to look good. It is meant to be right.

## Long tail: every pool born on one day

![Long tail: buy and hold on the Solana pools born on 1 Sep 2026](docs/img/longtail.jpg)

The **Long tail** screen asks CoinGecko for every Solana pool created on one day, the dead ones included, and
tests one strategy on all of them. Then it splits the result in two: the pools that are still alive today, which
is all a backtest on today's tokens can see, and the whole day.

On **1 September 2026** (run on 13 Dec 2026, buy and hold, $1,000 a pool, held 30 days):

- **1,971** Solana pools were created that day. **1,224** traded $10,000 or more in their first 24 hours.
- **1,170 of those 1,224 never traded again** after their first day. There was nothing to buy at hour 24.
- Of the **54** that could be bought, the **8 alive today returned +116.7%**. **All 54 returned -57.5%**
  (median pool -97.5%, 31 of 54 lost 90% or more, $27,136 could not be sold at the end).

A test on the survivors is wrong by 174 points. That gap is what the screen is for.

How it stays honest (`crates/host/src/cmd/tail.rs`, each rule has a test):

- **Picked with what was known then.** A pool is in if it traded the chosen amount in its first 24 hours, which a
  trader could see the next morning. Whether it is alive today is used only to split the result, never to pick.
- **A dust swap does not set the price.** An hour with less than $100 traded stands flat at the last close. On
  that day one pool "went up 7,500,000 times" on a single $15 swap; that is not a price anyone could sell at.
- **You cannot sell more than the pool traded.** At the end of the holding time no more is sold than the pool
  traded in its last 24 hours; the rest counts as nothing. The same applies to a bot's position still open at the
  end. A rugged pool is a loss, not a frozen price.
- **The buy is a real trade.** The position opens at the close of the first hour from hour 24 with $100+ traded.
- The pool fee and slippage (0.30% + 0.30%, editable) are paid on both sides; long only, 1x.

![Every pool of the day, best to worst, alive in blue and dead in grey](docs/img/longtail-pools.jpg)

Pick a day (at least the holding time ago), a strategy (buy and hold, or any of your Python bots), the volume of
day one and the holding time, then **Run**. Candles are kept on disk, so a second strategy on the same day runs
in seconds. The app ships with the run above, so the screen opens on real figures before you add a key. Finding
the pools of a day uses CoinGecko's megafilter, which needs a paid key (see below).

## Contents

- [Long tail: every pool born on one day](#long-tail-every-pool-born-on-one-day)
- [Try it in five minutes](#try-it-in-five-minutes)
- [How CoinGecko API is used](#how-coingecko-api-is-used)
- [How Solana is used](#how-solana-is-used)
- [The numbers: what a test assumes](#the-numbers-what-a-test-assumes)
- [Built during the hackathon](#built-during-the-hackathon)
- [What it does](#what-it-does)
- [Screens](#screens)
- [A bot](#a-bot)
- [Built on Monte](#built-on-monte)
- [Architecture](#architecture)
- [Tests](#tests)
- [Build and run](#build-and-run)
- [Repository layout](#repository-layout)
- [Network and privacy](#network-and-privacy)
- [Status and limits](#status-and-limits)
- [Licence](#licence)

| | |
| --- | --- |
| ![Search](docs/img/solana-search.jpg) | ![Report](docs/img/solana-report.jpg) |
| Add data: every Solana pool CoinGecko knows, here the LIBRA pools of February 2025, most of them dead | The Report: MaCross on the LIBRA / SOL pool, 653 days, long only, 0.6% a side in costs |

![37 starter bots run on one year of the WIF / SOL pool](docs/img/solana-bots.jpg)

## Try it in five minutes

Needs macOS or Linux, Rust 1.85 or later, [uv](https://docs.astral.sh/uv/), [Bun](https://bun.sh) and Node.

```
git clone https://github.com/tuantqse90/tailtest && cd tailtest
cp .env.example .env                  # then put your CoinGecko API key in it (optional, see below)

# the Python library that runs the bots
uv venv .venv --python 3.13 && VIRTUAL_ENV=$PWD/.venv uvx maturin develop --release
node golden/export.mjs                # reference figures the tests compare against

# the app in a browser: the host over HTTP, and the screens
cargo run -p tailtest-dev -- --root "$PWD/target/dev-root" --python "$PWD/.venv/bin/python" --port 4710
cd app && bun install && bun run dev  # open http://127.0.0.1:5310
```

Then: **Data → Add data → Solana DEX**, type a token (`WIF`, `BONK`, `LIBRA`) or paste a pool address, pick a
pool, a timeframe and how far back, **Download**. **Open the chart**, then **Test a bot here**: the 37 starter bots
run on that pool and the Report opens on the one you pick. The desktop window is `cd app && bun run tauri dev`.

**The key.** Paste it in **Account → Settings → CoinGecko API key** (kept in `.env` in the app's data folder, only
its last four characters are ever shown), or set `COINGECKO_API_KEY` in the environment, or in `.env` in the folder
the app was started in. `COINGECKO_PLAN=pro` (the default for a key) uses
`pro-api.coingecko.com` with the whole history of a pool; `COINGECKO_PLAN=demo` uses the free Demo key. With no key
the app still works on CoinGecko's public onchain API, slower, and only for the past 180 days. Never commit `.env`:
it is in `.gitignore`.

## How CoinGecko API is used

CoinGecko is the only source of the Solana data, and every Solana figure in the app comes from it
(`crates/data/src/coingecko.rs`):

| Endpoint | What the app does with it |
| --- | --- |
| `GET /onchain/networks/solana/pools?sort=h24_volume_usd_desc` | The Solana DEX market list: 10 pages of the busiest pools, one pool per pair, at least $50k of liquidity |
| `GET /onchain/search/pools?network=solana&query=` | The search box of Add data: a token name, a pair, a token address or a pool address, dead pools included |
| `GET /onchain/networks/solana/pools/{address}` | When a pool was created, so a download starts at its first trade |
| `GET /onchain/networks/solana/pools/{address}/ohlcv/{minute,hour,day}` | The candles: 1m, 5m, 15m, 1h, 4h, 1d, paged backward with `before_timestamp`, 1000 a call, back to the pool's first day |
| `GET /onchain/pools/megafilter?networks=solana&pool_created_hour_min=&pool_created_hour_max=&sort=pool_created_at_desc` | Long tail: every Solana pool created on one day, dead ones included, about 2,000 a day (paid key) |
| `GET /derivatives/exchanges/{pacifica,phoenix}?include_tickers=unexpired` | The market list of the two Solana perp venues: every perpetual with its price, 24 h change, funding now, open interest and volume in USD |

- Price is in USD, volume is turned from USD into coins at the close (every venue in the app stores coins).
- An hour in which nobody traded has no candle at CoinGecko. The pool's price did not move in that hour, so the
  app fills it with a flat bar at the last close and zero volume. Without that, a 140-bar average on a quiet pool
  would span 140 trades instead of 140 hours, and a dying pool's year would look like a few weeks.
- Calls are paced (0.15 s apart with a paid key, 2.1 s on the free ones), a "too many" is waited out, and a
  download is stored page by page so a stop keeps what arrived.
- **Solana perps.** CoinGecko lists the perp DEXes it tracks (`/derivatives/exchanges/list`). On 13 Dec 2026 the
  Solana ones with live tickers were Pacifica (80 perpetuals) and Phoenix (117, US stocks among them); Drift, Flash
  Trade and Mango are listed with no tickers, and GMX on Solana has no public candle API. CoinGecko keeps no history
  of derivatives, so for these two the market list is CoinGecko's and the candles and past funding come from each
  venue's own public API (`crates/data/src/solperps.rs`).
- **Attribution.** "Data by CoinGecko", linked to coingecko.com, is shown on the chart of every Solana pool and Solana
  perp, and in Add data whenever Solana DEX, Pacifica or Phoenix is picked, following CoinGecko's attribution guide.

## How Solana is used

Every market of the Solana DEX venue is a Solana pool: Raydium (AMM, CLMM, CPMM), Orca, Meteora (DLMM, DAMM),
Pump.fun's PumpSwap and the rest CoinGecko indexes on network `solana`. The pool's on-chain address is part of the
market's name in the app (`WIF-SOL-EP2ib6dYdEeqD8MfE2ezHCxX3kP3K2eLKkirfPm5eyMx`), so a test always says exactly
which pool it ran on, and a pool can be found by pasting its address. The candles are the pool's on-chain swaps,
aggregated by CoinGecko. The tester treats a pool as what it is on Solana: a spot AMM, where you can only sell what
you hold.

The two perp venues are Solana programs too: Pacifica and Phoenix are order-book perpetual exchanges on Solana.
A test there is a perp test (long and short, leverage, the venue's taker fee) and pays the venue's hourly funding,
filed one minute before the hour that charged it, as on every perp venue in the app.

## The numbers: what a test assumes

The track asks whether the numbers are right and the risk visible. These are the rules a Solana pool test keeps,
and each one is shown on the screen:

- **Spot, long only, 1x.** A pool has no short and no leverage. A bot that asks to go short closes its long (the
  trade's reason reads `Sell`) and opens nothing; leverage is 1x whatever the setting says. The engine holds it
  (`crates/core/src/engine.rs`, test `a_spot_market_never_shorts`).
- **Costs on both sides: 0.30% pool fee + 0.30% slippage, assumed.** The Report shows the figure as "Pool fee +
  slippage" next to the result and it can be changed there; "Where the money went" shows what the costs took. The
  pool fee depends on the pool (0.25% on Raydium AMM, 0.01% to 1% on CLMM pools) and the slippage on your size against
  the pool's depth, which CoinGecko gives today but not as it was then. Under the field the Report reads the pool
  from CoinGecko (`GET /onchain/networks/solana/pools/{address}`) and says what a trade of the deposit costs at
  today's depth in a constant-product pool (buying X dollars against Q dollars on the other side pays X / Q more,
  Q = half the liquidity), with a button that puts the pool fee plus that figure in the field. A $10,000 trade in
  the WIF / SOL Raydium pool ($3.2M) moves the price about 0.62%; in a $50,000 meme pool it is 40%.
- **Dead pools are in.** A pool that stopped trading is searched and tested like any other; its candles end flat at
  the last price, which is what it would have paid. A starter bot's result on a pool includes the death.
- **No profit is promised.** Every starter is a textbook rule and most lose after costs on memecoin pools. The card
  says so. "Can you trust it" asks four questions of every result: profit on the days kept unseen while tuning,
  better than holding the token, enough trades, and true fill (order-book check, not available on AMM pools).
- **Funding is zero** on a pool, and shown as zero.
- **Only closed bars are history.** No test trades the bar that is still forming.

## Built during the hackathon

Tailtest started from Truefill, a strategy tester for perpetuals built from 11 Dec 2026 in the hackathon window
(the app, the Python library, the bar engine, true fill on Lighter, Hyperliquid, Binance and OKX). For Long Tail it
became Tailtest, and the Solana lane was added on 13 Dec:

- `crates/data/src/coingecko.rs`: the Solana DEX venue on the CoinGecko API (pools, search, candles, flat bars for
  quiet hours, the three ways in: pro key, demo key, public).
- Spot mode in the engine: long only, 1x, a short closes the long.
- Pool fee + slippage as the cost of a Solana test, shown and editable on the Report.
- Search any Solana pool from Add data, dead pools included; the pool's DEX on each tile.
- "Data by CoinGecko" on the chart and in Add data.
- A live test against the real API (`cargo test -p tailtest-data --test live solana -- --ignored`).
- The Long tail screen (`crates/host/src/cmd/tail.rs`, `app/src/screens/tail`): every pool born on a day, one
  strategy on all of them, survivors against the whole day, with the dust and exit rules above.
- The CoinGecko key in Settings.
- `crates/data/src/solperps.rs`: Pacifica and Phoenix, the Solana perp DEXes CoinGecko tracks, with the market list
  from CoinGecko's derivatives tickers and the candles and hourly funding from each venue (live tests `pacifica`,
  `phoenix`).

## What it does

1. **Write.** A bot is one short Python file: a class with `on_bar`, and numbers you can drag (`Param`). The editor
   suggests the whole library as you type, and a mistake is shown as a line number and a sentence.
2. **Test.** The bot runs on the candles and funding you hold, after fees. The Report keeps the last days unseen
   while you tune, and asks four questions of every result: profit on the unseen days, better than holding the
   coin, enough trades, and how much is kept at true fill.
3. **Check.** True fill takes the same orders and fills them again on a recording of the venue's order book: the
   price the candle gave against the price the book would have paid, trade by trade, and where the difference went.
4. **Paper.** The same bot run forward, one closed bar at a time, on live prices with paper money.

| | |
| --- | --- |
| ![Code](docs/img/code.jpg) | ![Report](docs/img/report.jpg) |
| A bot and the test of that very code, side by side: MaCross on the WIF / SOL pool | The Report: net after the pool fee and slippage, the four checks, days kept unseen, the pool's depth from CoinGecko |

## Screens

| Screen | What it does |
| --- | --- |
| Chart | Candles of any held market, six timeframes, the venue's live order book beside it, indicators and a bot's trades on the chart |
| Indicators | 140 in groups (averages, trend, momentum, volatility, volume, levels, perps, order book), MetaTrader 5's set of 38 among them, and your own in Python |
| Combine | Rules that must agree, 12 ready-made sets, 136 pairs ranked on your data, a vote of every indicator, indicators stacked on indicators, and "Make it a bot" |
| Bots | Your bot files, 37 starter strategies with their real result on the market you pick, a code editor that suggests the whole library |
| Report | Net profit after fees and funding, every trade, where the money went, the four checks, days kept unseen |
| Replay | The test again, bar by bar, at 1x to 40x |
| Optimise | Two numbers of a bot tried against each other, every pair of values, as a map of the searched and the unseen days |
| Compare | Two saved tests side by side |
| True fill | The test's orders on the recorded order book: candle price against true price, per trade and in total |
| Paper | The same bot run forward on live prices with paper money: pause it, close its position by hand |
| Data | What is on your disk, downloads, gaps, CSV import, order book recordings |
| Docs | The library's own description, and one page to hand to an AI assistant ("Copy for AI") |

## A bot

```python
from tailtest import Bot, Param, ema, cross_up, cross_down

class MaCross(Bot):
    fast = Param(15, 5, 60)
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
            self.sell(self.cash, stop=self.stop, take=self.take)
```

On the SOL sample the app ships with (Lighter, 1h, 389 days) this bot makes +$5,066.73 in 118 trades after fees and
funding. Most of the 37 starters lose, and their cards say so.

The library also works without the app:

```
python -m tailtest test bots/ma_cross.py --data crates/host/assets/sample_sol_lighter_1h.tfd
python -m tailtest docs          # the whole library as one Markdown page
```

## Built on Monte

Monte is an open-source Rust and Python framework for recording market data and running queue-accurate order book
simulations (Apache 2.0, `github.com/monad-xyz/monte`). Tailtest puts a desktop window on top of it for people who
write bots on candles:

- **True fill is Monte's order book simulator.** A bar test says when a bot placed its orders. Tailtest replays the
  recorded order book of those seconds through Monte's `OrderBookExchangeSimulator` (queue position, latency to the
  venue) and shows what each order would really have paid. Every true fill price comes out of Monte; Tailtest
  prices nothing itself.
- Monte is used as a library, unmodified, pinned at one commit in `crates/fill/Cargo.toml` (`monte-simulator`,
  `monte-core`, `monte-engine`, `monte-execution`, `monte-feed`). One file drives it: `crates/fill/src/sim.rs`.
- What Tailtest adds around it: candles and funding from seven venues kept on your disk, a bar engine with stops, takes,
  fees, funding and leverage, 140 indicators, bots as plain Python files, the tester's screens, paper trading, and the
  recorder that turns a venue's public stream into the recording Monte replays.

Tailtest is an independent project. It is not affiliated with Monte's authors or endorsed by them, and the name
Monte is used here only to say where the simulator comes from.

## Architecture

### The shape

One desktop process holds the window and the host. Bots never run inside it: each run is its own Python process.
The maths exists once, in a Rust crate with no I/O, and everything else calls it.

```mermaid
flowchart TB
  subgraph app["Tailtest.app (one process)"]
    ui["Screens<br/>React + TypeScript in a WebView"]
    shell["Tauri 2 shell<br/>one command: rpc"]
    host["tailtest-host<br/>dispatch(cmd, json)"]
    ui -->|"rpc('area.verb', args)"| shell --> host
  end

  host --> data["tailtest-data<br/>venue clients, the store, gaps"]
  host --> live["tailtest-live<br/>WebSocket feeds, recordings"]
  host --> fill["tailtest-fill<br/>true fill"]
  host -->|"JSON lines, one process per run"| worker["python -m tailtest.worker"]

  worker --> lib["tailtest (Python)<br/>Bot, Param, indicators, rules"]
  lib --> py["tailtest._core<br/>PyO3 extension"]
  py --> core["tailtest-core<br/>series, indicators, rules, the bar engine"]

  host --> core
  live --> fill
  fill --> monte["Monte<br/>order book simulator"]

  data -->|"HTTPS"| cg[("CoinGecko API<br/>Solana pools, perp tickers")]
  data -->|"HTTPS, public data"| venues[("Pacifica, Phoenix, Lighter,<br/>Hyperliquid, Binance, OKX")]
  live -->|"WebSocket, public data"| venues
  host --> disk[("The app's data folder")]
  data --> disk
  live --> disk
```

Every crate also uses `tailtest-core` directly (the table below says who uses what); the drawing leaves those
arrows out to stay readable.

During development the same host is also served over HTTP on `127.0.0.1` by `tailtest-dev`, so every screen can be
opened and clicked in a browser. A screen that works through that bridge works in the app, because both call
`dispatch` and nothing else. The bridge is never shipped.

### The parts

| Part | What it owns | Uses |
| --- | --- | --- |
| `crates/core` (`tailtest-core`) | Rolling maths over series, the indicator registry and what each draws, the nine order book indicators, rules and votes, the bar engine and its statistics, the dataset and recording formats as bytes. No I/O, no clock, no threads: the same input always gives the same output | serde |
| `crates/py` (`tailtest._core`) | The compiled half of the Python library: holds one market's bars, runs a bot over them with the core's engine, computes every indicator with the code the chart draws. PyO3, abi3, Python 3.10 and later | core |
| `python/tailtest` | The public library: `Bot`, `Param`, `Indicator`, every indicator by name, rule helpers, the worker, the command line, and the library's description of itself (`tailtest.api()`, `tailtest.docs()`) | `_core` |
| `crates/data` (`tailtest-data`) | One client per venue, the store on disk, downloads page by page, gaps, the archive of old Hyperliquid candles, OKX's daily order book files | core |
| `crates/live` (`tailtest-live`) | One market's order book and trades over the venue's public WebSocket, and recordings of them | core, fill |
| `crates/fill` (`tailtest-fill`) | True fill: a test's orders priced on a recording, where the difference went, what a recording holds and its picture, venue messages into events | core, Monte |
| `crates/host` (`tailtest-host`) | Everything the window can ask, behind `dispatch(cmd, json)`: one file per area in `src/cmd/`, the pool of Python workers, long jobs, the bell | core, data, live, fill |
| `crates/dev` (`tailtest-dev`) | The host over HTTP on `127.0.0.1`. A developer tool | host |
| `app/src` | The screens: React 19, TypeScript, Vite, CodeMirror for the editor, a canvas chart of its own (`chart/draw.ts`) | the host, through `rpc` |
| `app/src-tauri` | The Tauri 2 shell: the window, the tray, the `rpc` command, finding the Python that ships inside the app | host |
| `bots/` | The 37 starter bots New bot offers, in six groups, and the blank file. Compiled into the host | the Python library |
| `golden/` | The design kit's reference maths in JavaScript. Only an oracle for the tests | |

### One call, end to end

A screen never computes a figure. It asks, and draws the answer:

```ts
const report = await rpc('test.run', { file: 'ma_cross.py', market: { venue: 'lighter', symbol: 'SOL', tf: '1h' } });
```

- In the app `rpc` is a Tauri command; in a browser it is `POST /rpc` to the bridge. Both end in
  `tailtest_host::dispatch(&host, "area.verb", args)`.
- The answer is always `{"ok": true, "result": …}` or `{"ok": false, "error": {code, message, detail}}`. `code` is
  for the screen to branch on, `message` is a sentence for the person.
- The areas: `app`, `settings`, `job`, `notify`, `market`, `ind`, `combine`, `bots`, `test`, `fill`, `live`, `paper`,
  `account`.
- Work that takes longer than a click (a download, an optimise run, a long test, a true fill check) is a **job**:
  the command answers with a job id, the screen asks `job.get` until it ends, and `job.cancel` stops it.
- What changes on its own (a paper bot traded, a recording lost its venue) becomes a line in the bell
  (`notify.list`), and the window follows the host's events with `app.events`.

### How a test runs

```mermaid
sequenceDiagram
  participant S as Screen
  participant H as Host (Rust)
  participant W as Worker (Python process)
  participant C as tailtest._core (Rust, in the worker)
  S->>H: rpc test.run {file, market, params}
  H->>H: read bars and funding from the store, write the market as a .tfd file
  H->>W: {"cmd": "test", file, data, params, i0, i1, cap, fee, lev, funding}
  W->>C: Session.load(data), configure
  loop every closed bar
    C->>W: bot.on_bar(bar)
    W->>C: indicator reads, buy / sell / close
  end
  C-->>W: trades, balance line, statistics
  W-->>H: {ok, result, printed} or {ok: false, error: {type, message, line}}
  H-->>S: the whole range, the searched stretch, the unseen days, and the figures around them
```

- **A bot never runs inside the app.** One Python process per run (`python -m tailtest.worker`, JSON lines on stdin
  and stdout). A process that hangs or dies is killed and replaced; the app only ever waits with a limit (30 seconds
  for a run from a click, longer for a job).
- **A mistake in a bot is an answer, not a failure**: `{error: {type, message, line}}`, which the editor shows as
  "Line 18" and a sentence.
- **A bot only ever sees closed bars.** The session keeps a cursor at the bar about to open; a series reads up to the
  bar before it.
- **A test is three runs** of the same bot: the whole range, the stretch you tuned on, and the last days kept
  unseen (100 by default). The host adds what the Report shows next to them: holding the coin instead, months, where
  the money went, the four checks.
- Optimise is the same run over a grid of two parameters, as a job; Replay and Compare read a finished test.

### The bar engine's contract

Every test, every optimise run and every paper bot moves money through one file, `crates/core/src/engine.rs`:

- a bot decides when bar `i - 1` has closed; what it placed fills at the **open of bar `i`**;
- a size is an amount in USD or a share of the balance at the moment of the fill;
- the taker fee is paid on the notional at entry and at exit;
- inside a bar a stop is checked before a take; a stop fills at the worse of the open and the stop price;
- funding is paid at the close of every bar a position is open, on the notional at that close;
- a position still open at the end is closed at the last close;
- leverage and "charge funding" are settings of a test, not of a bot (1x and on by default). A loss that reaches
  the whole balance is a `Liquidated` trade, and nothing opens after it.

### How true fill works

A candle test fills every order at one price. True fill asks what the same orders would have paid.

1. **A recording.** `tailtest-live` writes what the venue's public stream sends for one market: whole books, level
   changes, public trades, in the order they arrived. For OKX a past day can also be read from the venue's own
   daily files into the same kind of recording.
2. **The orders.** For every trade of the test that falls inside a recording:
   - the entry is a taker order decided at the open of the entry bar, reaching the venue `delay` ms later;
   - a stop exit fires at the first moment the recording shows the stop level reached, then a taker order;
   - a take exit is a limit order resting at the take price from the entry's fill on, keeping its place in the queue;
   - any other exit is a taker order at the open of the exit bar.
3. **The venue.** Each order is given to Monte's order book exchange simulator, which is fed the recording in its
   own order. An order takes the best level, then the next, until it is filled. Fees are computed by Tailtest.
4. **The answer.** True net against candle net, split into three parts in USD: `delay` (the price moved between the
   decision and the venue acting), `stop` (a stop's fill against its level), and `book` (spread and depth, and a
   take order's better price).

A recording can be a day of a busy market, tens of millions of events, and a trade can be held for days. The check
reads a recording two minutes at a time; a test holds that answer equal, bit for bit, to the check on the whole
recording at once.

### How paper works

A paper bot is the tester run forward. It is a copy of a bot's code, its parameters, its market, its paper money
and the bar it started at. When a bar has closed on the venue, the new candles and the funding charged at that
close are fetched into the store, and the bot is run through its Python process on the stored bars from its start
bar to the last closed one. What the tester says for those bars **is** the paper bot: same engine, same fees, fills
at the next bar's open. The trades that were not there the run before are the fills.

- One fetch per market per bar, however many bots share the market. Never the bar that is still forming.
- What a person does by hand (Pause, Resume, Close position) is a list on the bot that the tester is handed with
  every run. It is replayed, never patched in.
- A paper bot is compared with the newest saved test that ran with the same numbers.
- Paper bots resume when the app starts, and while one runs, closing the window hides it and the app stays in the
  tray.
- Nothing here places, signs or sends an order anywhere.

### Market data

| Venue | Markets | Default taker fee | History from |
| --- | --- | --- | --- |
| Solana DEX (CoinGecko) | spot pools, long only | 0.30% pool fee + 0.30% slippage | the pool's first day (paid key), 180 days (no key) |
| Pacifica (Solana) | perps, list from CoinGecko | 0.04% | the market's listing (SOL: 2 Jun 2025) |
| Phoenix (Solana) | perps, list from CoinGecko | 0.035% | the market's first candle (SOL: early Dec 2025) |
| Lighter | perps | 0.028% | 17 Jan 2025 |
| Hyperliquid | perps | 0.045% | 1 Jan 2023 |
| Binance | USD-M futures | 0.05% | 8 Sep 2019 |
| OKX | swaps | 0.05% | 25 Feb 2022 |

- Six timeframes: 1m, 5m, 15m, 1h, 4h, 1d. Each is kept as it was downloaded.
- One client per venue (`crates/data`): blocking calls, one request at a time per venue, paced below what the venue
  allows. Binance bans an address after bursts, so the client keeps to 2 calls a second and never retries inside a ban.
- A download fetches what the store lacks, page by page, so a cancel or a crash keeps what arrived.
- **Funding has one rule.** A bar's funding is the payment the venue charged at that bar's close, on every venue
  and every timeframe.
- **Only closed bars are history.** No test trades the bar that is still forming, and paper never takes it in.
- Hyperliquid serves only its latest 5,000 candles. Older ones come from Tailtest's archive.
- A CSV of candles can be imported as its own market. It has no funding, and whatever needs a venue (update, order
  book, true fill, paper) says so in a sentence.
- The app ships with one market so it works offline on first launch: SOL on Lighter, 1h, 389 days, the venue's own
  bars and funding.

### Live books and recordings

A feed is one connection on its own thread: it keeps the book as the venue last described it and the latest trades,
connects again when the line drops, and, while a recording is on, writes every event to a file.

- The file is blocks of events, deflated, with a whole book every few minutes so a reader that wants an hour out of
  a week starts at the nearest such block. A file cut in the middle (the app was killed) reads up to its last whole
  block.
- A recording is only what the venue sent. No account, no key, nothing about the user.
- The nine order book indicators (heatmap, walls, trade bubbles, spread, imbalance, depth and the rest) read a
  recording, not candles.

### What is on disk

Everything lives in one folder (`~/Library/Application Support/xyz.tailtest.app` on macOS). Nothing is kept
anywhere else.

```
bots/                     your bot files (.py)
indicators/               your own indicators (.py)
data/markets/{venue}/{symbol}/{tf}.bars      48-byte records: time, open, high, low, close, volume
data/markets/{venue}/{symbol}/funding.bin    16-byte records: time, percent
data/markets/{venue}/{symbol}/x_{key}.bin    an extra series: open interest, long/short, ...
tapes/{venue}/{symbol}/{start ms}.tape       an order book recording
tapes/{venue}/{symbol}/{day ms}.day.tape     a day read from the venue's own files (OKX)
tests/                    saved tests and their list
optimise/                 the last search of each bot
fills/                    the last true fill check of each bot
paper/                    each paper bot: its state and its own copy of the code
cache/                    markets as .tfd files, handed to a bot's process
settings.json             the look, the defaults of a new test, the chart
notifications.json        the bell
```

Every number in the store is a little-endian `f64`, records are sorted by time, and a file is never changed in
place: the new content is written beside it and renamed over it. The layouts are stable across updates, because
people keep their data.

### Rules the code keeps

- **One implementation of every formula**, in `tailtest-core`. The chart, the tester, the Python library and paper
  bots all call it.
- **The UI never computes a figure.** A new figure is a new field in the host's answer.
- **Nothing a bot reads at a bar may change when later bars arrive.** An indicator that redraws its past is refused
  to bots; a line drawn back in time is never handed over.
- **The Python API is public and stable**: the screens generate code against it ("Make it a bot"), so a rename
  there would break saved bots.
- **The library describes itself.** The editor's suggestions, the Docs screen and the "Copy for AI" page all draw
  one description that the library produces. No screen holds a name or a signature of its own.
- **Nothing asks for an account.** Every screen works signed out.
- **Requests carry nothing about the user**: a generic `User-Agent`, no cookies, no key.

## Tests

| What | Where | What it holds |
| --- | --- | --- |
| Golden figures | `cargo test -p tailtest-core` | Every indicator, the engine, the 12 ready-made sets and the 136 pairs equal the design's reference maths to 1e-9. MaCross 15 / 140, stop 2%, take 4% on the sample is +$5,066.73 in 118 trades |
| No future | `crates/core/tests/no_future.rs` | Every indicator a bot may call, computed on the whole data and on its first bars only, gives a bot the same lines, figure and direction |
| Hours are hours | `crates/core/tests/hours.rs` | A value an indicator calls "Hours" is the same on 15m, 1h and 4h bars at the same close |
| Starters | `crates/host/tests/starters.rs` | Each of the 37 starter bots runs on the sample without a mistake and trades |
| Paper | `crates/host/tests/paper.rs` | Pause, Resume and Close by hand, replayed, equal a plain test |
| True fill in pages | `crates/fill/tests/paged.rs` | The check a stretch at a time equals the check on the whole recording, bit for bit |
| The library | `python/tests/test_golden.py`, `test_api.py` | The Python library against the design, and its description of itself: every name has its sentence, every whole bot of the guide runs |

```
node golden/export.mjs                 # writes the golden files the Rust tests read
cargo test -p tailtest-core -p tailtest-data -p tailtest-fill -p tailtest-live -p tailtest-host
.venv/bin/python python/tests/test_golden.py && .venv/bin/python python/tests/test_api.py
```

## Build and run

Needs Rust 1.85 or later, [uv](https://docs.astral.sh/uv/), [Bun](https://bun.sh) and Node. Built and run on macOS.

```
git clone https://github.com/tuantqse90/tailtest && cd tailtest
```

The Python library:

```
uv venv .venv --python 3.13 && VIRTUAL_ENV=$PWD/.venv uvx maturin develop --release
.venv/bin/python -m tailtest test bots/ma_cross.py --data crates/host/assets/sample_sol_lighter_1h.tfd
```

The window:

```
cd app && bun install && bun run tauri dev
```

The screens in a browser, through the bridge:

```
cargo run -p tailtest-dev -- --root target/dev-root --python .venv/bin/python --port 4710
cd app && bun run dev                  # http://127.0.0.1:5310
```

A release build for macOS:

```
sh scripts/bundle_python.sh            # Python and the library go inside the app
cd app && bunx tauri build --bundles app --config src-tauri/tauri.bundle.conf.json
sh scripts/make_dmg.sh                 # target/release/bundle/dmg/Tailtest_<version>_<arch>.dmg
```

The image has an ad hoc signature only. It is not signed with a Developer ID and not notarised.

## Repository layout

```
crates/core   the maths: series, indicators, rules, the bar engine, datasets, recordings as bytes (no I/O)
crates/py     the compiled core of the Python library
python/       the Python library `tailtest`: Bot, Param, every indicator, the worker, the command line
crates/data   venue clients and the store on disk
crates/live   the venues' public WebSockets and order book recordings
crates/fill   true fill: a test's orders replayed on a recording through Monte
crates/host   everything the window can ask, behind one function
crates/dev    the host over HTTP for development
app/          the window: React + TypeScript (app/src) in a Tauri 2 shell (app/src-tauri)
bots/         the 37 starter bots
golden/       the reference maths the tests compare against
scripts/      packing the sample market, bundling Python, making the disk image
docs/img/     the pictures of this page
```

## Network and privacy

- Solana pools come from the CoinGecko API (`pro-api.coingecko.com` with a key, `api.geckoterminal.com` without).
  The key is sent to CoinGecko's own hosts only and is never written anywhere by the app.
- The app talks to the perp venues' **public** market data endpoints (Pacifica, Phoenix, Lighter, Hyperliquid, Binance, OKX; HTTPS for candles and funding, WebSocket for
  the live book), to OKX's public files for a past day's order book, and to Tailtest's archive for old Hyperliquid
  candles (`GET https://api.getchord.xyz/v1/hl/candles`, no key). Nothing else.
- No account is needed, and the only key is CoinGecko's, which is optional. An account, if you make one, is a name and a key kept in the
  keychain of your Mac; nothing is sent anywhere.
- No telemetry. Bots, tests, data and recordings stay in the app's folder, and "Export everything" hands you your
  bots, tests and journal as one zip.

## Status and limits

- **No live trading.** v1 is the tester and paper. There is no code path that signs or sends an order.
- True fill needs a recording of the seconds a trade happened in: one you recorded, or for OKX a past day read from
  the venue's files. A test over a year is checked only where a recording covers it.
- True fill has not been compared with a real executed order.
- macOS only so far. No Windows or Linux build has been made, and the macOS build is unsigned.
- Syncing an account between machines is not turned on.
- Alerts are lines in the app's bell; no system notification is sent.

## Licence

Apache 2.0, the whole repository: see [`LICENSE`](LICENSE).

Monte is Apache 2.0 as well, copyright its authors. Tailtest uses it unmodified, as a library, and its licence text is
in its repository.

The logos in `app/public/coins/` belong to their owners. They are there only to name a market.
