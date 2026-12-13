"""Builds site/public/index.html from site/src/page.html and the run the app ships (crates/host/sample_tail_run.json)."""
import json, pathlib
here = pathlib.Path(__file__).parent
run = json.loads((here.parent / "crates/host/sample_tail_run.json").read_text())
bought, never = [], []
for r in run["rows"]:
    pair, _, dex = r["name"].partition(" · ")
    if r["traded"]:
        bought.append([pair, dex, r["created"], round(r["first_day"]), round(r["hold"] / 1000, 4), round(r["worst"], 4),
                       r["flat_hours"], round(r["liquidity"]), round(r["stuck"]), 1 if r["alive"] else 0])
    else:
        never.append(pair)
bought.sort(key=lambda b: -b[4])
sums = {k: {f: run[k][f] for f in ("net", "ret", "median", "won", "wiped", "stuck", "n")} for k in ("alive", "all")}
data = {"bought": bought, "never": never, "born": run["born"], "picked": run["picked"], "days": run["days"], "sums": sums}
page = (here / "src/page.html").read_text().replace("__DATA__", json.dumps(data, ensure_ascii=False, separators=(",", ":")))
(here / "public/index.html").write_text(page)
print(len(bought), "bought,", len(never), "never traded again,", len(page) // 1024, "KB")
