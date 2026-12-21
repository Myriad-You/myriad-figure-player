"""The quality scripts checked on made-up recordings whose right answers are known.

    python scripts/quality-selftest.py

Each check builds the smallest recording that shows one way the measuring went wrong before, shows the rule from
before getting it wrong (those rules are kept here, or in the scripts under a name that says so, only for that), and
asserts what the scripts say now. Nothing is drawn by the player: the recordings are written straight in the format
scripts/quality-record.ts writes. Needs what the scripts need (numpy, opencv-python). scripts/quality.test.ts runs it
with the rest of the tests when $QUALITY_PYTHON (or python3) has them.
"""

from __future__ import annotations

import importlib.util
import json
import math
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).parent
sys.path.insert(0, str(HERE))

import cv2  # noqa: E402
import numpy as np  # noqa: E402
from quality_lib import Clip  # noqa: E402


def load(name: str):
    spec = importlib.util.spec_from_file_location(name.replace("-", "_"), HERE / f"{name}.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


measure = load("quality-measure")
sweep = load("quality-sweep")

SIZE = 480


# ---------------------------------------------------------------------------------------------------------------------
# Made-up recordings
# ---------------------------------------------------------------------------------------------------------------------

def strip(x0: float, y0: float = 300, columns: int = 1, rows: int = 10, cell: float = 10, across: float | None = None) -> tuple[np.ndarray, np.ndarray]:
    """A mesh hanging down from (x0, y0): (columns + 1) × (rows + 1) vertices, row by row; cells `across` × `cell`."""
    points = np.array([[x0 + c * (across or cell), y0 + r * cell] for r in range(rows + 1) for c in range(columns + 1)], dtype=np.float64)
    tris = []
    for r in range(rows):
        for c in range(columns):
            tl = r * (columns + 1) + c
            tr, bl = tl + 1, tl + columns + 1
            tris += [[tl, tr, bl], [tr, bl + 1, bl]]
    return points, np.array(tris)


def write_clip(folder: Path, layers: list[dict], frames: list[dict], package: Path | None = None) -> Clip:
    """A recording as scripts/quality-record.ts writes it. A layer: name, role, rest (n, 2), tris, and optionally side
    and uv. A frame: asked, drawn, optionally key, verts (one (n, 2) per layer; default: at rest), and for a key frame
    `solos` {layer name: (mask, colour)}, `seen` {layer name: mask} and `picture` (RGBA)."""
    (folder / "static").mkdir(parents=True, exist_ok=True)
    (folder / "verts").mkdir(exist_ok=True)
    (folder / "frames").mkdir(exist_ok=True)
    np.concatenate([layer["rest"].ravel() for layer in layers]).astype(np.float32).tofile(folder / "static/rest.f32")
    np.concatenate([layer.get("uv", np.zeros_like(layer["rest"])).ravel() for layer in layers]).astype(np.float32).tofile(folder / "static/uv.f32")
    np.concatenate([layer["tris"].ravel() for layer in layers]).astype(np.uint16).tofile(folder / "static/indices.u16")
    records = []
    for i, frame in enumerate(frames):
        number = i + 1
        record = {"frame": number, "t": number / 30, "asked": frame.get("asked", {}), "drawn": frame.get("drawn", frame.get("asked", {})), "posture": {}}
        blob = []
        for at, layer in enumerate(layers):
            blob.append(np.array([frame.get("opacity", {}).get(layer["name"], 1.0)], dtype=np.float32))
            blob.append((frame["verts"][at] if "verts" in frame else layer["rest"]).astype(np.float32).ravel())
        np.concatenate(blob).tofile(folder / f"verts/{number:04d}.f32")
        if "key" in frame:
            record["key"] = frame["key"]
            if "held" in frame:
                record["held"] = frame["held"]
        if "picture" in frame:
            cv2.imwrite(str(folder / f"frames/{number:04d}.png"), cv2.cvtColor(frame["picture"], cv2.COLOR_RGBA2BGRA))
        if "solos" in frame:
            record["solos"] = []
            (folder / f"solo/{number:04d}").mkdir(parents=True, exist_ok=True)
            for at, layer in enumerate(layers):
                if layer["name"] not in frame["solos"]:
                    continue
                mask, colour = frame["solos"][layer["name"]]
                ys, xs = np.nonzero(mask)
                x0, y0, x1, y1 = xs.min(), ys.min(), xs.max(), ys.max()
                crop = np.zeros((y1 - y0 + 1, x1 - x0 + 1, 4), dtype=np.uint8)
                crop[mask[y0 : y1 + 1, x0 : x1 + 1]] = (*colour, 255)
                file = f"solo/{number:04d}/{at:03d}.png"
                cv2.imwrite(str(folder / file), cv2.cvtColor(crop, cv2.COLOR_RGBA2BGRA))
                solo = {"layer": at, "name": layer["name"], "x": int(x0), "y": int(y0), "width": int(x1 - x0 + 1), "height": int(y1 - y0 + 1), "pixels": int(mask.sum()), "file": file}
                if "seen" in frame:
                    seen = frame["seen"].get(layer["name"], mask)
                    seen_crop = np.zeros_like(crop)
                    seen_crop[seen[y0 : y1 + 1, x0 : x1 + 1]] = 255
                    solo["seenFile"] = file.replace(".png", ".seen.png")
                    solo["seen"] = int(seen.sum())
                    cv2.imwrite(str(folder / solo["seenFile"]), seen_crop)
                record["solos"].append(solo)
        records.append(record)
    if package is None:  # paint everywhere: every vertex is on paint
        package = folder / "all-paint"
        package.mkdir(exist_ok=True)
        cv2.imwrite(str(package / "atlas.png"), np.full((8, 8, 4), 255, dtype=np.uint8))
    meta = {"package": str(package), "view": {"scale": 1, "x0": 0, "y0": 0, "width": SIZE, "height": SIZE}, "fps": 30, "envelope": None,
            "layers": [{"name": layer["name"], "role": layer["role"], "group": "head", "side": layer.get("side"), "vertices": len(layer["rest"]), "indices": int(layer["tris"].size), "base": False, "hangsFrom": None} for layer in layers],
            "frames": records}
    (folder / "clip.json").write_text(json.dumps(meta))
    return Clip(folder)


def stop_clip(folder: Path, tips: dict, hold: int, with_head: bool = False, tails: bool = False, irises: bool = True) -> Clip:
    """A sudden stop: 15 frames at rest (key `front`), the head goes to −1 over 6 frames and holds `hold` frames (key
    `left`). Each of `tips` is a strip whose root goes with the head (100 px a unit) and whose tip is where its
    function of the frame index says. `with_head` draws a head at the front frame for the head's width to be read
    from (a 200 px disc of hair, a face, two irises), `tails` with a tail of hair 30 px either side of it; without `irises` it has none (eyes shut, say)."""
    n = 15 + 6 + hold
    head = np.zeros(n)
    for i in range(15, 21):
        head[i] = -(i - 14) / 6
    head[21:] = -1
    layers = []
    for j, name in enumerate(tips):
        points, tris = strip(100 + 60 * j)
        layers.append({"name": name, "role": "earwear", "rest": points, "tris": tris})
    quad = (np.array([[0.0, 0], [4, 0], [0, 4], [4, 4]]), np.array([[0, 1, 2], [1, 3, 2]]))
    pictures = {}
    if with_head:
        yy, xx = np.mgrid[0:SIZE, 0:SIZE]
        hair = (xx - 240) ** 2 + (yy - 150) ** 2 <= 100 ** 2
        if tails:
            hair |= ((np.abs(xx - 95) <= 15) | (np.abs(xx - 385) <= 15)) & (yy >= 80) & (yy <= 260)
        face = (xx - 240) ** 2 + (yy - 160) ** 2 <= 70 ** 2
        for name, role, side, mask, colour in (("back-hair", "back-hair", None, hair, (200, 120, 140)), ("face", "face", None, face, (250, 220, 200)),
                                               ("iris-L", "irides", "L", (np.abs(xx - 210) <= 8) & (np.abs(yy - 150) <= 8), (60, 60, 160)), ("iris-R", "irides", "R", (np.abs(xx - 270) <= 8) & (np.abs(yy - 150) <= 8), (60, 60, 160))):
            if role == "irides" and not irises:
                continue
            layers.append({"name": name, "role": role, "side": side, "rest": quad[0], "tris": quad[1]})
            pictures[name] = (mask, colour)
    frames = []
    for i in range(n):
        verts = []
        for layer in layers:
            p = layer["rest"].copy()
            if layer["name"] in tips:
                share = np.where(p[:, 1] >= 385, 1.0, (p[:, 1] - 300) / 100)  # 0 at the root, 1 over the tip (the lowest 15 %, what is tracked)
                root = 100 * head[i]
                p[:, 0] += root + (tips[layer["name"]](i, head) - root) * share
            verts.append(p)
        frame = {"asked": {"headYaw": float(head[i])}, "verts": verts}
        if i + 1 == 15:
            frame["key"] = "front"
            if pictures:
                frame["solos"], frame["seen"] = pictures, {}
        if i + 1 == n:
            frame["key"] = "left"
        frames.append(frame)
    return write_clip(folder, layers, frames)


def settle_before(signal: np.ndarray, start: int, stop: int, end: int, threshold: float = 2.0) -> dict:
    """quality-measure.py's settle_stats as it was: wherever the tip is at the hold's end is taken for its resting
    place. Kept to show what that does to a tip still on its way."""
    final = float(signal[end - 9 : end + 1].mean())
    travel = final - float(signal[start])
    after = signal[stop : end + 1] - final
    beyond = np.nonzero(np.abs(after) > threshold)[0]
    sign = np.sign(travel)
    state = overshoots = 0
    for value in signal[start : end + 1] - final:
        side = 1 if value > threshold else -1 if value < -threshold else 0
        if side != 0 and side != state:
            overshoots += side == sign
            state = side
    return {"travel": travel, "settle_frames": int(beyond[-1] + 1) if len(beyond) else 0, "overshoots": int(overshoots)}


# ---------------------------------------------------------------------------------------------------------------------
# Checks
# ---------------------------------------------------------------------------------------------------------------------

def slow(i: int, head: np.ndarray) -> float:
    """Closes in on −100 with a time constant of 40 frames, never past it: true travel −100, no overshoot."""
    return 0.0 if i <= 14 else -100 * (1 - math.exp(-(i - 14) / 40))


def ring(i: int, head: np.ndarray) -> float:
    """Goes with the head to 40 px short of −100, then rings about it, dying with a time constant of 6 frames: past it
    once by 11.5 px, back by 2.8 px, and within 2 px from 18 frames after the head's stop."""
    if i <= 14:
        return 0.0
    if i < 20:
        return -10.0 * (i - 14)
    return -100 + 40 * math.exp(-(i - 20) / 6) * math.cos(2 * math.pi * (i - 20) / 16)


def delayed(i: int, head: np.ndarray) -> float:
    return 100 * head[max(0, i - 4)]


def check_settling(tmp: Path) -> None:
    """Still moving when the hold ends: said so, and nothing counted from where it happened to be."""
    tips = {"slow": slow, "ring": ring, "delayed": delayed}
    # A hold of 60 frames, as the sudden stop was recorded before (2 s).
    clip = stop_clip(tmp / "short/stop", tips, 60)
    signal = np.array([slow(i, None) for i in range(clip.n())])
    before = settle_before(signal, 14, 20, clip.n() - 1)
    assert abs(before["travel"] + 78.5) < 1 and before["overshoots"] == 1 and before["settle_frames"] == 61, before  # the mistake: 78 px for 100, an overshoot that never was, and the hold's length + 1 for the settling
    event = measure.measure_stop(clip, "headYaw", None, "selftest", 200.0)["events"][0]
    things = {t["name"]: t for t in event["things"]}
    # The ring still swings 1.2 px at the start of the last 1.3 s, so it too is not at rest by the hold's end.
    assert event["hold_frames"] == 60 and event["not_settled"] == ["slow", "ring"], event["not_settled"]
    s = things["slow"]
    assert s["settled"] is False and s["settle"] == "≥60" and s["settle_frames"] is None and s["settle_frames_at_least"] == 60, s
    assert s["travel"] is None and s["overshoots"] is None and s["overshoot_px"] is None and s.get("lag_frames") is None and s["travel_percent_of_head"] is None, s
    # What has come to rest within the hold is measured as before.
    d = things["delayed"]
    assert d["settled"] and abs(d["travel"] + 100) < 1e-6 and d["lag_frames"] == 4 and d["overshoots"] == 0 and d["settle_frames"] == 4, d
    assert abs(d["travel_percent_of_head"] + 50) < 1e-6, d

    # A hold long enough (what `--settle` gives): the same tips, measured against where they do come to rest.
    clip = stop_clip(tmp / "long/stop", tips, 400)
    things = {t["name"]: t for t in measure.measure_stop(clip, "headYaw", None, "selftest", 200.0)["events"][0]["things"]}
    s, r = things["slow"], things["ring"]
    assert s["settled"] and abs(s["travel"] + 100) < 0.1 and s["overshoots"] == 0 and s["overshoot_px"] < 0.01, s
    assert s["settle_frames"] == 151, s  # 100·e^(−k/40) is first under 2 px 157 frames after it set off, the head having stopped 6 frames after it did
    assert r["settled"] and abs(r["travel"] + 100) < 0.1 and r["overshoots"] == 1 and abs(r["overshoot_px"] - 11.5) < 0.5 and r["swings"] == 2 and r["settle"] == "18" and r["settle_frames"] == 18, r
    # Creeping evenly, under the range a glance at the last frames would let pass: still not at rest.
    creep = np.concatenate([np.zeros(15), np.linspace(0, -100, 6), -100 - 0.04 * np.arange(1, 61)])
    assert np.ptp(creep[-10:]) < 0.5 and measure.settle_stats(creep, 14, 20, len(creep) - 1)["settled"] is False
    # Too short a hold to tell.
    assert measure.settle_stats(creep[:36], 14, 20, 35)["settle"] == "≥15"


def check_still_rule(tmp: Path) -> None:
    """The recorder's "still" and the measuring's "at rest" are one rule: what the recorder holds until still is at
    rest when measured."""
    rule = json.loads((HERE / "quality-still.json").read_text())
    window = measure.rest_window(30)
    assert window == round(rule["seconds"] * 30) + 1 == 40

    def recorder_still(signal: np.ndarray, end: int, frames: int, px: float) -> bool:  # quality-rules.ts largestMove over the last `frames`
        return float(np.ptp(signal[end - frames + 1 : end + 1])) <= px

    # Creeping 0.03 px a frame, then 0.015 over the last half second: still to the recorder as it was (half a second,
    # 0.25 px), still moving to the measuring. With one rule the recorder holds on.
    creep = np.concatenate([np.zeros(15), np.linspace(0, -100, 6), -100 - np.cumsum(np.r_[np.full(100, 0.03), np.full(15, 0.015)])])
    end = len(creep) - 1
    assert recorder_still(creep, end, 16, 0.25), "the rule before let it pass"
    rested, moving = measure.at_rest(creep, 20, end, 30)
    assert not rested and moving > 0.5, moving
    assert not recorder_still(creep, end, window, rule["recordPx"])
    # Whatever the recorder now calls still is at rest: random walks within its window's range.
    rng = np.random.default_rng(7)
    for _ in range(500):
        tail = np.cumsum(rng.normal(0, 0.05, window))
        tail = (tail - tail.min()) / max(1e-9, np.ptp(tail)) * rule["recordPx"] * rng.uniform(0.1, 1)
        signal = np.concatenate([np.zeros(15), np.linspace(0, -100, 6), np.full(60, -100.0), -100 + tail])
        assert recorder_still(signal, len(signal) - 1, window, rule["recordPx"])
        assert measure.at_rest(signal, 20, len(signal) - 1, 30)[0]
    # A swing of ±1.2 px with a period of 1.1 s, still going when the hold ends: the rule before
    # (the range of the last 10 frames, and how far their mean is from the window's first 10) called it at rest at
    # some phases, at 30 fps and at 60; over the whole window it ranges 2.4 px, at either rate.
    def rule_before(signal: np.ndarray, end: int, fps: float) -> bool:
        last, first = signal[end - 9 : end + 1], signal[end - measure.rest_window(fps) + 1 :][:10]
        return max(float(np.ptp(last)), abs(float(last.mean() - first.mean()))) <= 0.5

    for fps in (30, 60):
        fooled = 0
        for phase in np.linspace(0, 2 * math.pi, 72, endpoint=False):
            t = np.arange(int(4 * fps)) / fps
            signal = np.concatenate([np.full(15, -100.0), -100 + 1.2 * np.sin(2 * math.pi * t / 1.1 + phase)])
            end = len(signal) - 1
            fooled += rule_before(signal, end, fps)
            rested, moving = measure.at_rest(signal, 15, end, fps)
            assert not rested and moving > 2, (fps, phase, moving)
        assert fooled > 0, fps
    # The window is the rule's seconds at any frame rate.
    assert measure.rest_window(60) == round(rule["seconds"] * 60) + 1 == 79
    # A hold the recorder did not call still (it reached --settle still moving) is not at rest, whatever one tip does.
    flat = np.concatenate([np.zeros(15), np.linspace(0, -100, 6), np.full(60, -100.0)])
    assert measure.at_rest(flat, 20, len(flat) - 1, 30)[0] and not measure.at_rest(flat, 20, len(flat) - 1, 30, held_still=False)[0]
    assert measure.settle_stats(flat, 14, 20, len(flat) - 1, held_still=False)["settle"] == "≥60"

    # And the recorder records that rule (quality-rules.ts reads the same file).
    rules = (HERE / "quality-rules.ts").read_text()
    assert "from './quality-still.json'" in rules and "still.recordPx" in rules and "still.seconds" in rules


def tilt_clip(folder: Path, atlas: np.ndarray, lock: np.ndarray, tris: np.ndarray, hangs: np.ndarray) -> Clip:
    """A head tilted 20° about (240, 150) with a lock of hair: the vertices `hangs` picks go with the lock's root and
    hang straight down, the rest tilt with the head. The lock's paint is `atlas`'s, its uv its rest place / 512."""
    package = folder / "package"
    package.mkdir(parents=True)
    cv2.imwrite(str(package / "atlas.png"), atlas)
    quad = (np.array([[0.0, 0], [4, 0], [0, 4], [4, 4]]), np.array([[0, 1, 2], [1, 3, 2]]))
    layers = [{"name": "lock", "role": "front-hair", "rest": lock, "tris": tris, "uv": lock / 512},
              {"name": "iris-L", "role": "irides", "side": "L", "rest": quad[0] + [208, 148], "tris": quad[1]},
              {"name": "iris-R", "role": "irides", "side": "R", "rest": quad[0] + [268, 148], "tris": quad[1]}]
    angle = math.radians(20)
    pivot = np.array([240.0, 150.0])
    rot = np.array([[math.cos(angle), -math.sin(angle)], [math.sin(angle), math.cos(angle)]])
    turned = lambda p: (p - pivot) @ rot.T + pivot  # noqa: E731
    tilted = turned(lock)  # what does not hang tilts with the head
    if hangs.any():
        root = lock[hangs][np.argmin(lock[hangs][:, 1])]
        tilted[hangs] = lock[hangs] + (turned(root[None])[0] - root)  # the lock goes with its root and hangs straight down
    frames = [{"key": "front", "asked": {"headRoll": 0.0}},
              {"key": "roll-pos", "asked": {"headRoll": 1.0}, "verts": [tilted, turned(layers[1]["rest"]), turned(layers[2]["rest"])]}]
    return write_clip(folder / "roll", layers, frames, package)


def check_tilt_paint(tmp: Path) -> None:
    """A lock hanging straight down when the head tilts does not follow the head: its tip and root are where its
    paint is drawn, not where the mesh's vertices are; whether the mesh is wide and mostly bare, or as coarse as a real
    one (9–36 vertices a layer) with hardly a vertex on the lock."""
    def before(layer, p0: np.ndarray, p1: np.ndarray, picks: np.ndarray) -> float:  # vertex probes, as the rule was
        (_, roots, _, tips), = measure.probes(layer, picks)
        lean = lambda p: math.degrees(math.atan2(*(p[tips].mean(axis=0) - p[roots].mean(axis=0))))  # noqa: E731
        return (lean(p1) - lean(p0)) / -20

    # A wide, mostly bare mesh (5 × 11 vertices, 10 px cells) with the lock in its first column.
    atlas = np.zeros((512, 512, 4), dtype=np.uint8)
    atlas[200:301, 100:110, 3] = 255
    lock, tris = strip(100, 200, columns=4, rows=10, cell=10)
    clip = tilt_clip(tmp / "wide", atlas, lock, tris, lock[:, 0] <= 110)
    layer = clip.by_name["lock"]
    assert before(layer, lock, clip.verts(2)[0]["drawn"], np.ones(layer.count, dtype=bool)) > 0.3  # the whole mesh: a third of the way or more
    thing, = measure.measure_roll(clip)["roll-pos"]["things"]
    assert abs(clip.frames[1]["drawn"]["headRoll"] - 1) < 1e-9 and thing["probed_on"] == "paint", thing
    assert abs(thing["follows_head"]) < 0.01, thing

    # A coarse mesh, 4 × 4 vertices in 30 × 50 px cells, the lock an 8 px strand down its middle column with a cap
    # along its top edge: 3 vertices lie within 3 texels of paint (the cap's two corners and one at the foot).
    atlas = np.zeros((512, 512, 4), dtype=np.uint8)
    atlas[200:351, 142:150, 3] = 255  # the strand
    atlas[200:204, 130:160, 3] = 255  # its cap
    atlas[347:351, 128:133, 3] = 255  # a speck at the foot, on the vertex (130, 350)
    lock, tris = strip(100, 200, columns=3, rows=3, cell=50, across=30)
    assert len(lock) == 16
    clip = tilt_clip(tmp / "coarse", atlas, lock, tris, (lock[:, 0] >= 130) & (lock[:, 0] <= 160))
    layer = clip.by_name["lock"]
    on_paint = clip.painted(layer)
    assert on_paint.sum() == 3, on_paint.sum()
    # The rule before: under 4 vertices on paint, so the whole mesh, two of whose four columns tilt: about half.
    assert measure.probes(layer, on_paint) == [] and before(layer, lock, clip.verts(2)[0]["drawn"], np.ones(layer.count, dtype=bool)) > 0.3
    thing, = measure.measure_roll(clip)["roll-pos"]["things"]
    assert thing["probed_on"] == "paint" and abs(thing["follows_head"]) < 0.02, thing  # hangs straight down: 0
    # And a lock that does tilt with the head reads as following it, on the same coarse mesh.
    clip = tilt_clip(tmp / "follows", atlas, lock, tris, np.zeros(len(lock), dtype=bool))
    thing, = measure.measure_roll(clip)["roll-pos"]["things"]
    assert abs(thing["follows_head"] - 1) < 0.02, thing


def check_paint_coverage(tmp: Path) -> None:
    """A narrow lock whose mesh's corners lie off its paint: checked, and its fold found; and what share of each
    layer's paint was checked is known."""
    package = tmp / "package"
    package.mkdir(parents=True)
    atlas = np.zeros((128, 256, 4), dtype=np.uint8)
    atlas[14:114, 22:42, 3] = 255  # the lock: 20 texels wide down the middle of a mesh 40 wide and two cells across, so every triangle has a corner 10 texels off the paint
    atlas[10:110, 138:238, 3] = 255  # the patch: paint to the mesh's corners
    cv2.imwrite(str(package / "atlas.png"), atlas)
    layers = []
    for name, x0, columns, across in (("lock", 12, 2, 20), ("patch", 138, 10, 10), ("flat", 138, 10, 10)):
        points, tris = strip(x0, 14 if name == "lock" else 10, columns, 10, 10, across)
        layers.append({"name": name, "role": "front-hair", "rest": points, "tris": tris, "uv": points / [256, 128]})
    rest = [layer["rest"].copy() for layer in layers]
    rest[2][:, 1] = 60  # `flat`: drawn on a line at the front, so nothing of it can be compared
    folded = [p.copy() for p in rest]
    lock = folded[0]
    lock[lock[:, 0] > 40, 0] = 16  # the lock's right edge laid over onto its left half: the right half of it is turned over
    wide = folded[1]
    wide[:, 0] += 2.5 * np.maximum(0, wide[:, 0] - 198)  # the patch's last four columns drawn 3.5 times as wide
    picture = np.full((SIZE, SIZE, 4), 255, dtype=np.uint8)  # all drawn: no holes or cracks to look for here
    pose = {"headYaw": 0.0, "headPitch": 0.0, "headRoll": 0.0}
    clip = write_clip(tmp / "sweep", layers, [{"key": "front", "asked": pose, "verts": rest, "picture": picture}, {"key": "folded", "asked": pose, "verts": folded, "picture": picture, "held": {"still": False, "moved": 1.5, "extraFrames": 0}}], package)
    base, verts = clip.verts(1), clip.verts(2)

    # The rule before: a triangle counts when its three corners lie on paint (within 3 texels).
    painted = [clip.painted(layer) for layer in clip.layers]
    kept = [layer.tris[painted[layer.index][layer.tris].all(axis=1)] for layer in clip.layers]
    assert len(kept[0]) == 0 and len(kept[1]) == len(clip.layers[1].tris)  # the lock: not one triangle, so its fold was 0 px²
    assert clip.paint_under(clip.layers[0], painted[0][clip.layers[0].tris].all(axis=1)) == 0 and clip.paint_under(clip.layers[0]) == 2000

    checks = sweep.checked_triangles(clip, base)
    total, marks = sweep.triangle_report(clip, checks, base, verts)
    assert total["checked"]["lock"] == 1.0 and total["checked"]["patch"] == 1.0 and total["checked"]["flat"] == 0.0, total["checked"]
    lock_row = total["layers"]["lock"]
    assert abs(lock_row["flipped"] - 1000) < 30, lock_row  # the half of its 20 × 100 px of paint that turned over (not of its 40 × 100 px of mesh)
    patch_row = total["layers"]["patch"]
    assert abs(patch_row["stretched"] - 3.5 * 40 * 100) < 300 and abs(patch_row["worst_stretch"] - 3.5) < 1e-6 and patch_row["flipped"] == 0, patch_row
    assert abs(total["paint_checked"] / total["paint"] - 12000 / 22000) < 1e-9, total  # `flat` is in the picture and unchecked: it shows

    # The report names what was not all checked.
    out = tmp / "sweep-out"
    done = subprocess.run([sys.executable, str(HERE / "quality-sweep.py"), str(clip.dir), str(out)], capture_output=True, text=True)
    assert done.returncode == 0, done.stderr
    summary = json.loads((out / "summary.json").read_text())
    low = {entry["layer"]: entry for entry in summary["coverage"]["low"]}
    assert set(low) == {"flat"} and low["flat"]["checked_share"] == 0, low
    assert {e["layer"]: e["checked_share"] for e in summary["coverage"]["layers"]} == {"lock": 1.0, "patch": 1.0, "flat": 0.0}
    assert "! flat: 0.0 % of its paint checked" in done.stdout, done.stdout
    assert summary["not_still"] == [{"pose": "folded", "moved_px": 1.5}] and "not still when taken, at 1 of 2 poses" in done.stdout, done.stdout  # the recorder's word that a pose was taken while something moved is passed on
    rows = (out / "poses.csv").read_text().splitlines()
    assert "paint_checked_percent" in rows[0] and rows[2].split(",")[rows[0].split(",").index("paint_checked_percent")] == "54.55", rows[2]


def check_shown(tmp: Path) -> None:
    """An ear half under a cheek of its own colour: half shown, not all of it."""
    yy, xx = np.mgrid[0:SIZE, 0:SIZE]
    skin = (250, 220, 200)
    ear = (xx >= 100) & (xx < 140) & (yy >= 100) & (yy < 160)
    face = (xx >= 120) & (xx < 300) & (yy >= 60) & (yy < 260)  # drawn over the ear's right half
    picture = np.zeros((SIZE, SIZE, 4), dtype=np.uint8)
    picture[ear | face] = (*skin, 255)
    quad = (np.array([[0.0, 0], [4, 0], [0, 4], [4, 4]]), np.array([[0, 1, 2], [1, 3, 2]]))
    layers = [{"name": "ear", "role": "ears", "rest": quad[0], "tris": quad[1]}, {"name": "face", "role": "face", "rest": quad[0], "tris": quad[1]}]
    frame = {"key": "front", "picture": picture, "solos": {"ear": (ear, skin), "face": (face, skin)}, "seen": {"ear": ear & ~face, "face": face}}
    clip = write_clip(tmp / "shown", layers, [frame])
    by_colour = measure.shown_by_colour(clip.rgba(1), clip.solo(1, "ear"))
    assert by_colour.sum() == ear.sum()  # the rule before: every pixel of the ear is skin-coloured in the picture, so all of it "shows"
    solid, shown = clip.shown(1, "ear")
    assert solid.sum() == ear.sum() and shown.sum() / solid.sum() == 0.5
    # A recording from before the recorder saved where layers are seen is refused, not read by colour.
    del frame["seen"]
    old = write_clip(tmp / "shown-old", layers, [frame])
    try:
        old.shown(1, "ear")
    except SystemExit as refused:
        assert "record it again" in str(refused)
    else:
        raise AssertionError("an old recording's layers were called shown without knowing")


def check_head_width(tmp: Path) -> None:
    """No head width is never taken for 1; and tails of hair beside the head are not the head's width."""
    def run(root: Path, *more: str) -> subprocess.CompletedProcess:
        return subprocess.run([sys.executable, str(HERE / "quality-measure.py"), str(root), str(root / "out.json"), *more], capture_output=True, text=True)

    # Only a sudden stop, nothing drawn alone in it: no width to read.
    stop_clip(tmp / "bare/stop", {"delayed": delayed}, 60)
    done = run(tmp / "bare")
    assert done.returncode != 0 and "no head width" in done.stderr and "--head-width" in done.stderr and not (tmp / "bare/out.json").exists(), done.stderr
    done = run(tmp / "bare", "--head-width", "200")
    assert done.returncode == 0, done.stderr
    result = json.loads((tmp / "bare/out.json").read_text())
    assert result["head_width"]["px"] == 200 and result["head_width"]["from"] == "--head-width"
    thing = result["stop"]["events"][0]["things"][0]
    assert abs(thing["travel_percent_of_head"] + 50) < 1e-6, thing  # −100 px of a 200 px head; it read −10000 % of a head 1 px wide

    # The same with a head drawn at its front frame: read from there (a disc of hair 200 px across).
    stop_clip(tmp / "head/stop", {"delayed": delayed}, 60, with_head=True)
    done = run(tmp / "head")
    assert done.returncode == 0, done.stderr
    result = json.loads((tmp / "head/out.json").read_text())
    assert abs(result["head_width"]["px"] - 200) <= 3 and result["head_width"]["from"] == "the front frame of stop" and "warning" not in result["head_width"], result["head_width"]

    # Twin tails 30 px wide hanging 30 px off the head either side: the hair's outline is 320 px, the head still 200.
    clip = stop_clip(tmp / "tails/stop", {"delayed": delayed}, 60, with_head=True, tails=True)
    front = measure.features(clip, clip.key("front"))
    assert abs(front["hair"]["width"] - 320) <= 3 and abs(front["head"]["width"] - 200) <= 3, (front["hair"], front["head"])
    done = run(tmp / "tails")
    result = json.loads((tmp / "tails/out.json").read_text())
    assert done.returncode == 0 and abs(result["head_width"]["px"] - 200) <= 3 and abs(result["head_width"]["hair_outline_px"] - 320) <= 3 and "hair stands off the head" in result["head_width"]["warning"] and "!" in done.stderr, done.stderr
    # The limit, as the script's notes say: tails touching the head at eye height are one run with it.
    mask = np.zeros((40, 400), dtype=bool)
    mask[:, 100:300] = True
    mask[:, 60:100] = True
    assert measure.run_through(mask, 0, 39, 200) == (60.0, 299.0)
    mask[:, 92:100] = False  # an 8 px gap is closed, a 9 px one is not
    assert measure.run_through(mask, 0, 39, 200) == (60.0, 299.0)
    mask[:, 91:100] = False
    assert measure.run_through(mask, 0, 39, 200) == (100.0, 299.0)


def held_clip(folder: Path, axis: str, keys: list[tuple[str, float]]) -> Clip:
    """A head turned (`axis` headYaw) or tilted (headRoll) from key pose to key pose, 20 frames each, with no irises:
    a head of hair and a face drawn alone and a picture at every key frame, and a lock hanging from the head."""
    yy, xx = np.mgrid[0:SIZE, 0:SIZE]
    quad = (np.array([[0.0, 0], [4, 0], [0, 4], [4, 4]]), np.array([[0, 1, 2], [1, 3, 2]]))
    lock, tris = strip(300, 200)
    layers = [{"name": "back-hair", "role": "back-hair", "rest": quad[0], "tris": quad[1]}, {"name": "face", "role": "face", "rest": quad[0] + [200, 100], "tris": quad[1]},
              {"name": "lock", "role": "front-hair", "rest": lock, "tris": tris}]
    frames = []
    for key, value in keys:
        shift = int(60 * value) if axis == "headYaw" else 0
        hair = (xx - 240 - shift) ** 2 + (yy - 150) ** 2 <= 100 ** 2
        face = (xx - 240 - 2 * shift) ** 2 + (yy - 160) ** 2 <= 70 ** 2
        picture = np.zeros((SIZE, SIZE, 4), dtype=np.uint8)
        picture[hair] = (200, 120, 140, 255)
        picture[face] = (250, 220, 200, 255)
        for i in range(20):
            p = lock.copy()
            p[:, 0] += 60 * value
            frame = {"asked": {axis: value}, "verts": [layers[0]["rest"], layers[1]["rest"], p]}
            if i == 19:
                frame.update({"key": key, "picture": picture, "solos": {"back-hair": (hair, (200, 120, 140)), "face": (face, (250, 220, 200))}, "seen": {}})
            frames.append(frame)
    return write_clip(folder, layers, frames)


def check_no_irises(tmp: Path) -> None:
    """A figure with no irises to be read (eyes shut, one eye in profile, no iris layer): told why there is no head
    width; given one, the turn and the tilt are measured, and what is placed against the irises comes out as none."""
    def run(root: Path, *more: str) -> subprocess.CompletedProcess:
        return subprocess.run([sys.executable, str(HERE / "quality-measure.py"), str(root), str(root / "out.json"), *more], capture_output=True, text=True)

    stop_clip(tmp / "shut/stop", {"delayed": delayed}, 60, with_head=True, irises=False)
    held_clip(tmp / "shut/yaw", "headYaw", [("front", 0.0), ("left", -1.0), ("right", 1.0)])
    held_clip(tmp / "shut/roll", "headRoll", [("front", 0.0), ("roll-neg", -1.0), ("roll-pos", 1.0)])
    done = run(tmp / "shut")
    # The reason said is the one there is (before: "none of its clips has a front frame with the layers drawn alone").
    assert done.returncode != 0 and "no head width" in done.stderr and "no two irises" in done.stderr and "no layers of role irides" in done.stderr, done.stderr
    assert "--no-solo" not in done.stderr, done.stderr
    done = run(tmp / "shut", "--head-width", "200")
    assert done.returncode == 0, done.stderr  # before: KeyError 'iris_distance' in the turn, a vstack of nothing in the tilt
    result = json.loads((tmp / "shut/out.json").read_text())
    left = result["yaw"]["left"]
    assert left["iris_distance"] is None and left["relative"] is None and left["midline"] is None and left["reveal"] is None and "irides" in left["no_eyes"], left
    assert left["eyes"] == {"far": {}, "near": {}}, left["eyes"]  # no eye layers drawn alone here at all
    tilt = result["roll"]["roll-pos"]
    assert tilt["eye_line_degrees"] is None and tilt["things"] and all(t["follows_head"] is None for t in tilt["things"]), tilt
    assert result["stop"]["events"][0]["things"], result["stop"]


def check_missing_modules() -> None:
    """A python without numpy says what is missing, at once."""
    code = "import sys; sys.modules['numpy'] = None; sys.path.insert(0, sys.argv[1]); import quality_lib"
    done = subprocess.run([sys.executable, "-c", code, str(HERE)], capture_output=True, text=True)
    assert done.returncode != 0 and "lacks numpy" in done.stderr and "Traceback" not in done.stderr, done.stderr


def main() -> None:
    checks = [check_settling, check_still_rule, check_tilt_paint, check_paint_coverage, check_shown, check_head_width, check_no_irises]
    with tempfile.TemporaryDirectory() as tmp:
        for check in checks:
            check(Path(tmp) / check.__name__)
            print(f"ok  {check.__name__}: {check.__doc__.strip().splitlines()[0]}")
    check_missing_modules()
    print(f"ok  check_missing_modules: {check_missing_modules.__doc__.strip()}")


if __name__ == "__main__":
    main()
