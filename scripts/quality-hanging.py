"""How what hangs swings: the measurements scripts/quality-measure.py makes of a sudden stop and of a tilt, and beside
them how far each thing swings at all, from the same clips recorded twice: as they are, and with physics off.

    python scripts/quality-hanging.py <record dir> <out.json> [--still <record dir, physics off>] [--head-width <px>]
        [--name <label>] [--csv <out.csv>]

<record dir> holds clips' folders as scripts/quality-record.ts or scripts/quality-sim.ts leave them (verts/ and
clip.json are all that is read): any of stop, stop-roll, stop-long, stop-roll-long, yaw, roll, sway, sway-body, air,
demo (scripts/quality-hang-clips.ts). With physics off every
vertex is where the pose alone carries it that frame, so `tip − tip (physics off)` is the swing itself: its largest
size over a clip is the "peak swing" a retuning is to keep. For a tilt the swing ends where the thing hangs, so its
largest size is also given from where it ends up.

Everything is in frame pixels. `--csv`: one row per clip, event and thing, for laying two runs side by side.
"""

from __future__ import annotations

import csv
import importlib.util
import json
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
from quality_lib import Clip  # noqa: E402

_spec = importlib.util.spec_from_file_location("quality_measure", Path(__file__).parent / "quality-measure.py")
qm = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(qm)

STOPS = {"stop": "headYaw", "stop-roll": "headRoll", "stop-long": "headYaw", "stop-roll-long": "headRoll", "yaw": "headYaw", "roll": "headRoll", "demo": None}
SWAYS = ("sway", "sway-body", "air", "stop", "stop-roll", "stop-long", "stop-roll-long", "yaw", "roll", "demo")


def still_at_end(clip: Clip, events: list) -> None:
    """Marks, for each thing of each event, whether it was still when its hold ended.

    quality-measure.py says of each whether it was at rest when its hold ended (`settled`; if not, it has no settling
    frame, travel, lag or overshoots). On top of that, stricter: `hold_end_range_px`, how far the tip moved over the
    hold's last 10 frames (either axis); `settled_in_hold`, that it was at rest, that this is under half a pixel and
    that it settled at least 10 frames before the hold ended.
    """
    _, series = qm.track_hanging(clip)
    keys = clip.keys()
    for event in events:
        end = keys[event["to"]] - 1
        for thing in event["things"]:
            tail = series[thing["name"]][end - 9 : end + 1, :2]
            moved = float(np.nanmax(np.ptp(tail, axis=0))) if len(tail) else 0.0
            thing["hold_end_range_px"] = moved
            frames = thing.get("settle_frames")
            thing["settled_in_hold"] = bool(thing.get("settled", True) and moved < 0.5 and frames is not None and frames <= event["hold_frames"] - 10)


def painted_tilt(clip: Clip) -> dict:
    """quality-measure.py's tilt (measure_roll) with every layer's probes on its painted vertices only.

    quality-measure.py probes a hair layer by its whole mesh, painted or not: a layer that holds one lock in a wide
    box has its tip averaged over the box's whole bottom row, most of it bare cells that the lock's swing hardly
    reaches, so a lock that hangs straight down reads as following the head. This reads the lock itself.
    """
    original = qm.track_hanging

    def painted_track(c: Clip):
        plan = []
        for layer in qm.hanging_layers(c):
            for name, roots, middle, tips in qm.probes(layer, c.painted(layer), 3 if layer.role == "back-hair" else 1):
                plan.append((name, layer, roots, middle, tips))
        n = c.n()
        series = {name: np.full((n, 8), np.nan) for name, *_ in plan}
        for i in range(n):
            verts = c.verts(i + 1)
            for name, layer, roots, middle, tips in plan:
                v = verts[layer.index]
                base = v["base"][tips].mean(axis=0) if v["base"] is not None else (np.nan, np.nan)
                series[name][i] = (*v["drawn"][tips].mean(axis=0), *v["drawn"][roots].mean(axis=0), *base, *v["drawn"][middle].mean(axis=0))
        info = [{"name": name, "layer": layer.name, "role": layer.role, "length": float(np.linalg.norm(layer.rest[tips].mean(axis=0) - layer.rest[roots].mean(axis=0)) * c.view["scale"]),
                 "visible": True, "tip_in_frame": True} for name, layer, roots, middle, tips in plan]
        return info, series

    qm.track_hanging = painted_track
    try:
        return qm.measure_roll(clip)
    finally:
        qm.track_hanging = original


def swing(clip: Clip, still: Clip) -> dict:
    """Per thing: the largest distance between its tip and where the pose alone carries it, and when."""
    info, on = qm.track_hanging(clip)
    _, off = qm.track_hanging(still)
    out = {}
    for item in info:
        if not item["visible"]:
            continue
        a, b = on[item["name"]], off[item["name"]]
        n = min(len(a), len(b))
        d = a[:n, :2] - b[:n, :2]
        size = np.hypot(d[:, 0], d[:, 1])
        if np.isnan(size).all():
            continue
        end = d[-10:].mean(axis=0)
        from_end = np.hypot(d[:, 0] - end[0], d[:, 1] - end[1])
        out[item["name"]] = {
            "role": item["role"], "length": item["length"], "tip_in_frame": item["tip_in_frame"],
            "peak_px": float(np.nanmax(size)), "peak_frame": int(np.nanargmax(size)) + 1, "peak_x_px": float(np.nanmax(np.abs(d[:, 0]))),
            "rms_px": float(np.sqrt(np.nanmean(size ** 2))),
            "at_end_px": float(np.hypot(*end)), "peak_from_end_px": float(np.nanmax(from_end)),
            # Whether it is still moving at the end: the largest step between frames over the last half second.
            "end_jitter_px": float(np.nanmax(np.hypot(*(np.diff(d[-15:], axis=0).T)))) if n > 16 else 0.0,
        }
    return out


def main() -> None:
    argv = sys.argv[1:]
    options = {argv[i]: argv[i + 1] for i in range(len(argv) - 1) if argv[i].startswith("--")}
    args = [a for a in argv if not a.startswith("--") and a not in options.values()]
    root, out_path = Path(args[0]), Path(args[1])
    still_root = Path(options["--still"]) if "--still" in options else None
    if "--head-width" not in options:
        raise SystemExit("quality-hanging: --head-width <px> is needed (scripts/quality-measure.py's head_width of the same figure)")
    head_width = float(options["--head-width"])
    name = options.get("--name", root.name)
    result: dict = {"name": name, "head_width": head_width, "clips": {}}
    for clip_name in sorted({*STOPS, *SWAYS}):
        if not (root / clip_name / "clip.json").exists():
            continue
        clip = Clip(root / clip_name)
        entry: dict = {"fps": clip.fps, "frames": clip.n()}
        if clip_name in STOPS:
            axes = [STOPS[clip_name]] if STOPS[clip_name] else ["headYaw", "headRoll"]
            entry["events"] = [event for axis in axes for event in qm.measure_stop(clip, axis, None, name, head_width)["events"]]
            still_at_end(clip, entry["events"])
        if clip_name in ("roll", "demo"):
            entry["tilt"] = qm.measure_roll(clip)
            entry["tilt_painted"] = painted_tilt(clip)
        if still_root and (still_root / clip_name / "clip.json").exists():
            entry["swing"] = swing(clip, Clip(still_root / clip_name))
        result["clips"][clip_name] = entry
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(result, ensure_ascii=False, indent=1, default=lambda o: o.tolist() if hasattr(o, "tolist") else str(o)))
    if "--csv" in options:
        with open(options["--csv"], "w", newline="") as f:
            w = csv.writer(f)
            w.writerow(["figure", "clip", "event", "thing", "role", "length_px", "lag_frames", "overshoots", "overshoot_px", "swings", "settle_frames", "settled_in_hold", "peak_after_stop_px", "peak_swing_px", "swing_rms_px", "swing_at_end_px", "end_jitter_px", "follows_head", "lower_half_follows_head"])
            for clip_name, entry in result["clips"].items():
                sw = entry.get("swing", {})
                def r(value, digits=2):
                    return "" if value is None else round(value, digits)
                for event in entry.get("events", []):
                    for t in event["things"]:
                        s = sw.get(t["name"], {})
                        w.writerow([name, clip_name, event["to"], t["name"], t["role"], round(t["length"], 1), t.get("lag_frames", ""), r(t["overshoots"]), r(t["overshoot_px"]), r(t["swings"]), t["settle"], int(t["settled_in_hold"]), r(t["peak_after_stop"]), "", "", "", "", "", ""])
                for thing, s in sw.items():
                    w.writerow([name, clip_name, "(whole clip)", thing, s["role"], round(s["length"], 1), "", "", "", "", "", "", "", round(s["peak_px"], 2), round(s["rms_px"], 2), round(s["at_end_px"], 2), round(s["end_jitter_px"], 3), "", ""])
                for key, tilt in entry.get("tilt", {}).items():
                    for t in tilt["things"]:
                        w.writerow([name, clip_name, key, t["name"], t["role"], round(t["length"], 1), "", "", "", "", "", "", "", "", "", "", "", round(t["follows_head"], 3), round(t["lower_half_follows_head"], 3)])
    print(f"{name}: {out_path}")


if __name__ == "__main__":
    main()
