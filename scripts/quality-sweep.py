"""Looks through the held poses scripts/quality-sweep.ts recorded for what breaks.

    python scripts/quality-sweep.py <sweep clip dir> <out dir> [--worst 6] [--name <label>]

Each pose is compared with the same expression at the front (the first pose named `front`, or `front_<expression>`):

  holes      see-through spots (under half opaque) wholly enclosed by the figure that were not see-through before.
             "Deep" holes are 20 px or more from the outside; nearer ones are mostly between the tips of locks that
             something else used to stand behind.
  cracks     see-through slits open to the outside, narrower than 9 px, that were not there before.
             "Before" is asked of every layer whose mesh covers the spot: the spot is carried back along that mesh to
             the front pose; if any such layer finds itself see-through there too (within 3 px), it is that layer's own
             gap (between locks, under an arm) and not counted. A spot no mesh covers is between layers: counted.
  flipped    triangles with paint in them whose area changed sign (the mesh folded over itself).
  stretched  triangles with paint in them drawn over twice as long in some direction as at the front (lines go wide
             and soft), or squeezed under a quarter (lines pile up).

Areas are in frame pixels (of the frame the sweep was recorded at). A triangle is checked if any of the atlas texels
inside it carries paint, and counts for the share of it that does (so the areas are of paint, not of mesh); it is not
asked whether its three corners lie on paint, which leaves out most of a narrow lock's. How much of each layer's paint
lies in checked triangles is reported (summary.json `coverage`, poses.csv `paint_checked_percent`), and a layer under
95 % is named (`coverage.low`, and printed): its numbers are of part of it. What is not checked: a triangle under a
quarter of a pixel at the front, and a layer under 0.5 opacity at the front (it has nothing to be compared with).
Triangles are counted whether or not another layer covers them; a layer under 0.5 opacity at the pose is not in the
picture and left out. Writes poses.csv (every pose), summary.json (the worst poses by each measure, and the layers to
blame), and worst-<measure>.jpg (the worst poses, marked: holes red, cracks orange, flipped magenta, stretched blue,
squeezed cyan), plus sheet.jpg (every pose, small). A pose the figure was not still at when it was taken (the hold ran
out: see scripts/quality-record.ts) is listed in summary.json `not_still`.
"""

from __future__ import annotations

import csv
import json
import re
import sys
from pathlib import Path

import cv2
import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
from quality_lib import Clip, label, save_rgb  # noqa: E402

MIN_SPOT = 12  # px: smaller see-through spots are antialiasing
CRACK_WIDTH = 9  # px: a slit narrower than this, open to the outside
STRETCH = 2.0
SQUEEZE = 0.25
LOW_COVERAGE = 0.95  # a layer with less of its paint in checked triangles is named in the report
WORST_STRETCH_PAINT = 0.1  # the largest stretch is looked for among triangles at least this much paint


def expression_of(key: str) -> str:
    match = re.search(r"_(smile|open|closed)$", key)
    return match.group(1) if match else ""


def checked_triangles(clip: Clip, base: list[dict]) -> list[dict | None]:
    """Per layer, what of it is compared with the front pose `base`: its triangles with paint in them (and over a
    quarter of a pixel at the front), the share of each that is paint, and how much of the layer's paint they hold.
    None for a layer without triangles or without paint."""
    out: list[dict | None] = []
    for layer in clip.layers:
        if len(layer.tris) == 0:
            out.append(None)
            continue
        texels, paint = clip.triangle_paint(layer)
        total = clip.paint_under(layer)
        if total == 0:
            out.append(None)
            continue
        p0 = base[layer.index]["drawn"]
        m0 = np.stack([p0[layer.tris[:, 1]] - p0[layer.tris[:, 0]], p0[layer.tris[:, 2]] - p0[layer.tris[:, 0]]], axis=2)
        d0 = np.linalg.det(m0)
        pick = (paint > 0) & (np.abs(d0) > 0.5)  # under a quarter of a pixel at the front: nothing to see
        out.append({"tris": layer.tris[pick], "share": paint[pick] / np.maximum(1, texels[pick]), "m0": m0[pick], "d0": d0[pick], "paint": total,
                    "paint_checked": clip.paint_under(layer, pick) if pick.any() else 0})
    return out


def triangle_report(clip: Clip, checks: list[dict | None], base: list[dict], verts: list[dict]) -> tuple[dict, list[dict]]:
    """Per layer: the area (frame px², of paint) of triangles flipped, stretched and squeezed against `base`; and how
    much of the paint in the picture was checked."""
    total = {"flipped": 0.0, "stretched": 0.0, "squeezed": 0.0, "flipped_triangles": 0, "worst_stretch": 1.0, "paint": 0, "paint_checked": 0}
    marks = []
    by_layer = {}
    checked = {}
    for layer in clip.layers:
        v, b, check = verts[layer.index], base[layer.index], checks[layer.index]
        if check is None or v["opacity"] < 0.5:
            continue
        total["paint"] += check["paint"]
        if b["opacity"] < 0.5 or len(check["tris"]) == 0:
            checked[layer.name] = 0.0
            continue
        total["paint_checked"] += check["paint_checked"]
        checked[layer.name] = check["paint_checked"] / check["paint"]
        tris, m0, d0, share = check["tris"], check["m0"], check["d0"], check["share"]
        p1 = v["drawn"]
        m1 = np.stack([p1[tris[:, 1]] - p1[tris[:, 0]], p1[tris[:, 2]] - p1[tris[:, 0]]], axis=2)
        d1 = np.linalg.det(m1)
        sv = np.linalg.svd(m1 @ np.linalg.inv(m0), compute_uv=False)
        flipped = d1 / d0 <= 0
        stretched = ~flipped & (sv[:, 0] > STRETCH)
        squeezed = ~flipped & (sv[:, 1] < SQUEEZE)
        area = share * np.abs(d1) / 2
        front_area = share * np.abs(d0) / 2
        judged = ~flipped & (share >= WORST_STRETCH_PAINT)
        # A flipped triangle's own area is small; what it spoils is about what it covered at the front.
        row = {"flipped": float(front_area[flipped].sum()), "stretched": float(area[stretched].sum()), "squeezed": float(front_area[squeezed].sum()), "flipped_triangles": int(flipped.sum()),
               "worst_stretch": float(sv[judged, 0].max()) if judged.any() else 1.0}
        if row["flipped"] + row["stretched"] + row["squeezed"] > 0:
            by_layer[layer.name] = row
            for kind, pick in (("flipped", flipped), ("stretched", stretched), ("squeezed", squeezed)):
                for t in tris[pick]:
                    marks.append({"kind": kind, "points": p1[t]})
        for k in ("flipped", "stretched", "squeezed", "flipped_triangles"):
            total[k] += row[k]
        total["worst_stretch"] = max(total["worst_stretch"], row["worst_stretch"])
    total["layers"] = by_layer
    total["checked"] = checked
    return total, marks


def carried_back(spot: np.ndarray, box: tuple[int, int, int, int], tris: np.ndarray, now: np.ndarray, before: np.ndarray, clear_before: np.ndarray) -> tuple[int, int]:
    """Of `spot`'s pixels (a mask over `box`), how many this mesh covers, and of those how many it carries back to a
    see-through place of the front pose."""
    x0, y0, x1, y1 = box
    lo, hi = now[tris].min(axis=1), now[tris].max(axis=1)
    near = (hi[:, 0] >= x0) & (lo[:, 0] <= x1) & (hi[:, 1] >= y0) & (lo[:, 1] <= y1)
    covered = np.zeros_like(spot)
    clear = np.zeros_like(spot)
    h, w = clear_before.shape
    gx, gy = np.meshgrid(np.arange(x0, x1 + 1), np.arange(y0, y1 + 1))
    for t in tris[near]:
        d, s = now[t], before[t]
        den = (d[1, 1] - d[2, 1]) * (d[0, 0] - d[2, 0]) + (d[2, 0] - d[1, 0]) * (d[0, 1] - d[2, 1])
        if abs(den) < 1e-9:
            continue
        w0 = ((d[1, 1] - d[2, 1]) * (gx - d[2, 0]) + (d[2, 0] - d[1, 0]) * (gy - d[2, 1])) / den
        w1 = ((d[2, 1] - d[0, 1]) * (gx - d[2, 0]) + (d[0, 0] - d[2, 0]) * (gy - d[2, 1])) / den
        w2 = 1 - w0 - w1
        inside = (w0 >= 0) & (w1 >= 0) & (w2 >= 0) & spot & ~covered
        if not inside.any():
            continue
        sx = np.round(w0 * s[0, 0] + w1 * s[1, 0] + w2 * s[2, 0]).astype(int)
        sy = np.round(w0 * s[0, 1] + w1 * s[1, 1] + w2 * s[2, 1]).astype(int)
        outside = (sx < 0) | (sx >= w) | (sy < 0) | (sy >= h)
        was_clear = np.where(outside, True, clear_before[np.clip(sy, 0, h - 1), np.clip(sx, 0, w - 1)])
        covered |= inside
        clear |= inside & was_clear
    return int(covered.sum()), int(clear.sum())


def spots(clip: Clip, base: list[dict], verts: list[dict], solid_before: np.ndarray, solid: np.ndarray) -> tuple[dict, list[dict]]:
    """See-through spots that opened: enclosed holes, and slits open to the outside."""
    h, w = solid.shape
    clear_before = cv2.dilate((~solid_before).astype(np.uint8), np.ones((7, 7), np.uint8)).astype(bool)
    count, labels, stats, _ = cv2.connectedComponentsWithStats((~solid).astype(np.uint8), connectivity=4)
    candidates = []
    outside = np.zeros((h, w), dtype=bool)
    for i in range(1, count):
        x, y, bw, bh, area = stats[i]
        if x == 0 or y == 0 or x + bw == w or y + bh == h:
            outside |= labels == i
            continue
        if area < MIN_SPOT:
            continue
        candidates.append(("hole", labels[y : y + bh, x : x + bw] == i, (x, y, x + bw - 1, y + bh - 1)))
    depth = cv2.distanceTransform((~outside).astype(np.uint8), cv2.DIST_L2, 3)
    kernel = cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (CRACK_WIDTH, CRACK_WIDTH))
    closed = cv2.morphologyEx(solid.astype(np.uint8), cv2.MORPH_CLOSE, kernel).astype(bool)
    slits = closed & ~solid
    for _, mask, box in candidates:
        slits[box[1] : box[3] + 1, box[0] : box[2] + 1] &= ~mask
    count, labels, stats, _ = cv2.connectedComponentsWithStats(slits.astype(np.uint8), connectivity=8)
    for i in range(1, count):
        x, y, bw, bh, area = stats[i]
        # A slit is long for its area; the notches closing fills at every concave corner of the outline are not.
        if area < MIN_SPOT * 2 or max(bw, bh) < 14:
            continue
        candidates.append(("crack", labels[y : y + bh, x : x + bw] == i, (x, y, x + bw - 1, y + bh - 1)))
    total = {"hole": 0, "crack": 0, "holes": 0, "cracks": 0, "own_gaps": 0, "deep_hole": 0}
    found = []
    visible = [layer for layer in clip.layers if verts[layer.index]["opacity"] >= 0.5 and len(layer.tris)]
    for kind, mask, box in candidates:
        area = int(mask.sum())
        own = False
        covered_most = 0
        for layer in visible:
            covered, clear = carried_back(mask, box, layer.tris, verts[layer.index]["drawn"], base[layer.index]["drawn"], clear_before)
            covered_most = max(covered_most, covered)
            if covered >= 0.5 * area and clear >= 0.5 * covered:
                own = True
                break
        if own:
            total["own_gaps"] += 1
            continue
        total[kind] += area
        total[kind + "s"] += 1
        deep = kind == "hole" and float(depth[box[1] : box[3] + 1, box[0] : box[2] + 1][mask].min()) >= 20
        if deep:
            total["deep_hole"] += area
        found.append({"kind": kind, "box": box, "mask": mask, "area": area, "between_layers": covered_most < 0.5 * area, "deep": deep})
    return total, found


def mark(picture: np.ndarray, found: list[dict], marks: list[dict]) -> np.ndarray:
    out = picture.copy()
    colours = {"flipped": (255, 0, 255), "stretched": (40, 90, 255), "squeezed": (0, 200, 220)}
    overlay = out.copy()
    for m in marks:
        cv2.fillPoly(overlay, [np.round(m["points"]).astype(np.int32)], colours[m["kind"]], cv2.LINE_AA)
    out = cv2.addWeighted(overlay, 0.45, out, 0.55, 0)
    for m in marks:
        if m["kind"] == "flipped":
            cv2.polylines(out, [np.round(m["points"]).astype(np.int32)], True, colours["flipped"], 1, cv2.LINE_AA)
    for spot in found:
        x0, y0, x1, y1 = spot["box"]
        colour = (255, 0, 0) if spot["kind"] == "hole" else (255, 140, 0)
        region = out[y0 : y1 + 1, x0 : x1 + 1]
        region[spot["mask"]] = colour
        cv2.rectangle(out, (x0 - 8, y0 - 8), (x1 + 8, y1 + 8), colour, 2)
    return out


def main() -> None:
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    options = {sys.argv[i]: sys.argv[i + 1] for i in range(len(sys.argv) - 1) if sys.argv[i].startswith("--")}
    args = [a for a in args if a not in options.values()]
    clip, out = Clip(args[0]), Path(args[1])
    worst = int(options.get("--worst", 6))
    name = options.get("--name", "")
    out.mkdir(parents=True, exist_ok=True)
    keys = clip.keys()
    bases = {}
    for key, frame in keys.items():
        if key == "front" or key.startswith("front_"):
            verts = clip.verts(frame)
            bases[expression_of(key) if key != "front" else ""] = (verts, clip.rgba(frame)[..., 3] >= 128, checked_triangles(clip, verts))
    if "" not in bases:
        raise SystemExit("no pose named front")
    rows = []
    coverage: dict[str, dict] = {}
    not_still = []
    marked: dict[str, tuple] = {}
    thumbs = []
    for key, frame in keys.items():
        verts = clip.verts(frame)
        rgba = clip.rgba(frame)
        base_verts, base_solid, checks = bases.get(expression_of(key), bases[""])
        triangles, marks = triangle_report(clip, checks, base_verts, verts)
        opened, found = spots(clip, base_verts, verts, base_solid, rgba[..., 3] >= 128)
        drawn = clip.frames[frame - 1]["drawn"]
        held = clip.frames[frame - 1].get("held")
        if held is not None and not held["still"]:
            not_still.append({"pose": key, "moved_px": held["moved"]})
        for layer_name, share in triangles["checked"].items():
            entry = coverage.setdefault(layer_name, {"layer": layer_name, "paint_texels": checks[clip.by_name[layer_name].index]["paint"], "checked_share": 1.0, "poses_in_picture": 0, "poses_not_checked": 0})
            entry["poses_in_picture"] += 1
            entry["poses_not_checked"] += share == 0
            if share > 0:
                entry["checked_share"] = min(entry["checked_share"], share)
        row = {"pose": key, "frame": frame, "headYaw": round(drawn["headYaw"], 3), "headPitch": round(drawn["headPitch"], 3), "headRoll": round(drawn["headRoll"], 3), "expression": expression_of(key),
               "still": "" if held is None else int(held["still"]), "paint_checked_percent": round(100 * triangles["paint_checked"] / max(1, triangles["paint"]), 2),
               "hole_px": opened["hole"], "deep_hole_px": opened["deep_hole"], "holes": opened["holes"], "crack_px": opened["crack"], "cracks": opened["cracks"], "own_gaps_left_out": opened["own_gaps"],
               "flipped_px": round(triangles["flipped"], 1), "flipped_triangles": triangles["flipped_triangles"], "stretched_px": round(triangles["stretched"], 1), "squeezed_px": round(triangles["squeezed"], 1),
               "worst_stretch": round(triangles["worst_stretch"], 2), "layers": triangles["layers"]}
        rows.append(row)
        marked[key] = (frame, found, marks)
        thumbs.append(label(cv2.resize(clip.on_white(frame), (216, 216), interpolation=cv2.INTER_AREA), key.replace("headYaw", ""), at=(4, 12), scale=0.32))
    measures = ["hole_px", "deep_hole_px", "crack_px", "flipped_px", "stretched_px", "squeezed_px"]
    with (out / "poses.csv").open("w", newline="") as f:
        writer = csv.writer(f)
        header = [k for k in rows[0] if k != "layers"] + ["layers_to_blame"]
        writer.writerow(header)
        for row in rows:
            blame = sorted(row["layers"].items(), key=lambda kv: -(kv[1]["flipped"] + kv[1]["stretched"] + kv[1]["squeezed"]))[:4]
            writer.writerow([row[k] for k in header[:-1]] + ["; ".join(f"{n} (flipped {v['flipped']:.0f}, stretched {v['stretched']:.0f}, squeezed {v['squeezed']:.0f})" for n, v in blame)])
    for entry in coverage.values():
        if entry["poses_not_checked"] == entry["poses_in_picture"]:
            entry["checked_share"] = 0.0
        entry["checked_share"] = round(entry["checked_share"], 4)
    low = sorted((e for e in coverage.values() if e["checked_share"] < LOW_COVERAGE or e["poses_not_checked"] > 0), key=lambda e: e["checked_share"])
    paint = sum(e["paint_texels"] for e in coverage.values())
    summary: dict = {"name": name, "poses": len(rows), "view": clip.view, "package": clip.meta["package"], "recorded": clip.meta.get("recorded"),
                     "thresholds": {"min_spot_px": MIN_SPOT, "crack_width_px": CRACK_WIDTH, "stretch": STRETCH, "squeeze": SQUEEZE, "low_coverage": LOW_COVERAGE, "worst_stretch_paint": WORST_STRETCH_PAINT},
                     "not_still": not_still,
                     "coverage": {"rule": "a triangle is checked if any atlas texel inside it carries paint (alpha >= 128), and counts for the share of it that does; checked_share is the layer's paint lying in checked triangles, the least over the poses it was checked at",
                                  "paint_checked_share": round(sum(e["paint_texels"] * e["checked_share"] for e in coverage.values()) / max(1, paint), 4),
                                  "least": min((e["checked_share"] for e in coverage.values()), default=None),
                                  "low": low, "layers": sorted(coverage.values(), key=lambda e: e["layer"])},
                     "measures": {}}
    for measure in measures:
        values = np.array([row[measure] for row in rows], dtype=float)
        ranked = sorted(rows, key=lambda row: -row[measure])[:worst]
        blame: dict[str, float] = {}
        kind = "hole" if measure == "deep_hole_px" else measure.split("_")[0]
        if kind in ("flipped", "stretched", "squeezed"):
            for row in rows:
                for layer, v in row["layers"].items():
                    blame[layer] = blame.get(layer, 0) + v[kind]
        summary["measures"][measure] = {
            "poses_affected": int((values > 0).sum()), "median": float(np.median(values)), "p90": float(np.percentile(values, 90)), "max": float(values.max()),
            "worst": [{"pose": row["pose"], "value": row[measure]} for row in ranked if row[measure] > 0],
            "layers_to_blame": [{"layer": k, "px_over_all_poses": round(v, 1)} for k, v in sorted(blame.items(), key=lambda kv: -kv[1])[:8] if v > 0],
        }
        tiles = []
        for row in ranked:
            if row[measure] <= 0:
                continue
            frame, found, marks = marked[row["pose"]]
            keep_marks = [m for m in marks if m["kind"] == kind]
            keep_found = [s for s in found if s["kind"] == kind and (measure != "deep_hole_px" or s["deep"])]
            picture = mark(clip.on_white(frame), keep_found, keep_marks)
            tiles.append(label(cv2.resize(picture, (720, 720), interpolation=cv2.INTER_AREA), f"{row['pose']}  {measure} {row[measure]:.0f}", scale=0.6))
        if tiles:
            while len(tiles) % 3:
                tiles.append(np.full_like(tiles[0], 255))
            save_rgb(out / f"worst-{measure[:-3].replace('_', '-')}.jpg", np.vstack([np.hstack(tiles[i : i + 3]) for i in range(0, len(tiles), 3)]), 85)
    columns = 14
    while len(thumbs) % columns:
        thumbs.append(np.full_like(thumbs[0], 255))
    save_rgb(out / "sheet.jpg", np.vstack([np.hstack(thumbs[i : i + columns]) for i in range(0, len(thumbs), columns)]), 80)
    (out / "summary.json").write_text(json.dumps(summary, ensure_ascii=False, indent=1))
    cover = summary["coverage"]
    print(f"paint checked for flipped and stretched triangles: {100 * cover['paint_checked_share']:.1f} % of {len(coverage)} layers' paint, the least of a layer {100 * (cover['least'] or 0):.1f} %")
    for entry in low:
        print(f"  ! {entry['layer']}: {100 * entry['checked_share']:.1f} % of its paint checked" + (f", not checked at {entry['poses_not_checked']} of the {entry['poses_in_picture']} poses it is in (hidden at the front)" if entry["poses_not_checked"] else ""))
    if not_still:
        print(f"  ! not still when taken, at {len(not_still)} of {len(rows)} poses (the most moved {max(p['moved_px'] for p in not_still)} px): {', '.join(p['pose'] for p in not_still[:8])}{' …' if len(not_still) > 8 else ''}")
    for measure in measures:
        m = summary["measures"][measure]
        print(f"{measure}: {m['poses_affected']}/{len(rows)} poses, median {m['median']:.0f}, p90 {m['p90']:.0f}, max {m['max']:.0f}" + (f" at {m['worst'][0]['pose']}" if m["worst"] else ""))


if __name__ == "__main__":
    main()
