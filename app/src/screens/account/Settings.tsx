// Settings: the look, what a new test starts with, what goes to the bell, where the data is. Every control here
// changes something the app reads; a change is saved when it is made.
import { CSSProperties, ReactNode, useEffect, useState } from 'react';
import { useApp } from '../../app';
import { bytes } from '../../fmt';
import { rpc, useRpc } from '../../rpc';
import { setTheme, Theme } from '../../theme';
import { B2, Card, Grow, Icon } from '../../ui';
import { Local, many } from './api';
import { BigRow, CARD, Page, Switch, Ttl } from './parts';

type Css = CSSProperties;
type Pal = { app: string; pan: string; up: string; dn: string };

// The two palettes of the kit, fixed: a preview shows a theme whatever theme is in use.
const DARK: Pal = { app: '#060708', pan: '#101214', up: '#3D9FFF', dn: '#FF7145' };
const LIGHT: Pal = { app: '#E6E8EA', pan: '#FFFFFF', up: '#0A63C7', dn: '#C43F18' };
const half = (a: string, b: string) => `linear-gradient(90deg,${a} 50%,${b} 50%)`;
const BOTH: Pal = { app: half(DARK.app, LIGHT.app), pan: half(DARK.pan, LIGHT.pan), up: DARK.up, dn: DARK.dn };
const BARS: [number, boolean][] = [[40, true], [62, true], [50, false], [74, true], [58, false], [88, true], [70, false], [96, true]];
const LOOKS: [Theme, string, Pal][] = [['dark', 'Dark', DARK], ['light', 'Light', LIGHT], ['system', 'Same as macOS', BOTH]];

type Gecko = { plan: 'pro' | 'demo' | 'public'; hint: string | null; from_env: boolean };
const PLAN: Record<Gecko['plan'], string> = { pro: 'Paid key: every pool, its whole history, Long tail', demo: 'Demo key: candles, no Long tail', public: 'No key: the past 180 days, slowly, no Long tail' };

/** The CoinGecko key: pasted here, kept in the data folder, never shown again (only its last four characters). */
function CoinGeckoKey() {
  const g = useRpc<Gecko>('settings.coingecko');
  const [key, setKey] = useState(''), [plan, setPlan] = useState<'pro' | 'demo'>('pro'), [err, setErr] = useState<string | null>(null), [busy, setBusy] = useState(false);
  const save = async (k: string) => { setBusy(true); setErr(null); try { await rpc('settings.coingecko_set', { key: k, plan }); setKey(''); g.reload(); } catch (e: any) { setErr(e?.message || 'The key could not be saved.'); } setBusy(false); };
  const d = g.data;
  return (
    <Card style={CARD}>
      <Ttl right={<a href="https://www.coingecko.com/en/api/pricing" target="_blank" rel="noreferrer" style={{ fontSize: 13, color: 'var(--mid)' }}>Get a key</a>}>CoinGecko API key</Ttl>
      <div style={{ padding: '0 20px 18px', display: 'flex', flexDirection: 'column', gap: 10, fontSize: 13.5 }}>
        <div style={{ color: 'var(--mid)' }}>{d ? <>{PLAN[d.plan]}{d.hint ? <>, key ending <span className="sel" style={{ color: 'var(--ink)' }}>{d.hint}</span></> : null}{d.from_env ? ' (from the environment)' : ''}</> : ' '}</div>
        <div style={{ display: 'flex', gap: 8 }}>
          <input type="password" aria-label="CoinGecko API key" placeholder="Paste a key" value={key} spellCheck={false} autoComplete="off" onChange={(e) => setKey(e.target.value)}
            style={{ flex: 1, minWidth: 0, height: 34, padding: '0 10px', borderRadius: 8, border: 0, background: 'var(--rai)', color: 'var(--ink)', font: '500 13px/1 var(--font)' }} />
          <select aria-label="Plan" value={plan} onChange={(e) => setPlan(e.target.value as 'pro' | 'demo')} style={{ height: 34, borderRadius: 8, border: 0, background: 'var(--rai)', color: 'var(--ink)', padding: '0 8px', font: '500 13px/1 var(--font)' }}>
            <option value="pro">Paid</option><option value="demo">Demo</option>
          </select>
          <B2 kind="ink" disabled={busy || key.trim().length < 10} onClick={() => void save(key)}>Save</B2>
          {d?.hint && !d.from_env ? <B2 kind="ghost" disabled={busy} onClick={() => void save('')}>Remove</B2> : null}
        </div>
        <div style={{ fontSize: 12, color: 'var(--low)' }}>Kept in the data folder of this Mac, sent to CoinGecko only.</div>
        {err ? <div role="alert" style={{ color: 'var(--dn)' }}>{err}</div> : null}
      </div>
    </Card>
  );
}

/** A small picture of a theme: the choice in use has the yellow frame. */
function Mini({ p, t, on, onClick }: { p: Pal; t: string; on: boolean; onClick: () => void }) {
  return (
    <button type="button" aria-pressed={on} onClick={onClick} style={{ display: 'block', border: 0, background: 'transparent', padding: 0, textAlign: 'left', color: 'var(--ink)', fontSize: 15, fontWeight: 600, minWidth: 0 }}>
      <span style={{ display: 'block', height: 132, borderRadius: 12, background: p.app, border: `3px solid ${on ? 'var(--yel)' : 'var(--ln)'}`, boxSizing: 'border-box', padding: 10 }}>
        <span style={{ display: 'block', height: 10, width: '46%', borderRadius: 3, background: p.pan, marginBottom: 8 }} />
        <span style={{ display: 'flex', alignItems: 'flex-end', gap: 5, height: 76, background: p.pan, borderRadius: 6, padding: 8, boxSizing: 'border-box' }}>
          {BARS.map(([h, up], i) => <span key={i} style={{ flex: 1, height: `${h}%`, borderRadius: 1.5, background: up ? p.up : p.dn }} />)}
        </span>
      </span>
      <span style={{ display: 'flex', alignItems: 'center', gap: 8, marginTop: 10, whiteSpace: 'nowrap' }}>{t}{on ? <Icon n="check" s={15} c="var(--up)" w={2.4} /> : null}</span>
    </button>
  );
}

const BIG: Css = { fontSize: 20, fontWeight: 650, letterSpacing: '-.02em' };

/** A row of `New tests start with`: the figure is typed in place and saved on Enter or when the field is left. */
function Fig({ label, value, show, read, save, before, after, first, width = 96 }: { label: string; value: number; show: (v: number) => string; read: (s: string) => number | string; save: (v: number) => Promise<void>; before?: string; after?: string; first?: boolean; width?: number }) {
  const [text, setText] = useState<string | null>(null), [err, setErr] = useState<string | null>(null);
  // Enter keeps the field open on a figure that can not be read; leaving the field puts the saved figure back.
  const commit = async (leaving: boolean): Promise<boolean> => {
    if (text === null) return true;
    const v = read(text);
    if (typeof v === 'string') { setErr(v); if (leaving) setText(null); return false; }
    setErr(null);
    setText(null);
    if (v !== value) { try { await save(v); } catch (e: any) { setErr(e?.message || 'That could not be saved.'); } }
    return true;
  };
  return (
    <label style={{ display: 'flex', alignItems: 'center', flex: 1, minHeight: 56, padding: '0 20px', borderTop: first ? 0 : '1px solid var(--grid)', fontSize: 15.5, gap: 6 }}>
      <span style={{ display: 'flex', flexDirection: 'column', minWidth: 0 }}>
        <span>{label}</span>
        {err ? <span role="alert" style={{ fontSize: 13, color: 'var(--dn)' }}>{err}</span> : null}
      </span>
      <Grow />
      {before ? <span style={BIG}>{before}</span> : null}
      <input value={text ?? show(value)} inputMode="decimal" spellCheck={false} autoComplete="off"
        onFocus={(e) => { setText(show(value)); setErr(null); const el = e.target; setTimeout(() => el.select(), 0); }}
        onChange={(e) => { setText(e.target.value); setErr(null); }}
        onBlur={() => void commit(true)}
        onKeyDown={(e) => { const el = e.target as HTMLInputElement; if (e.key === 'Enter') void commit(false).then((done) => { if (done) el.blur(); }); if (e.key === 'Escape') { e.stopPropagation(); setText(null); setErr(null); setTimeout(() => el.blur(), 0); } }}
        style={{ ...BIG, width, height: 36, boxSizing: 'border-box', textAlign: 'right', border: 0, borderRadius: 8, background: text === null ? 'var(--rai)' : 'var(--well)', outline: text === null ? 'none' : '2px solid var(--up)', padding: '0 10px', fontFamily: 'var(--font)', color: 'var(--ink)' }} />
      {after ? <span style={BIG}>{after}</span> : null}
    </label>
  );
}

const num = (s: string) => Number(s.replace(/[,\s$%]/g, ''));
/** A fraction as a percent with three decimals, four when it has them (0.00028 reads 0.028). */
const asPct = (f: number) => { const t = (f * 100).toFixed(4); return t.endsWith('0') ? t.slice(0, -1) : t; };

function Line({ children, right, first }: { children: ReactNode; right: ReactNode; first?: boolean }) {
  return <div style={{ display: 'flex', alignItems: 'center', height: 43, flex: 'none', padding: '0 20px', borderTop: first ? 0 : '1px solid var(--grid)', fontSize: 15 }}>{children}<Grow />{right}</div>;
}
const Kbd = ({ children }: { children: ReactNode }) => <kbd style={{ minWidth: 28, height: 28, boxSizing: 'border-box', padding: '0 8px', marginLeft: 4, borderRadius: 7, background: 'var(--rai)', display: 'grid', placeItems: 'center', font: '600 13.5px/1 var(--font)' }}>{children}</kbd>;

export default function Settings() {
  const { state, venues, set, open } = useApp(), s = state.settings;
  const local = useRpc<Local>('account.local');
  const [err, setErr] = useState<string | null>(null), [saveErr, setSaveErr] = useState<string | null>(null);
  const [sys, setSys] = useState(() => matchMedia('(prefers-color-scheme: light)').matches);
  // with `Same as macOS` the look follows the system while this screen is open (the app reads it when it starts)
  useEffect(() => {
    const m = matchMedia('(prefers-color-scheme: light)'), f = () => { setSys(m.matches); if (s.theme === 'system') setTheme('system'); };
    m.addEventListener('change', f);
    return () => m.removeEventListener('change', f);
  }, [s.theme]);
  const change = async (c: Record<string, unknown>) => { try { setSaveErr(null); await set(c); } catch (e: any) { setSaveErr(e?.message || 'The setting could not be saved.'); } };
  const folder = async () => { try { setErr(null); await rpc('account.open_folder'); } catch (e: any) { setErr(e?.message || 'The folder could not be opened.'); } };
  const l = local.data;

  const look = (
    <Card style={CARD}>
      <Ttl>Look</Ttl>
      <div style={{ display: 'grid', gridTemplateColumns: 'repeat(3,minmax(0,1fr))', gap: 12, padding: '6px 20px 20px' }}>
        {LOOKS.map(([id, t, p]) => <Mini key={id} p={p} t={t} on={s.theme === id} onClick={() => void change({ theme: id })} />)}
      </div>
      {s.theme === 'system' ? <div style={{ padding: '0 20px 18px', fontSize: 14, color: 'var(--mid)' }}>macOS is {sys ? 'light' : 'dark'} now</div> : null}
      {saveErr ? <div role="alert" style={{ padding: '0 20px 18px', fontSize: 14, color: 'var(--dn)' }}>{saveErr}</div> : null}
    </Card>
  );
  const about = (
    <Card style={CARD}>
      <Ttl>About</Ttl>
      <Line first right={<span className="sel" style={BIG}>{state.version}</span>}>Version</Line>
      <Line right={<span style={BIG}>{state.indicators.toLocaleString('en-US')}</span>}>Indicators</Line>
      <Line right={<span style={BIG}>{state.markets_held.toLocaleString('en-US')}</span>}>Markets on this Mac</Line>
      <Line right={<><B2 kind="ghost" onClick={() => open('search')} style={{ marginRight: 4 }}>Open</B2><Kbd>⌘</Kbd><Kbd>K</Kbd></>}>Search</Line>
    </Card>
  );
  const tests = (
    <Card style={CARD}>
      <Ttl>New tests start with</Ttl>
      <Fig first label="Paper money" value={s.cash} before="$" width={132} show={(v) => v.toLocaleString('en-US', { maximumFractionDigits: 2 })}
        read={(t) => { const v = num(t); return v >= 1 && v <= 1e9 ? v : 'From $1 to $1,000,000,000'; }} save={(v) => set({ cash: v })} />
      <Fig label="Leverage" value={s.lev ?? 1} after="x" show={(v) => String(+v.toFixed(2))}
        read={(t) => { const v = num(t); return v >= 1 && v <= 100 ? v : 'From 1 to 100'; }} save={(v) => set({ lev: v })} />
      <Fig label="Kept unseen" value={s.unseen_days} after="days" show={(v) => String(v)}
        read={(t) => { const v = num(t); return Number.isInteger(v) && v >= 0 && v <= 3650 ? v : 'A whole number of days, 0 to 3650'; }} save={(v) => set({ unseen_days: v })} />
      {venues.map((v) => (
        <Fig key={v.id} label={`Taker fee, ${v.name}`} value={s.fees[v.id] ?? 0} after="%" show={asPct}
          read={(t) => { const x = num(t); return x >= 0 && x <= 1 ? Number((x / 100).toFixed(6)) : 'From 0% to 1%'; }} save={(x) => set({ fees: { [v.id]: x } })} />
      ))}
    </Card>
  );
  const tell = (
    <Card style={CARD}>
      <Ttl right={<B2 kind="ghost" h={30} onClick={() => open('notifications')}>Open the bell</B2>}>Tell me when</Ttl>
      <BigRow first icon="play" title="A paper bot trades or stops" sub="Bell only" right={<Switch on={s.notify.paper_trades !== false} onChange={(v) => void change({ notify: { paper_trades: v } })} label="A paper bot trades or stops" />} />
      <BigRow icon="warn" title="A venue stops answering" sub="Bell only" right={<Switch on={s.notify.venue_offline !== false} onChange={(v) => void change({ notify: { venue_offline: v } })} label="A venue stops answering" />} />
      <BigRow icon="flask" title="A long test is done" sub="Bell only, after 20 seconds or more" right={<Switch on={s.notify.test_done === true} onChange={(v) => void change({ notify: { test_done: v } })} label="A long test is done" />} />
      <BigRow icon="layers" title="A recording has a gap" sub="Bell only, a minute or more" right={<Switch on={s.notify.recording_gap !== false} onChange={(v) => void change({ notify: { recording_gap: v } })} label="A recording has a gap" />} />
    </Card>
  );
  const data = (
    <Card style={CARD}>
      <Ttl right={<B2 kind="ghost" h={30} onClick={() => void folder()}>Open in Finder</B2>}>Data on this Mac</Ttl>
      <div style={{ padding: '0 20px 20px', flex: 1, display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 16, minHeight: 0 }}>
        {local.error && !l ? <span role="alert" style={{ fontSize: 15, color: 'var(--dn)' }}>{local.error.message}</span>
          : <span style={{ fontSize: 96, lineHeight: 1, fontWeight: 650, letterSpacing: '-.045em', whiteSpace: 'nowrap' }}>{l ? bytes(l.bytes) : ' '}</span>}
        <span style={{ display: 'flex', justifyContent: 'space-between', gap: 16, fontSize: 14, color: 'var(--mid)' }}>
          <span className="sel" title={state.folder} style={{ minWidth: 0, overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap', direction: 'rtl', textAlign: 'left' }}>&lrm;{state.folder}</span>
          <span style={{ whiteSpace: 'nowrap' }}>{l ? `${many(l.data.markets, 'market')}, ${many(l.bots.files, 'bot')}, ${many(l.tests.count, 'test')}` : ''}</span>
        </span>
        {err ? <span role="alert" style={{ fontSize: 14, color: 'var(--dn)' }}>{err}</span> : null}
      </div>
    </Card>
  );
  return (
    <Page on="Settings">
      <div style={{ flex: 1, minHeight: 0, display: 'grid', gridTemplateColumns: 'minmax(0,1.15fr) minmax(0,1fr) minmax(0,1fr)', gap: 8 }}>
        <div style={{ display: 'grid', gridTemplateRows: 'auto minmax(0,1fr)', gap: 8, minHeight: 0 }}>{look}{about}</div>
        <div style={{ display: 'grid', gridTemplateRows: 'minmax(0,1fr)', gap: 8, minHeight: 0 }}>{tests}</div>
        <div style={{ display: 'grid', gridTemplateRows: 'auto auto minmax(0,1fr)', gap: 8, minHeight: 0 }}><CoinGeckoKey />{tell}{data}</div>
      </div>
    </Page>
  );
}
