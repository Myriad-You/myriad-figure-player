"""Two of scripts/quality-hang-sweep.ts's files, before and after a change to how things hang.

    python3 scripts/quality-hang-compare.py <before.json> <after.json> [--csv out.csv] [--worst 10]

A swing is out of bounds when it is not within 15 % of what it was; where it was under 2 px, when it changed by 2 px.
"""
import csv, json, sys

args = sys.argv[1:]
a, b = (json.load(open(p)) for p in args[:2])
worst = int(args[args.index("--worst") + 1]) if "--worst" in args else 10
rows = []
for kind in ("steady", "moves"):
    for x, y in zip(a[kind], b[kind]):
        label = f"{x['axis']} ±{x['size']} {x['period']} s" if kind == "steady" else x["name"]
        assert label == (f"{y['axis']} ±{y['size']} {y['period']} s" if kind == "steady" else y["name"])
        # After a stop a thing rests where it hangs, not where the pose alone puts it: its swing is about that.
        seen = "fromRest" if kind == "moves" else "peak"
        for name, p in x[seen].items():
            q = y[seen][name]
            out = abs(q - p) > 2 if p < 2 else not 0.85 <= q / p <= 1.15
            rows.append((kind, label, name, p, q, q / p if p >= 2 else None, out))
bad = [r for r in rows if r[6]]
print(f"{len(rows)} swings, {len(bad)} out of bounds")
for kind, label, name, p, q, ratio, out in sorted(rows, key=lambda r: -abs((r[5] or 1) - 1) if r[5] else -abs(r[4] - r[3]) / 100)[:worst]:
    print(f"  {'!' if out else ' '} {label:26s} {name[:34]:34s} {p:7.1f} -> {q:7.1f}" + (f"  x{ratio:.2f}" if ratio else ""))
print("still after a stop, frames (2 px / 1.5 px):")
for x, y in zip(a["moves"], b["moves"]):
    for name in x["peak"]:
        if max(x["peak"][name], y["peak"][name]) >= 2:
            print(f"    {x['name']:10s} {name[:34]:34s} {x['still2'][name]:3d}/{x['still15'][name]:3d} -> {y['still2'][name]:3d}/{y['still15'][name]:3d}   from rest {x['fromRest'][name]:.1f} -> {y['fromRest'][name]:.1f}, from pose {x['peak'][name]:.1f} -> {y['peak'][name]:.1f}")
if "--csv" in args:
    with open(args[args.index("--csv") + 1], "w", newline="") as f:
        w = csv.writer(f)
        w.writerow(["kind", "move", "thing", "before_px", "after_px", "ratio", "out_of_bounds"])
        w.writerows((k, l, n, round(p, 2), round(q, 2), "" if r is None else round(r, 3), int(o)) for k, l, n, p, q, r, o in rows)
