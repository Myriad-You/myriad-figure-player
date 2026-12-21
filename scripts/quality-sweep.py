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
  flipped    triangles under paint whose area changed sign (the mesh folded over itself).
  stretched  triangles under paint drawn over twice as long in some direction as at the front (lines go wide and
             soft), or squeezed under a quarter (lines pile up).

Areas are in frame pixels (of the frame the sweep was recorded at). Triangles are counted whether or not another
layer covers them; a layer under 0.5 opacity at the pose is left out. Writes poses.csv (every pose), summary.json
(the worst poses by each measure, and the layers to blame), and worst-<measure>.jpg (the worst poses, marked: holes
red, cracks orange, flipped magenta, stretched blue, squeezed cyan), plus sheet.jpg (every pose, small).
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


def expression_of(key: str) -> str:
    match = re.search(r"_(smile|open|closed)$", key)
    return match.group(1) if match else ""


def triangle_report(clip: Clip, painted: list[np.ndarray], base: list[dict], verts: list[dict]) -> tuple[dict, list[dict]]:
    """Per layer: the area (frame px², as drawn) of triangles flipped, stretched and squeezed against `base`."""
    total = {"flipped": 0.0, "stretched": 0.0, "squeezed": 0.0, "flipped_triangles": 0, "worst_stretch": 1.0}
    marks = []
    by_layer = {}
    for layer in clip.layers:
        v, b = verts[layer.index], base[layer.index]
        if v["opacity"] < 0.5 or b["opacity"] < 0.5 or len(layer.tris) == 0:
            continue
        tris = layer.tris[painted[layer.index][layer.tris].all(axis=1)]
        if len(tris) == 0:
            continue
        p0, p1 = b["drawn"], v["drawn"]
        m0 = np.stack([p0[tris[:, 1]] - p0[tris[:, 0]], p0[tris[:, 2]] - p0[tris[:, 0]]], axis=2)
        m1 = np.stack([p1[tris[:, 1]] - p1[tris[:, 0]], p1[tris[:, 2]] - p1[tris[:, 0]]], axis=2)
        d0, d1 = np.linalg.det(m0), np.linalg.det(m1)
        ok = np.abs(d0) > 0.5  # under a quarter of a pixel at the front: nothing to see
        if not ok.any():
            continue
        tris, m0, m1, d0, d1 = tris[ok], m0[ok], m1[ok], d0[ok], d1[ok]
        sv = np.linalg.svd(m1 @ np.linalg.inv(m0), compute_uv=False)
        flipped = d1 / d0 <= 0
        stretched = ~flipped & (sv[:, 0] > STRETCH)
        squeezed = ~flipped & (sv[:, 1] < SQUEEZE)
        area = np.abs(d1) / 2
        # A flipped triangle's own area is small; what it spoils is about what it covered at the front.
        row = {"flipped": float((np.abs(d0[flipped]) / 2).sum()), "stretched": float(area[stretched].sum()), "squeezed": float((np.abs(d0[squeezed]) / 2).sum()), "flipped_triangles": int(flipped.sum()),
               "worst_stretch": float(sv[~flipped, 0].max()) if (~flipped).any() else 1.0}
        if row["flipped"] + row["stretched"] + row["squeezed"] > 0:
            by_layer[layer.name] = row
            for kind, pick in (("flipped", flipped), ("stretched", stretched), ("squeezed", squeezed)):
                for t in tris[pick]:
                    marks.append({"kind": kind, "points": p1[t]})
        for k in ("flipped", "stretched", "squeezed", "flipped_triangles"):
            total[k] += row[k]
        total["worst_stretch"] = max(total["worst_stretch"], row["worst_stretch"])
    total["layers"] = by_layer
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


def spots(clip: Clip, painted: list[np.ndarray], base: list[dict], verts: list[dict], solid_before: np.ndarray, solid: np.ndarray) -> tuple[dict, list[dict]]:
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
    painted = [clip.painted(layer) for layer in clip.layers]
    bases = {}
    for key, frame in keys.items():
        if key == "front" or key.startswith("front_"):
            bases[expression_of(key) if key != "front" else ""] = (clip.verts(frame), clip.rgba(frame)[..., 3] >= 128)
    if "" not in bases:
        raise SystemExit("no pose named front")
    rows = []
    marked: dict[str, tuple] = {}
    thumbs = []
    for key, frame in keys.items():
        verts = clip.verts(frame)
        rgba = clip.rgba(frame)
        base_verts, base_solid = bases.get(expression_of(key), bases[""])
        triangles, marks = triangle_report(clip, painted, base_verts, verts)
        opened, found = spots(clip, painted, base_verts, verts, base_solid, rgba[..., 3] >= 128)
        drawn = clip.frames[frame - 1]["drawn"]
        row = {"pose": key, "frame": frame, "headYaw": round(drawn["headYaw"], 3), "headPitch": round(drawn["headPitch"], 3), "headRoll": round(drawn["headRoll"], 3), "expression": expression_of(key),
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
    summary: dict = {"name": name, "poses": len(rows), "view": clip.view, "package": clip.meta["package"], "thresholds": {"min_spot_px": MIN_SPOT, "crack_width_px": CRACK_WIDTH, "stretch": STRETCH, "squeeze": SQUEEZE}, "measures": {}}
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
    for measure in measures:
        m = summary["measures"][measure]
        print(f"{measure}: {m['poses_affected']}/{len(rows)} poses, median {m['median']:.0f}, p90 {m['p90']:.0f}, max {m['max']:.0f}" + (f" at {m['worst'][0]['pose']}" if m["worst"] else ""))


if __name__ == "__main__":
    main()
