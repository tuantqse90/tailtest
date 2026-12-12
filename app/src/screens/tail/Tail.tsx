// Long tail: one bot (or plain holding) on every Solana pool born on one day, the dead ones too, against the same
// figure on the pools still alive today. The host's `tail.start` does the work (`crates/host/src/cmd/tail.rs`);
// `tail.last` brings back the last run of a day and bot.
import { useEffect, useMemo, useRef, useState } from 'react';
import { dday, dfull, dtime, money, p2, pct, tone } from '../../fmt';
import { useJob, useRpc } from '../../rpc';
import { B2, ByCoinGecko, Card, Note, Pills, Sp } from '../../ui';

type Sums = { n: number; net?: number; put?: number; ret?: number; median?: number; won?: number; wiped?: number; stuck?: number; hold?: number; hold_ret?: number };
type Pool = { symbol: string; name: string; created: number; first_day: number; liquidity: number; volume_24h: number; alive: boolean; traded: boolean; room: number; stuck: number; flat_hours: number; p0?: number; p1?: number; worst?: number; hold: number; net: number; n: number | null; error: string | null };
type Run = { day: number; file: string | null; days: number; cap: number; fee: number; min_volume: number; alive_usd: number; born: number; picked: number; never: number; dust_usd: number; skipped: { quiet: number; short: number; failed: number }; ran: number; all: Sums; alive: Sums; rows: Pool[] };
type Prog = { stage: 'find' | 'candles' | 'test'; done: number; total: number };
type BotRow = { file: string; name: string | null };

const DAY = 86_400_000;
/** $1.2k, $3.4M: dollars, short. */
const usd = (x: number, _u?: string) => { const a = Math.abs(x); return '$' + (a >= 1e9 ? (x / 1e9).toFixed(1) + 'B' : a >= 1e6 ? (x / 1e6).toFixed(1) + 'M' : a >= 1e3 ? (x / 1e3).toFixed(a >= 1e4 ? 0 : 1) + 'k' : Math.round(x).toString()); };
const isoDay = (t: number) => { const d = new Date(t); return `${d.getUTCFullYear()}-${p2(d.getUTCMonth() + 1)}-${p2(d.getUTCDate())}`; };
const fromIso = (s: string) => { const t = Date.parse(s + 'T00:00:00Z'); return Number.isFinite(t) ? t : null; };
const pair = (name: string) => name.split(' · ')[0];
const dex = (name: string) => name.split(' · ')[1] || '';
const addr = (symbol: string) => symbol.split('-').pop() || symbol;

export default function Tail() {
  const bots = useRpc<BotRow[]>('bots.list');
  const [day, setDay] = useState(isoDay(Date.now() - 100 * DAY));
  const [file, setFile] = useState('');
  const [minVol, setMinVol] = useState('10000');
  const [days, setDays] = useState('30');
  // the screen opens on the newest run kept (a Mac with no key has the one the app ships with)
  const runs = useRpc<{ day: number; file: string | null; days: number; min_volume: number }[]>('tail.runs');
  const opened = useRef(false);
  useEffect(() => {
    const r = runs.data?.[0];
    if (opened.current || !runs.data) return;
    opened.current = true;
    if (!r) return;
    setDay(isoDay(r.day)); setFile(r.file || ''); setMinVol(String(Math.round(r.min_volume))); setDays(String(r.days));
  }, [runs.data]);
  const dayMs = fromIso(day);
  const args = useMemo(() => ({ day: dayMs, file: file || null, min_volume: +minVol, days: +days }), [dayMs, file, minVol, days]);
  const last = useRpc<Run | null>(dayMs ? 'tail.last' : null, args, [JSON.stringify(args)]);
  const { job, start, stop, clear } = useJob<Run, Prog>();
  useEffect(() => { clear(); }, [JSON.stringify(args)]); // eslint-disable-line react-hooks/exhaustive-deps
  const run = job?.state === 'done' ? job.result : last.data;
  const busy = job?.state === 'running';
  const tooRecent = dayMs !== null && dayMs + (+days + 2) * DAY > Date.now();

  return (
    <div style={{ flex: 1, minHeight: 0, overflow: 'auto', padding: '28px 40px 40px', display: 'grid', gap: 18, alignContent: 'start', gridAutoRows: 'max-content' }}>
      <div style={{ display: 'flex', alignItems: 'flex-end', gap: 24 }}>
        <div>
          <h1 style={{ margin: 0, fontSize: 44, fontWeight: 650, letterSpacing: '-.03em' }}>Long tail</h1>
          <div style={{ marginTop: 6, color: 'var(--mid)', fontSize: 14, maxWidth: 760, lineHeight: 1.5 }}>
            Every Solana pool born on one day, the dead ones too. A backtest on the tokens still trading today has already thrown away the ones that went to zero. This one keeps them.
          </div>
        </div>
        <span style={{ flex: 1 }} />
        <ByCoinGecko size={13} />
      </div>

      <Card style={{ padding: 18, flexDirection: 'row', alignItems: 'flex-end', gap: 22, flexWrap: 'wrap', overflow: 'visible' }}>
        <Ctl label="Pools born on (UTC)">
          <input type="date" aria-label="Day the pools were born" value={day} max={isoDay(Date.now() - (+days + 2) * DAY)} min="2021-01-01" onChange={(e) => setDay(e.target.value)}
            style={{ height: 34, padding: '0 10px', borderRadius: 8, border: 0, background: 'var(--rai)', color: 'var(--ink)', font: '550 13px/1 var(--font)', colorScheme: 'dark' }} />
        </Ctl>
        <Ctl label="Strategy">
          <select aria-label="Strategy" value={file} onChange={(e) => setFile(e.target.value)} style={{ height: 34, padding: '0 10px', borderRadius: 8, border: 0, background: 'var(--rai)', color: 'var(--ink)', font: '550 13px/1 var(--font)', minWidth: 200 }}>
            <option value="">Buy and hold</option>
            {(bots.data || []).map((b) => <option key={b.file} value={b.file}>{b.name || b.file}</option>)}
          </select>
        </Ctl>
        <Ctl label="Traded on its first day">
          <Pills label="Traded on its first day" value={minVol} onChange={setMinVol} list={[['1000', '$1k+'], ['10000', '$10k+'], ['100000', '$100k+'], ['1000000', '$1M+']]} h={34} />
        </Ctl>
        <Ctl label="Then held for">
          <Pills label="Then held for" value={days} onChange={setDays} list={[['7', '7 days'], ['30', '30 days'], ['60', '60 days']]} h={34} />
        </Ctl>
        <span style={{ flex: 1 }} />
        {busy ? <B2 kind="plain" icon="stop" onClick={stop}>Stop</B2>
          : <B2 kind="main" icon="play" disabled={!dayMs || tooRecent} title={tooRecent ? `Pick a day at least ${+days + 2} days ago` : undefined} onClick={() => { void start('tail.start', args); }}>{run ? 'Run again' : 'Run the test'}</B2>}
      </Card>

      {busy ? <Progress p={job?.progress || null} day={dayMs || 0} /> : null}
      {job?.state === 'failed' ? <Note tone="dn" title="The test stopped">{job.error?.message}</Note> : null}
      {!busy && run ? <Result r={run} /> : null}
      {!busy && !run && job?.state !== 'failed' ? (
        <Card style={{ padding: 22, color: 'var(--mid)', fontSize: 13.5, lineHeight: 1.6 }}>
          <div style={{ color: 'var(--ink)', fontWeight: 600, fontSize: 15, marginBottom: 6 }}>How the test is fair</div>
          The pools are every one CoinGecko lists as created that day. A pool is kept if it traded the amount you pick in its first 24 hours, which a trader could see the next morning; how it ends is never used to pick it. Each one gets the same $1,000 from hour 24, on hourly bars, long only, paying the pool fee and slippage on both sides. Then the result is split by whether the pool still holds $10,000 of liquidity today.
        </Card>
      ) : null}
    </div>
  );
}

function Ctl({ label, children }: { label: string; children: React.ReactNode }) {
  return <label style={{ display: 'flex', flexDirection: 'column', gap: 7, fontSize: 12, color: 'var(--mid)' }}>{label}{children}</label>;
}

function Progress({ p, day }: { p: Prog | null; day: number }) {
  const say = !p || p.stage === 'find' ? `Finding every pool born on ${dfull(day)}${p?.done ? `: ${p.done} so far` : ''}`
    : p.stage === 'candles' ? `Hourly candles from CoinGecko: ${p.done} of ${p.total} pools` : `Testing: ${p.done} of ${p.total} pools`;
  const share = p && p.total ? p.done / p.total : 0;
  return (
    <Card style={{ padding: 18, gap: 10 }}>
      <div style={{ fontSize: 14, fontWeight: 550 }}>{say}</div>
      <div style={{ height: 6, borderRadius: 3, background: 'var(--rai)', overflow: 'hidden' }}><div style={{ height: '100%', width: `${(share * 100).toFixed(1)}%`, background: 'var(--yel)', transition: 'width .3s' }} /></div>
    </Card>
  );
}

function Result({ r }: { r: Run }) {
  const a = r.alive, all = r.all, gap = (a.ret ?? 0) - (all.ret ?? 0);
  const dead = all.n - a.n;
  const strategy = r.file ? r.file.replace(/\.py$/, '') : 'Buy and hold';
  return (
    <>
      <div style={{ display: 'grid', gridTemplateColumns: '1fr 1fr', gap: 14 }}>
        <Side title="What a test on today's survivors shows" sub={`${a.n} pools still alive today`} s={a} />
        <Side title="What the whole day really paid" sub={`All ${all.n} pools that could be bought, ${dead} of them dead today`} s={all} main />
      </div>
      <Card style={{ padding: '14px 18px', fontSize: 14, color: 'var(--mid)', lineHeight: 1.55 }}>
        <div>
          <Sp w={600}>{r.born.toLocaleString('en-US')}</Sp> Solana pools were born on {dfull(r.day)}. <Sp w={600}>{r.picked.toLocaleString('en-US')}</Sp> traded {usd(r.min_volume, '$')}+ on their first day, and <Sp w={600}>{r.never.toLocaleString('en-US')}</Sp> of those never traded again after it: there was nothing to buy at hour 24, so they are left out of both figures.{' '}
          {all.n ? <><Sp w={600}>{strategy}</Sp> on the {all.n} that could be bought, held {r.days} days: leaving out the pools that are dead today moves the result by <Sp w={650} c={tone(gap)}>{(gap * 100 >= 0 ? '+' : '') + (gap * 100).toFixed(1)} points</Sp>. {all.wiped ? <>{all.wiped} of {all.n} lost 90% or more.</> : null}</> : null}
        </div>
        <div style={{ marginTop: 4, fontSize: 12.5 }}>
          ${r.cap.toLocaleString('en-US')} in each pool, bought at the close of its first hour from hour 24 with {usd(r.dust_usd, '$')}+ traded, {(r.fee * 100).toFixed(2)}% pool fee and slippage on each side. At the end no more is sold than the pool traded in its last 24 hours; the rest counts as nothing. An hour under {usd(r.dust_usd, '$')} traded does not move the price. Alive = at least {usd(r.alive_usd, '$')} of liquidity today. Ran {dtime(r.ran)} UTC.
        </div>
      </Card>
      <Strip rows={r.rows.filter((x) => !x.error && x.traded)} cap={r.cap} />
      <Pools rows={r.rows} cap={r.cap} bot={!!r.file} />
    </>
  );
}

function Side({ title, sub, s, main }: { title: string; sub: string; s: Sums; main?: boolean }) {
  const ret = s.ret ?? 0;
  return (
    <Card style={{ padding: 22, gap: 6, outline: main ? '1px solid var(--ln)' : undefined }}>
      <div style={{ fontSize: 13, color: 'var(--mid)' }}>{title}</div>
      <div style={{ fontSize: 64, fontWeight: 650, letterSpacing: '-.035em', lineHeight: 1.05, color: s.n ? tone(ret) : 'var(--low)' }}>{s.n ? pct(ret, 1) : 'No pools'}</div>
      <div style={{ fontSize: 13, color: 'var(--mid)' }}>{sub}</div>
      {s.n ? (
        <div style={{ display: 'flex', gap: 22, marginTop: 10, fontSize: 13 }}>
          <Fig k="Profit" v={money(s.net ?? 0, 0)} c={tone(s.net ?? 0)} />
          <Fig k="Put in" v={money(s.put ?? 0, 0, false)} />
          <Fig k="Median pool" v={pct(s.median ?? 0, 1)} c={tone(s.median ?? 0)} />
          <Fig k="Pools in profit" v={`${s.won} of ${s.n}`} />
          <Fig k="Lost 90%+" v={String(s.wiped ?? 0)} />
          <Fig k="Could not be sold" v={money(-(s.stuck ?? 0), 0)} c={(s.stuck ?? 0) > 0.5 ? 'var(--dn)' : undefined} />
        </div>
      ) : null}
    </Card>
  );
}

function Fig({ k, v, c }: { k: string; v: string; c?: string }) {
  return <div><div style={{ color: 'var(--low)', fontSize: 11.5 }}>{k}</div><div style={{ fontWeight: 650, fontSize: 16, color: c || 'var(--ink)' }}>{v}</div></div>;
}

/** One bar per pool, best to worst, from the $0 line: alive pools in the up colour, dead ones in grey. */
function Strip({ rows, cap }: { rows: Pool[]; cap: number }) {
  const [at, setAt] = useState<number | null>(null);
  const list = [...rows].sort((a, b) => b.net - a.net);
  if (!list.length) return null;
  const r = list.map((x) => x.net / cap), top = Math.max(0.05, ...r), bot = Math.min(-0.05, ...r);
  const H = 180, zero = (top / (top - bot)) * H;
  const hov = at !== null ? list[at] : null;
  return (
    <Card style={{ padding: 18, gap: 10 }}>
      <div style={{ display: 'flex', alignItems: 'center', gap: 16, fontSize: 13 }}>
        <Sp w={600}>Every pool, best to worst</Sp>
        <Key c="var(--up)" t="Alive today" /><Key c="var(--low)" t="Dead today" />
        <span style={{ flex: 1 }} />
        <span style={{ color: 'var(--mid)', minHeight: 18 }}>{hov ? <>{pair(hov.name)} {dex(hov.name) ? `· ${dex(hov.name)}` : ''} · {hov.alive ? 'alive' : 'dead'} · <Sp w={650} c={tone(hov.net)}>{pct(hov.net / cap, 1)}</Sp></> : 'Point at a bar'}</span>
      </div>
      <div style={{ position: 'relative', height: H, display: 'flex', gap: 2, alignItems: 'stretch' }} onMouseLeave={() => setAt(null)}>
        <div style={{ position: 'absolute', left: 0, right: 0, top: zero, height: 1, background: 'var(--ln)' }} />
        {list.map((x, i) => {
          const v = r[i], h = Math.max(1, Math.abs(v) / (top - bot) * H);
          return (
            <div key={x.symbol} title={`${pair(x.name)}: ${pct(v, 1)}`} onMouseEnter={() => setAt(i)} style={{ flex: 1, minWidth: 1, position: 'relative', cursor: 'default' }}>
              <div style={{ position: 'absolute', left: 0, right: 0, top: v >= 0 ? zero - h : zero, height: h, background: x.alive ? 'var(--up)' : 'var(--low)', opacity: at === null || at === i ? 1 : 0.55, borderRadius: v >= 0 ? '3px 3px 0 0' : '0 0 3px 3px' }} />
            </div>
          );
        })}
      </div>
      <div style={{ display: 'flex', fontSize: 11.5, color: 'var(--low)' }}><span>Best {pct(r[0], 0)}</span><span style={{ flex: 1 }} /><span>Worst {pct(r[r.length - 1], 0)}</span></div>
    </Card>
  );
}

function Key({ c, t }: { c: string; t: string }) {
  return <span style={{ display: 'inline-flex', alignItems: 'center', gap: 6, color: 'var(--mid)' }}><span style={{ width: 10, height: 10, borderRadius: 2, background: c }} />{t}</span>;
}

function Pools({ rows, cap, bot }: { rows: Pool[]; cap: number; bot: boolean }) {
  const [sort, setSort] = useState<'first' | 'ret'>('ret');
  const [which, setWhich] = useState<'bought' | 'all'>('bought');
  const list = useMemo(() => rows.filter((x) => which === 'all' || x.traded).sort((a, b) => (sort === 'first' ? b.first_day - a.first_day : b.net - a.net)), [rows, sort, which]);
  const cols = '1.6fr 1fr 80px 100px 110px 70px 90px 90px' + (bot ? ' 90px 60px' : '');
  const cell: React.CSSProperties = { whiteSpace: 'nowrap', overflow: 'hidden', textOverflow: 'ellipsis' };
  return (
    <Card style={{ padding: 0 }}>
      <div style={{ display: 'flex', alignItems: 'center', padding: '14px 18px', gap: 12 }}>
        <Sp w={600} style={{ fontSize: 14 }}>The pools</Sp>
        <span style={{ flex: 1 }} />
        <Pills<'bought' | 'all'> label="Which pools" value={which} onChange={setWhich} list={[['bought', `Bought (${rows.filter((x) => x.traded).length})`], ['all', `All (${rows.length})`]] as const} />
        <Pills<'first' | 'ret'> label="Sort" value={sort} onChange={setSort} list={[['ret', 'Best result'], ['first', 'Busiest first day']] as const} />
      </div>
      <div role="table" style={{ fontSize: 12.5 }}>
        <div role="row" style={{ display: 'grid', gridTemplateColumns: cols, gap: 10, padding: '6px 18px', color: 'var(--low)', borderBottom: '1px solid var(--ln)' }}>
          <span>Pool</span><span>DEX</span><span>Born</span><span style={{ textAlign: 'right' }}>Day one</span><span style={{ textAlign: 'right' }}>Liquidity today</span><span>Today</span><span style={{ textAlign: 'right' }}>Worst drop</span><span style={{ textAlign: 'right' }}>Hold</span>{bot ? <><span style={{ textAlign: 'right' }}>Bot</span><span style={{ textAlign: 'right' }}>Trades</span></> : null}
        </div>
        {list.map((x) => (
          <div role="row" key={x.symbol} title={`Pool ${addr(x.symbol)}`} style={{ display: 'grid', gridTemplateColumns: cols, gap: 10, padding: '7px 18px', borderBottom: '1px solid var(--ln)' }}>
            <span style={{ ...cell, fontWeight: 550 }}>{pair(x.name)}</span>
            <span style={{ ...cell, color: 'var(--mid)' }}>{dex(x.name)}</span>
            <span style={{ color: 'var(--mid)' }}>{dday(x.created)} {p2(new Date(x.created).getUTCHours())}h</span>
            <span style={{ textAlign: 'right' }}>{usd(x.first_day, '$')}</span>
            <span style={{ textAlign: 'right' }}>{usd(x.liquidity, '$')}</span>
            <span style={{ color: x.alive ? 'var(--ink)' : 'var(--low)' }}>{x.alive ? 'Alive' : 'Dead'}</span>
            <span style={{ textAlign: 'right', color: 'var(--mid)' }}>{x.traded && x.worst !== undefined ? pct(x.worst, 0) : ''}</span>
            <span style={{ textAlign: 'right', color: x.traded ? tone(x.hold) : 'var(--low)' }}>{x.traded ? pct(x.hold / cap, 1) : 'No trade'}</span>
            {bot ? <><span title={x.error || undefined} style={{ textAlign: 'right', color: x.error ? 'var(--dn)' : x.traded ? tone(x.net) : 'var(--low)' }}>{x.error ? 'Error' : x.traded ? pct(x.net / cap, 1) : ''}</span><span style={{ textAlign: 'right', color: 'var(--mid)' }}>{x.n ?? ''}</span></> : null}
          </div>
        ))}
      </div>
    </Card>
  );
}
