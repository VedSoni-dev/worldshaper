#!/usr/bin/env python3
"""Draws the wild valley's plant census over days as small multiples, from the CSVs the ws-sim `valley` test writes.

    VALLEY_DAYS=100 VALLEY_LABEL=after scripts/cargo-lock.sh test --release -p ws-sim --test valley -- --ignored --nocapture
    python3 docs/build/valley_curves.py before after        # labels of target/valley_<label>.csv; writes docs/build/valley_curves.svg

One panel per plant kind (the fourteen most common, then everything else added up), one line per run, each panel on
its own scale starting at zero. Prints the same numbers as a table."""
import csv, os, sys
ROOT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..")
labels = sys.argv[1:] or ["before", "after"]
COL = ["#eb6834", "#2a78d6", "#1baf7a"]            # validated categorical slots 2, 1, 3 of the dataviz reference palette
INK, MUTED, GRID, SURF = "#0b0b0b", "#52514e", "#e4e3df", "#fcfcfb"

def load(label):
    rows = list(csv.reader(open(os.path.join(ROOT, "target", f"valley_{label}.csv"))))
    return {k: [int(r[i]) for r in rows[1:]] for i, k in enumerate(rows[0])}
runs = [load(l) for l in labels]
days = max(len(r["day"]) for r in runs) - 1
kinds = sorted({k for r in runs for k in r if k != "day"}, key=lambda k: -max(max(r.get(k, [0])) for r in runs))
top, rest = kinds[:14], kinds[14:]
panels = [(k, [r.get(k, [0] * (days + 1)) for r in runs]) for k in top]
panels.append((f"all {len(rest)} other kinds", [[sum(r.get(k, [0] * (days + 1))[d] for k in rest) for d in range(len(r["day"]))] for r in runs]))

W, H, PW, PH, cols = 1180, 0, 210, 110, 5
rowsn = (len(panels) + cols - 1) // cols
H = 70 + rowsn * (PH + 58)
o = [f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {W} {H}" width="{W}" height="{H}" font-family="system-ui, sans-serif">',
     f'<rect width="{W}" height="{H}" fill="{SURF}"/>',
     f'<text x="24" y="30" font-size="16" font-weight="600" fill="{INK}">Wild valley, plants in the loaded area, day 0 to {days}</text>']
x = 24
for i, l in enumerate(labels):
    o.append(f'<line x1="{x}" y1="48" x2="{x + 22}" y2="48" stroke="{COL[i]}" stroke-width="2"/><text x="{x + 28}" y="52" font-size="12" fill="{MUTED}">{l}</text>'); x += 46 + 7 * len(l)
for n, (name, series) in enumerate(panels):
    px, py = 24 + (n % cols) * (PW + 22), 84 + (n // cols) * (PH + 58)
    top_v = max(1, max(max(s) for s in series)); top_v = top_v * 1.08
    o.append(f'<text x="{px}" y="{py - 8}" font-size="12" font-weight="600" fill="{INK}">{name.replace("_", " ")}</text>')
    for g in (0, 0.5, 1):
        gy = py + PH - g * PH / 1.08
        o.append(f'<line x1="{px}" y1="{gy:.1f}" x2="{px + PW}" y2="{gy:.1f}" stroke="{GRID}" stroke-width="1"/>')
    o.append(f'<text x="{px + PW}" y="{py + 10}" font-size="10" text-anchor="end" fill="{MUTED}">{int(top_v / 1.08):,}</text>')
    o.append(f'<text x="{px}" y="{py + PH + 13}" font-size="10" fill="{MUTED}">day 0</text><text x="{px + PW}" y="{py + PH + 13}" font-size="10" text-anchor="end" fill="{MUTED}">{days}</text>')
    for i, s in enumerate(series):
        pts = " ".join(f"{px + d * PW / max(1, days):.1f},{py + PH - v * PH / top_v:.1f}" for d, v in enumerate(s))
        o.append(f'<polyline points="{pts}" fill="none" stroke="{COL[i]}" stroke-width="2" stroke-linejoin="round"/>')
        o.append(f'<text x="{px + (0 if i == 0 else PW)}" y="{py + PH + 27}" font-size="10" text-anchor="{"start" if i == 0 else "end"}" fill="{MUTED}">{labels[i]}: {s[0]:,} to {s[-1]:,}</text>')
o.append("</svg>")
open(os.path.join(ROOT, "docs", "build", "valley_curves.svg"), "w").write("\n".join(o))

def at(s, d): return s[min(d, len(s) - 1)]
print(f"{'kind':<24}" + "".join(f"{l + ' d0':>12}{'d10':>8}{'d50':>8}{'d' + str(days):>8}" for l in labels))
for name, series in panels:
    print(f"{name:<24}" + "".join(f"{at(s, 0):>12,}{at(s, 10):>8,}{at(s, 50):>8,}{s[-1]:>8,}" for s in series))
tot = [[sum(r[k][d] for k in r if k != "day") for d in range(len(r["day"]))] for r in runs]
print(f"{'ALL':<24}" + "".join(f"{at(s, 0):>12,}{at(s, 10):>8,}{at(s, 50):>8,}{s[-1]:>8,}" for s in tot))
