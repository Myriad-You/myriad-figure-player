"""Measures a figure recorded by scripts/quality-record.ts the way the reference videos were measured: on full-size
frames, in frame pixels, feature by feature.

    python scripts/quality-measure.py <figure's record dir> <out.json> [--evidence <dir>] [--name <label>] [--data <dir>]
        [--head-width <px>]

<figure's record dir> holds the clips' folders (yaw, pitch, roll, diag, stop, stop-roll, expr; those missing are
skipped). Where a feature is, is read from the layer drawn alone at the key frame (the picture the player itself
draws of that layer, so not occluded): its centre is the centroid of its pixels at least 96/255 opaque, its width its
bounding box. Outlines (hair at eye height, face at cheek height) are the median over a band of rows. How much of a
layer shows is where the picture changes when the layer is taken out of it (the recorder draws it so), not where the
picture has the layer's colour. What hangs is tracked through its mesh's vertices every frame (to a fraction of a
pixel), and measured against where it comes to rest: what is still moving when its hold ends says so (`settled`
false, `settle` "≥N") and has no travel, lag or overshoot, since there is no resting place to count them from.

Everything is in frame pixels; `head_width` is what the percentages are of: at rest, at eye height, the width of the
run of face and hair the eyes' middle is in (gaps under 9 px closed). So hair that stands off the head there (twin
tails hanging beside it, with background between) is not the head's width; hair that touches the head at eye height
is, however far out it goes, and then the head is measured too wide. The hair's whole outline (`hair`, every lock) is
kept beside it, and a warning printed when the two differ by over 3 %. The width is read from the front frame of the
yaw clip, or of the first clip recorded that has one; with none (or with `--head-width`, which overrules them) it has
to be given, and without either there is no measuring: nothing is ever a percentage of a made-up width.
Sides are the picture's: "left" is image left. A turn's "near" side is the one the face turns away from (the side
that comes into view), its "far" side the one it turns toward.
"""

from __future__ import annotations

import csv
import json
import math
import sys
from pathlib import Path

import cv2
import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
from quality_lib import Clip, bbox, centroid, label, on_white, save_rgb  # noqa: E402

OPAQUE = 96
HAIR_ROLES = ("back-hair", "front-hair")


# ---------------------------------------------------------------------------------------------------------------------
# Reading features off a key frame
# ---------------------------------------------------------------------------------------------------------------------

def side_of(clip: Clip, frame: int, name: str, middle: float) -> str:
    """'L' or 'R' by where the layer's pixels are (ears carry no side in the package)."""
    c = centroid(clip.solo_mask(frame, [name], OPAQUE))
    return "L" if c is None or c[0] < middle else "R"


def band_edges(mask: np.ndarray, y0: int, y1: int) -> tuple[float, float] | None:
    """The median leftmost and rightmost pixel of `mask` over rows y0…y1."""
    lefts, rights = [], []
    for y in range(max(0, y0), min(mask.shape[0], y1 + 1)):
        xs = np.nonzero(mask[y])[0]
        if len(xs):
            lefts.append(xs[0])
            rights.append(xs[-1])
    if not lefts:
        return None
    return float(np.median(lefts)), float(np.median(rights))


def run_through(mask: np.ndarray, y0: int, y1: int, x: float, gap: int = 9) -> tuple[float, float] | None:
    """The median ends, over rows y0…y1, of the run of `mask` that column `x` is in (gaps narrower than `gap` closed).

    Unlike band_edges, what stands apart from that run on the same rows (a tail of hair beside the head) is not in it.
    """
    closed = cv2.morphologyEx(mask.astype(np.uint8), cv2.MORPH_CLOSE, np.ones((1, gap), np.uint8)).astype(bool)
    column = int(round(x))
    if not 0 <= column < mask.shape[1]:
        return None
    lefts, rights = [], []
    for y in range(max(0, y0), min(mask.shape[0], y1 + 1)):
        row = closed[y]
        if not row[column]:
            continue
        clear = np.nonzero(~row)[0]
        before, after = clear[clear < column], clear[clear > column]
        left = int(before[-1]) + 1 if len(before) else 0
        right = int(after[0]) - 1 if len(after) else len(row) - 1
        # The closing's own reach past the mask's ends is taken back off.
        inside = np.nonzero(mask[y, left : right + 1])[0]
        if len(inside):
            lefts.append(left + int(inside[0]))
            rights.append(left + int(inside[-1]))
    if not lefts:
        return None
    return float(np.median(lefts)), float(np.median(rights))


def features(clip: Clip, frame: int, rest: dict | None = None) -> dict:
    """What the measurements are made of, at one key frame. `rest`: the same at the front frame, for which layer is which."""
    f: dict = {"frame": frame}
    iris = {}
    for side in ("L", "R"):
        names = [n for n in clip.names("irides", side) if "highlight" not in n]
        mask = clip.solo_mask(frame, names, OPAQUE)
        box = bbox(mask)
        if box is None:
            continue
        iris[side] = {"center": centroid(mask), "width": box[2] - box[0] + 1, "height": box[3] - box[1] + 1}
    f["iris"] = iris
    for role, key in (("eyelash", "lash"), ("eyewhite", "white")):
        f[key] = {}
        for side in ("L", "R"):
            mask = clip.solo_mask(frame, clip.names(role, side), OPAQUE)
            box = bbox(mask)
            if box:
                f[key][side] = {"x0": box[0], "x1": box[2], "width": box[2] - box[0] + 1, "height": box[3] - box[1] + 1, "center": centroid(mask)}
    if len(f["white"]) == 2:
        # The irises are cut to the eye whites, and a turn slides them inside the eye; the whites are the eyes themselves.
        f["white_distance"] = math.dist(f["white"]["L"]["center"], f["white"]["R"]["center"])
    if len(iris) < 2:
        # Everything placed against the eyes (the head's width, the midline, what moves against them) waits on both
        # irises: a profile showing one eye, a figure drawn with its eyes shut or with no iris layers has none of it.
        layers = {side: [n for n in clip.names("irides", side) if "highlight" not in n] for side in ("L", "R")}
        f["no_eyes"] = ("no layers of role irides" if not layers["L"] and not layers["R"] else
                        f"irises drawn here: {', '.join(sorted(iris)) or 'neither'} of L and R (iris layers: L {layers['L'] or 'none'}, R {layers['R'] or 'none'}): one eye only, eyes shut, or the solos were not recorded")
        return f
    eye_mid = ((iris["L"]["center"][0] + iris["R"]["center"][0]) / 2, (iris["L"]["center"][1] + iris["R"]["center"][1]) / 2)
    f["eye_mid"] = eye_mid
    f["iris_distance"] = math.dist(iris["L"]["center"], iris["R"]["center"])
    f["eye_line_degrees"] = math.degrees(math.atan2(iris["R"]["center"][1] - iris["L"]["center"][1], iris["R"]["center"][0] - iris["L"]["center"][0]))

    # The hair's outline at eye height: stray wisps taken off (opened 7 px), median over the rows the irises are in.
    hair = clip.solo_mask(frame, [n for role in HAIR_ROLES for n in clip.names(role)], OPAQUE)
    opened = cv2.morphologyEx(hair.astype(np.uint8), cv2.MORPH_OPEN, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (7, 7))).astype(bool)
    y0 = int(min(iris["L"]["center"][1], iris["R"]["center"][1])) - 10
    y1 = int(max(iris["L"]["center"][1], iris["R"]["center"][1])) + 10
    edges = band_edges(opened, y0, y1)
    if edges:
        f["hair"] = {"left": edges[0], "right": edges[1], "center": (edges[0] + edges[1]) / 2, "width": edges[1] - edges[0], "rows": [y0, y1]}
    # The head: the run of face and hair the eyes' middle is in. Hair standing off the head at eye height is not in it.
    edges = run_through(opened | clip.solo_mask(frame, clip.names("face"), OPAQUE), y0, y1, eye_mid[0])
    if edges:
        f["head"] = {"left": edges[0], "right": edges[1], "center": (edges[0] + edges[1]) / 2, "width": edges[1] - edges[0], "rows": [y0, y1]}
    back = clip.solo_mask(frame, clip.names("back-hair"), OPAQUE)
    edges = band_edges(cv2.morphologyEx(back.astype(np.uint8), cv2.MORPH_OPEN, cv2.getStructuringElement(cv2.MORPH_ELLIPSE, (7, 7))).astype(bool), y0, y1)
    if edges:
        f["back_hair"] = {"left": edges[0], "right": edges[1], "center": (edges[0] + edges[1]) / 2, "width": edges[1] - edges[0]}
    front = clip.solo_mask(frame, clip.names("front-hair"), OPAQUE)
    if front.any():
        f["front_hair"] = {"center": centroid(front)}

    face = clip.solo_mask(frame, clip.names("face"), OPAQUE)
    mouth = centroid(clip.solo_mask(frame, clip.names("mouth-close") + clip.names("mouth-open"), OPAQUE))
    nose = centroid(clip.solo_mask(frame, clip.names("nose"), OPAQUE))
    if mouth:
        f["mouth"] = mouth
    if nose:
        f["nose"] = nose
    if face.any():
        cheek = int(round((eye_mid[1] + (mouth[1] if mouth else eye_mid[1] + 120)) / 2))
        edges = band_edges(face, cheek - 6, cheek + 6)
        box = bbox(face)
        chin_rows = face[box[3] - 3 : box[3] + 1]
        chin_x = float(np.nonzero(chin_rows)[1].mean())
        f["face"] = {"left": edges[0], "right": edges[1], "width": edges[1] - edges[0], "cheek_row": cheek, "chin": (chin_x, float(box[3])), "top": box[1], "height": box[3] - box[1] + 1, "box_width": box[2] - box[0] + 1}
        neck = clip.solo_mask(frame, clip.names("neck"), OPAQUE)
        edges = band_edges(neck, box[3] + 8, box[3] + 40)
        if edges:
            f["neck"] = {"left": edges[0], "right": edges[1], "center": (edges[0] + edges[1]) / 2, "rows": [box[3] + 8, box[3] + 40]}

    f["parts"] = {}
    for layer in clip.layers:
        if layer.role not in ("ears", "headwear", "earwear", "objects", "front-hair", "neckwear"):
            continue
        solo = clip.solo(frame, layer.name)
        if solo is None:
            continue
        mask = solo[..., 3] >= OPAQUE
        if not mask.any():
            continue
        box = bbox(mask)
        solid, shown = clip.shown(frame, layer.name)
        f["parts"][layer.name] = {
            "role": layer.role,
            "center": centroid(mask),
            "box": box,
            "width": box[2] - box[0] + 1,
            "height": box[3] - box[1] + 1,
            "pixels": int(mask.sum()),
            "shown": float(shown.sum() / max(1, solid.sum())),
        }
    return f


def turn_measure(front: dict, turned: dict, direction: int) -> dict:
    """A turn against the front frame. `direction`: −1 toward image left, +1 toward image right."""
    head = front["head"]["width"]
    near, far = ("R", "L") if direction < 0 else ("L", "R")
    out: dict = {"direction": "left" if direction < 0 else "right", "head_width": head}
    if "white_distance" in front and "white_distance" in turned:
        ratio = turned["white_distance"] / front["white_distance"]
        out["white_distance"] = {"front": front["white_distance"], "turned": turned["white_distance"], "ratio": ratio, "degrees": math.degrees(math.acos(min(1, ratio)))}
    out["eyes"] = eye_widths(front, turned, far, near)
    if "face" in front and "face" in turned:
        out["face_width_ratio"] = turned["face"]["width"] / front["face"]["width"]
    if "eye_mid" not in front or "eye_mid" not in turned:
        # Without both irises at both frames nothing can be placed against the eyes: those come out as none.
        out["no_eyes"] = front.get("no_eyes") or turned.get("no_eyes")
        out.update({"iris_distance": None, "midline": None, "eye_mid_screen_shift": None, "relative": None})
        return out
    ratio = turned["iris_distance"] / front["iris_distance"]
    out["iris_distance"] = {"front": front["iris_distance"], "turned": turned["iris_distance"], "ratio": ratio, "degrees": math.degrees(math.acos(min(1, ratio)))}
    if "hair" not in front or "hair" not in turned:
        out["midline"] = None
    else:
        mid_front = front["eye_mid"][0] - front["hair"]["center"]
        mid_turned = turned["eye_mid"][0] - turned["hair"]["center"]
        shift = (mid_turned - mid_front) * direction
        out["midline"] = {"front_offset": mid_front, "turned_offset": mid_turned, "shift": shift, "share_of_half_head": shift / (head / 2), "degrees": math.degrees(math.asin(max(-1, min(1, shift / (head / 2)))))}
    eye_shift = turned["eye_mid"][0] - front["eye_mid"][0]
    out["eye_mid_screen_shift"] = eye_shift

    def relative(a: float, b: float) -> dict:
        """A point's move against the eyes' middle: + with the face, − against it; and as a share of the head's width."""
        move = ((b - a) - eye_shift) * direction
        return {"front": a, "turned": b, "relative": move, "percent_of_head": 100 * move / head}

    rows: dict = {}
    if "hair" in front and "hair" in turned:
        rows["hair_outline"] = relative(front["hair"]["center"], turned["hair"]["center"])
        rows["hair_outline"]["width_ratio"] = turned["hair"]["width"] / front["hair"]["width"]
    if "back_hair" in front and "back_hair" in turned:
        rows["back_hair_outline"] = relative(front["back_hair"]["center"], turned["back_hair"]["center"])
    if "front_hair" in front and "front_hair" in turned:
        rows["front_hair_centroid"] = relative(front["front_hair"]["center"][0], turned["front_hair"]["center"][0])
    if "neck" in front and "neck" in turned:
        rows["neck"] = relative(front["neck"]["center"], turned["neck"]["center"])
    if "nose" in front and "nose" in turned:
        rows["nose"] = relative(front["nose"][0], turned["nose"][0])
    if "mouth" in front and "mouth" in turned:
        rows["mouth"] = relative(front["mouth"][0], turned["mouth"][0])
    if "face" in front and "face" in turned:
        rows["chin"] = relative(front["face"]["chin"][0], turned["face"]["chin"][0])
        far_edge, near_edge = ("left", "right") if direction < 0 else ("right", "left")
        rows["face_far_edge"] = relative(front["face"][far_edge], turned["face"][far_edge])
        rows["face_near_edge"] = relative(front["face"][near_edge], turned["face"][near_edge])
        if "neck" in turned:
            offset = (turned["face"]["chin"][0] - turned["neck"]["center"]) * direction
            offset_front = (front["face"]["chin"][0] - front["neck"]["center"]) * direction
            out["chin_to_neck"] = {"front": offset_front, "turned": offset, "change": offset - offset_front, "percent_of_head": 100 * offset / head}
    middle = front["eye_mid"][0]
    for name, part in front["parts"].items():
        if name not in turned["parts"]:
            continue
        row = relative(part["center"][0], turned["parts"][name]["center"][0])
        row.update({
            "role": part["role"],
            "side": "near" if (part["center"][0] > middle) == (direction < 0) else "far",
            "width_ratio": turned["parts"][name]["width"] / part["width"],
            "shown_front": part["shown"],
            "shown_turned": turned["parts"][name]["shown"],
        })
        rows[f"part:{name}"] = row
    out["relative"] = rows
    return out


def eye_widths(front: dict, turned: dict, far: str, near: str) -> dict:
    """Each eye's lash, white and iris, as wide and as high as at the front (those it has at both)."""
    eyes = {}
    for which, side in (("far", far), ("near", near)):
        eye = {}
        for key in ("lash", "white", "iris"):
            if side in front.get(key, {}) and side in turned.get(key, {}):
                eye[key] = {"front": front[key][side]["width"], "turned": turned[key][side]["width"], "percent": 100 * turned[key][side]["width"] / front[key][side]["width"],
                            "height_percent": 100 * turned[key][side]["height"] / front[key][side]["height"]}
        eyes[which] = eye
    return eyes


def shown_by_colour(composite: np.ndarray, solo: np.ndarray) -> np.ndarray:
    """Where the whole picture has the colour of a layer drawn alone. NOT where the layer shows: under another layer
    of its colour (an ear under a cheek, back hair under front hair) this says shown. Kept only for
    scripts/quality-selftest.py to show what it got wrong; Clip.shown is what is used."""
    return (solo[..., 3] >= 200) & (composite[..., 3] >= 200) & (np.abs(composite[..., :3].astype(np.int16) - solo[..., :3].astype(np.int16)).max(axis=2) <= 16)


def carry_mask(mask: np.ndarray, tris: np.ndarray, source: np.ndarray, target: np.ndarray) -> np.ndarray:
    """`mask` (over the mesh drawn at `source`) carried by the mesh to where it is drawn at `target`."""
    h, w = mask.shape
    out = np.zeros_like(mask)
    for t in tris:
        d, s = target[t], source[t]
        x0, y0 = np.floor(d.min(axis=0)).astype(int)
        x1, y1 = np.ceil(d.max(axis=0)).astype(int)
        x0, y0, x1, y1 = max(0, x0), max(0, y0), min(w - 1, x1), min(h - 1, y1)
        if x1 < x0 or y1 < y0:
            continue
        den = (d[1, 1] - d[2, 1]) * (d[0, 0] - d[2, 0]) + (d[2, 0] - d[1, 0]) * (d[0, 1] - d[2, 1])
        if abs(den) < 1e-9:
            continue
        gx, gy = np.meshgrid(np.arange(x0, x1 + 1), np.arange(y0, y1 + 1))
        w0 = ((d[1, 1] - d[2, 1]) * (gx - d[2, 0]) + (d[2, 0] - d[1, 0]) * (gy - d[2, 1])) / den
        w1 = ((d[2, 1] - d[0, 1]) * (gx - d[2, 0]) + (d[0, 0] - d[2, 0]) * (gy - d[2, 1])) / den
        w2 = 1 - w0 - w1
        inside = (w0 >= -1e-3) & (w1 >= -1e-3) & (w2 >= -1e-3)
        sx = np.clip(np.round(w0 * s[0, 0] + w1 * s[1, 0] + w2 * s[2, 0]).astype(int), 0, w - 1)
        sy = np.clip(np.round(w0 * s[0, 1] + w1 * s[1, 1] + w2 * s[2, 1]).astype(int), 0, h - 1)
        ok = ((w0 * s[0, 0] + w1 * s[1, 0] + w2 * s[2, 0]) >= 0) & ((w0 * s[0, 0] + w1 * s[1, 0] + w2 * s[2, 0]) < w) & ((w0 * s[0, 1] + w1 * s[1, 1] + w2 * s[2, 1]) >= 0) & ((w0 * s[0, 1] + w1 * s[1, 1] + w2 * s[2, 1]) < h)
        region = out[y0 : y1 + 1, x0 : x1 + 1]
        region[inside & ok] |= mask[sy, sx][inside & ok]
    return out


def weighted_median(values: np.ndarray, weights: np.ndarray) -> float:
    order = np.argsort(values)
    reach = np.cumsum(weights[order])
    return float(values[order][np.searchsorted(reach, reach[-1] / 2)])


def detail(rgb: np.ndarray, mask: np.ndarray) -> dict | None:
    """How much is drawn inside `mask` (shrunk 3 px off its rim): mean gradient of the lightness, and its spread."""
    inner = cv2.erode(mask.astype(np.uint8), np.ones((7, 7), np.uint8)).astype(bool)
    if inner.sum() < 200:
        return None
    grey = cv2.cvtColor(rgb, cv2.COLOR_RGB2GRAY).astype(np.float32)
    gx = cv2.Sobel(grey, cv2.CV_32F, 1, 0, ksize=3)
    gy = cv2.Sobel(grey, cv2.CV_32F, 0, 1, ksize=3)
    grad = np.hypot(gx, gy) / 4
    return {"pixels": int(inner.sum()), "mean_gradient": float(grad[inner].mean()), "lines_share": float((grad[inner] > 12).mean()), "lightness_spread": float(grey[inner].std())}


def reveal(clip: Clip, front_frame: int, frame: int, front: dict, turned: dict, direction: int) -> tuple[dict, np.ndarray | None]:
    """What comes into view on the near side at the full turn.

    Of the back hair shown at the turn, the part that was covered at the front (found by carrying the front frame's
    shown part along the layer's own mesh) is what the turn revealed; how much is drawn in it is compared with the
    back hair that was in view all along. Also: how far the face's near edge was stretched, and whether the ears show.
    """
    out: dict = {}
    front_picture, picture = clip.rgba(front_frame), clip.rgba(frame)
    front_verts, verts = clip.verts(front_frame), clip.verts(frame)
    near_is_right = direction < 0
    h, w = picture.shape[:2]
    xs = np.arange(w)[None, :].repeat(h, axis=0)
    near_side = xs > turned["eye_mid"][0] if near_is_right else xs < turned["eye_mid"][0]
    revealed_all = np.zeros((h, w), dtype=bool)
    always_all = np.zeros((h, w), dtype=bool)
    solo_rgb = None
    for name in clip.names("back-hair"):
        layer = clip.by_name[name]
        solo_front, solo = clip.solo(front_frame, name), clip.solo(frame, name)
        if solo_front is None or solo is None:
            continue
        shown_front, shown = clip.shown(front_frame, name)[1], clip.shown(frame, name)[1]
        carried = carry_mask(shown_front, layer.tris, front_verts[layer.index]["drawn"], verts[layer.index]["drawn"])
        carried = cv2.dilate(carried.astype(np.uint8), np.ones((9, 9), np.uint8)).astype(bool)
        revealed_all |= shown & ~carried & near_side
        always_all |= shown & carried
        solo_rgb = on_white(solo) if solo_rgb is None else solo_rgb
    revealed_all = cv2.morphologyEx(revealed_all.astype(np.uint8), cv2.MORPH_OPEN, np.ones((5, 5), np.uint8)).astype(bool)
    rgb = on_white(picture)
    head_area = front["head"]["width"] ** 2
    out["back_hair_revealed"] = {"pixels": int(revealed_all.sum()), "percent_of_head_width_squared": 100 * revealed_all.sum() / head_area, "detail": detail(rgb, revealed_all), "detail_of_hair_always_in_view": detail(rgb, always_all)}
    a, b = out["back_hair_revealed"]["detail"], out["back_hair_revealed"]["detail_of_hair_always_in_view"]
    if a and b:
        out["back_hair_revealed"]["gradient_ratio"] = a["mean_gradient"] / b["mean_gradient"]
        out["back_hair_revealed"]["lines_ratio"] = a["lines_share"] / max(1e-6, b["lines_share"])

    # The face's near edge: how its triangles within the near fifth of the face are stretched across (front → turned).
    # A triangle is the face's if any texel inside it carries paint, and counts for the share of it that does (not
    # only those with all three corners on paint: the edge is made of the others).
    for name in clip.names("face"):
        layer = clip.by_name[name]
        texels, paint = clip.triangle_paint(layer)
        p0, p1 = front_verts[layer.index]["drawn"], verts[layer.index]["drawn"]
        keep = paint > 0
        if not keep.any():
            continue
        tris = layer.tris[keep]
        paint_share = paint[keep] / texels[keep]
        cx = p0[tris][:, :, 0].mean(axis=1)
        painted = clip.painted(layer)
        lo, hi = p0[painted][:, 0].min(), p0[painted][:, 0].max()
        near = cx > hi - 0.2 * (hi - lo) if near_is_right else cx < lo + 0.2 * (hi - lo)
        far = cx < lo + 0.2 * (hi - lo) if near_is_right else cx > hi - 0.2 * (hi - lo)

        def stretch(pick: np.ndarray) -> dict:
            a0, b0, c0 = (p0[tris[pick][:, i]] for i in range(3))
            a1, b1, c1 = (p1[tris[pick][:, i]] for i in range(3))
            m0 = np.stack([b0 - a0, c0 - a0], axis=2)
            m1 = np.stack([b1 - a1, c1 - a1], axis=2)
            ok = np.abs(np.linalg.det(m0)) > 1e-6
            g = m1[ok] @ np.linalg.inv(m0[ok])
            sv = np.linalg.svd(g, compute_uv=False)
            area = np.abs(np.linalg.det(m0[ok])) * paint_share[pick][ok]  # of paint, at the front
            across = np.linalg.norm(g[:, :, 0], axis=1)  # how a horizontal unit is drawn
            return {"median_across": weighted_median(across, area), "across_over_1_3_share": float(area[across > 1.3].sum() / area.sum()), "across_under_0_6_share": float(area[across < 0.6].sum() / area.sum()),
                    "median_largest_stretch": weighted_median(sv[:, 0], area), "largest_stretch_p95": float(np.percentile(sv[:, 0], 95)), "paint_checked_share": float(clip.paint_under(layer, keep) / max(1, clip.paint_under(layer)))}

        out[f"face_edge:{name}"] = {"near": stretch(near), "far": stretch(far)}
    out["ears"] = {name: {"side": part.get("side_at_turn"), "shown_front": front["parts"].get(name, {}).get("shown"), "shown_turned": part["shown"], "pixels": part["pixels"]} for name, part in turned["parts"].items() if part["role"] == "ears"}
    for name, ear in out["ears"].items():
        ear["side"] = "near" if (turned["parts"][name]["center"][0] > turned["eye_mid"][0]) == near_is_right else "far"

    # Evidence: the near side at the front, at the turn (what the turn revealed outlined), and the back hair alone.
    y0 = int(max(0, front["hair"]["rows"][0] - 0.75 * front["hair"]["width"] / 2))
    y1 = int(min(h, front["face"]["chin"][1] + 110))

    def crop(image: np.ndarray, f: dict) -> np.ndarray:
        mid = f["eye_mid"][0]
        edge = f["hair"]["right"] + 40 if near_is_right else f["hair"]["left"] - 40
        x0, x1 = (int(mid - 40), int(min(w, edge))) if near_is_right else (int(max(0, edge)), int(mid + 40))
        width = int(front["hair"]["width"] / 2 + 100)
        x0, x1 = (x0, min(w, x0 + width)) if near_is_right else (max(0, x1 - width), x1)
        tile = np.full((y1 - y0, width, 3), 255, dtype=np.uint8)
        piece = image[y0:y1, x0:x1]
        tile[:, : piece.shape[1]] = piece
        return cv2.resize(tile, None, fx=2, fy=2, interpolation=cv2.INTER_CUBIC)

    marked = rgb.copy()
    contours, _ = cv2.findContours(revealed_all.astype(np.uint8), cv2.RETR_EXTERNAL, cv2.CHAIN_APPROX_NONE)
    cv2.drawContours(marked, contours, -1, (255, 0, 0), 1)
    tiles = [label(crop(on_white(front_picture), front), "front"), label(crop(rgb, turned), "full turn"), label(crop(marked, turned), "revealed back hair outlined")]
    if solo_rgb is not None:
        tiles.append(label(crop(solo_rgb, turned), "back hair alone"))
    return out, np.hstack(tiles)


def draw_points(clip: Clip, frame: int, f: dict, title: str) -> np.ndarray:
    """The key frame on white with what was read off it marked."""
    image = clip.on_white(frame).copy()
    h = image.shape[0]

    def line(x: float, y0: float, y1: float, color: tuple[int, int, int]) -> None:
        cv2.line(image, (int(round(x)), int(y0)), (int(round(x)), int(y1)), color, 2, cv2.LINE_AA)

    def dot(p, color: tuple[int, int, int], r: int = 5) -> None:
        cv2.circle(image, (int(round(p[0])), int(round(p[1]))), r + 2, (255, 255, 255), -1, cv2.LINE_AA)
        cv2.circle(image, (int(round(p[0])), int(round(p[1]))), r, color, -1, cv2.LINE_AA)

    if "hair" in f:
        y0, y1 = f["hair"]["rows"]
        for x in (f["hair"]["left"], f["hair"]["right"]):
            line(x, y0 - 60, y1 + 60, (0, 90, 255))
        line(f["hair"]["center"], y0 - 110, y1 + 110, (0, 90, 255))
    if "eye_mid" in f:
        line(f["eye_mid"][0], f["eye_mid"][1] - 80, f["eye_mid"][1] + 80, (230, 0, 0))
        for side in f["iris"]:
            dot(f["iris"][side]["center"], (0, 170, 0))
    if "face" in f:
        for x in (f["face"]["left"], f["face"]["right"]):
            line(x, f["face"]["cheek_row"] - 25, f["face"]["cheek_row"] + 25, (255, 140, 0))
        dot(f["face"]["chin"], (220, 0, 220))
    if "neck" in f:
        line(f["neck"]["center"], f["neck"]["rows"][0], min(h - 1, f["neck"]["rows"][1] + 30), (0, 190, 200))
    if "nose" in f:
        dot(f["nose"], (120, 60, 0), 3)
    if "mouth" in f:
        dot(f["mouth"], (200, 0, 60), 3)
    for part in f.get("parts", {}).values():
        if part["role"] in ("ears", "headwear"):
            dot(part["center"], (250, 210, 0) if part["role"] == "ears" else (40, 40, 40), 4)
    return label(image, title)


# ---------------------------------------------------------------------------------------------------------------------
# Clips
# ---------------------------------------------------------------------------------------------------------------------

def measure_yaw(clip: Clip, evidence: Path | None, name: str, head_width: float) -> dict:
    keys = clip.keys()
    front = features(clip, keys["front"])
    # The width percentages are of: the one the whole measuring uses (given with --head-width, it overrules the frame's).
    front.setdefault("head", {})["width"] = head_width
    out = {"front": front, "view": clip.view, "drawn": {k: clip.frames[v - 1]["drawn"] for k, v in keys.items()}}
    tiles = [draw_points(clip, keys["front"], front, "front")]
    for key, direction in (("left", -1), ("right", 1)):
        turned = features(clip, keys[key])
        out[key] = {"features": turned, **turn_measure(front, turned, direction)}
        if all(k in f for f in (front, turned) for k in ("eye_mid", "hair", "face")):
            out[key]["reveal"], picture = reveal(clip, keys["front"], keys[key], front, turned, direction)
        else:  # the near side is told by the eyes' middle
            out[key]["reveal"], picture = None, None
        if evidence and picture is not None:
            save_rgb(evidence / f"{name}-近侧露出-{'左转' if direction < 0 else '右转'}.jpg", picture, 88)
        tiles.append(draw_points(clip, keys[key], turned, f"{key}: yaw {clip.frames[keys[key] - 1]['drawn']['headYaw']:+.2f}"))
    if evidence:
        save_rgb(evidence / f"{name}-转头测点.jpg", np.hstack(tiles), 88)
    return out


def hanging_layers(clip: Clip) -> list:
    """Layers that hang and swing: hair, what is worn on the head, ears and neck, and garment pieces cut out to swing."""
    out = []
    for layer in clip.layers:
        piece = layer.role in ("topwear", "bottomwear") and ":" in layer.name
        if layer.role in ("front-hair", "back-hair", "earwear", "headwear", "objects", "neckwear") or piece:
            out.append(layer)
    return out


def probes(layer, painted: np.ndarray, columns: int = 1) -> list[tuple[str, np.ndarray, np.ndarray, np.ndarray]]:
    """For a layer: (label, root, middle and tip vertex indices): the top 15 %, the middle 20 % and the bottom 15 %
    of the vertices `painted` picks, by rest height. Only for a layer with no paint under its mesh (then all of them):
    otherwise paint_probes, which follows the paint itself.

    A wide layer (back hair) is cut into `columns` by rest x, each with its own tip, so the two sides are told apart.
    """
    rest = layer.rest
    out = []
    xs = rest[:, 0]
    if painted.sum() < 4:
        return out
    edges = np.linspace(xs[painted].min(), xs[painted].max() + 1e-6, columns + 1)
    for c in range(columns):
        inside = np.nonzero((xs >= edges[c]) & (xs < edges[c + 1]) & painted)[0]
        if len(inside) < 4:
            continue
        ys = rest[inside, 1]
        span = ys.max() - ys.min()
        if span < 4:
            continue
        tips = inside[ys >= ys.max() - 0.15 * span]
        roots = inside[ys <= ys.min() + 0.15 * span]
        middle = inside[np.abs(ys - (ys.min() + 0.5 * span)) <= 0.1 * span]
        if len(middle) == 0:
            middle = roots
        out.append((layer.name if columns == 1 else f"{layer.name}#{c + 1}/{columns}", roots, middle, tips))
    return out


def paint_probes(clip: Clip, layer, columns: int = 1) -> list[tuple[str, np.ndarray, np.ndarray, np.ndarray]]:
    """For a layer: (label, root, middle and tip), each a weighting of its vertices (they sum to 1) that is where a
    slice of its paint is drawn: the top 15 %, the middle 20 % and the bottom 15 % of its paint by rest height, each
    slice's texels averaged. A texel is drawn at its barycentric weights times its triangle's vertices
    (Clip.paint_points), so this follows the paint however coarse the mesh and however far its vertices lie from the
    paint (a real layer has 9–36 vertices, a lock of hair often none on it).

    A wide layer (back hair) is cut into `columns` by rest x, each with its own tip, so the two sides are told apart.
    """
    corners, bary = clip.paint_points(layer)
    out = []
    if len(corners) < 4:
        return out
    at = np.einsum("kj,kjd->kd", bary, layer.rest[corners])  # each texel's place at rest
    xs, ys = at[:, 0], at[:, 1]

    def weighting(pick: np.ndarray) -> np.ndarray:
        w = np.zeros(layer.count)
        np.add.at(w, corners[pick].ravel(), bary[pick].ravel())
        return w / pick.sum()

    edges = np.linspace(xs.min(), xs.max() + 1e-6, columns + 1)
    for c in range(columns):
        inside = (xs >= edges[c]) & (xs < edges[c + 1])
        if inside.sum() < 4:
            continue
        top, bottom = ys[inside].min(), ys[inside].max()
        span = bottom - top
        if span < 4:
            continue
        tips = inside & (ys >= bottom - 0.15 * span)
        roots = inside & (ys <= top + 0.15 * span)
        middle = inside & (np.abs(ys - (top + 0.5 * span)) <= 0.1 * span)
        if not middle.any():
            middle = roots
        out.append((layer.name if columns == 1 else f"{layer.name}#{c + 1}/{columns}", weighting(roots), weighting(middle), weighting(tips)))
    return out


def vertex_weighting(layer, picks: np.ndarray) -> np.ndarray:
    w = np.zeros(layer.count)
    w[picks] = 1 / len(picks)
    return w


def track_hanging(clip: Clip) -> tuple[list[dict], dict[str, np.ndarray]]:
    """Per frame, each hanging probe's tip and root (frame pixels), and the tip without the hair's own follow-through."""
    plan = []
    for layer in hanging_layers(clip):
        # Where the paint is, not where the vertices are: a layer holding one lock in a wide box has most of its mesh
        # bare, and the bare cells' bottom row, which the lock's swing hardly reaches, would be its "tip" (a lock
        # hanging straight down then reads as following the head); and a coarse mesh may have no vertex on its lock at
        # all. A garment's piece shares the garment's whole mesh, so the same holds for it. Only a layer with no paint
        # under its mesh (none to be found) is probed by its whole mesh's vertices.
        columns = 3 if layer.role == "back-hair" else 1
        found = paint_probes(clip, layer, columns)
        whole = not found and layer.role not in ("topwear", "bottomwear")
        if whole:
            found = [(name, vertex_weighting(layer, roots), vertex_weighting(layer, middle), vertex_weighting(layer, tips)) for name, roots, middle, tips in probes(layer, np.ones(layer.count, dtype=bool), columns)]
        for name, roots, middle, tips in found:
            plan.append((name, layer, roots, middle, tips, "whole mesh" if whole else "paint"))
    n = clip.n()
    series = {name: np.full((n, 8), np.nan) for name, *_ in plan}
    opacity = {name: np.zeros(n) for name, *_ in plan}
    for i in range(n):
        verts = clip.verts(i + 1)
        for name, layer, roots, middle, tips, _ in plan:
            v = verts[layer.index]
            opacity[name][i] = v["opacity"]
            tip = tips @ v["drawn"]
            root = roots @ v["drawn"]
            mid = middle @ v["drawn"]
            base = tips @ v["base"] if v["base"] is not None else (np.nan, np.nan)
            series[name][i] = (*tip, *root, *base, *mid)
    h, w = clip.view["height"], clip.view["width"]
    info = []
    for name, layer, roots, middle, tips, probed in plan:
        tip = series[name][0][:2]
        info.append({"name": name, "layer": layer.name, "role": layer.role, "length": float(np.linalg.norm(tips @ layer.rest - roots @ layer.rest) * clip.view["scale"]),
                     "visible": bool(opacity[name].max() > 0.5), "tip_in_frame": bool(0 <= tip[0] < w and 0 <= tip[1] < h), "probed_on": probed})
    return info, series


def head_series(clip: Clip, axis: str) -> np.ndarray:
    return np.array([frame["drawn"][axis] for frame in clip.frames])


# When a hold's end is at rest: one rule with the recorder's (scripts/quality-still.json, explained in
# scripts/quality-rules.ts), so that what the recorder held until it was still is at rest here.
_RULE = json.loads((Path(__file__).parent / "quality-still.json").read_text())
STILL = _RULE["settledPx"]  # px


def rest_window(fps: float) -> int:
    """The frames the rule looks back over at a hold's end: `seconds` of them, the last frame included."""
    return int(round(_RULE["seconds"] * fps)) + 1


def at_rest(signal: np.ndarray, stop: int, end: int, fps: float = 30, still: float = STILL, held_still: bool | None = None) -> tuple[bool, float]:
    """Whether `signal` has come to rest by `end`, the last frame of a hold begun at `stop`, and how far it still
    moves there: its range over the rest_window(fps) frames (`seconds` of the rule, whatever the frame rate) that end
    at `end`. All of the window, not its last few frames: a swing of ±1.2 px with a period of about a second looks
    still over 10 frames at its turning point, and is back where it was a second earlier. A hold
    shorter than the window cannot show it, and is not called at rest. `held_still`: what the recorder said of the
    hold's end (the clip's `held.still`); a hold it did not call still (one that reached the --settle cap still
    moving) is not at rest whatever this tip does."""
    window = rest_window(fps)
    seen = signal[max(stop, end - window + 1) : end + 1]
    moving = float(seen.max() - seen.min())
    if end - stop < window - 1:
        return False, moving
    return moving <= still and held_still is not False, moving


def rest_place(signal: np.ndarray, end: int, fps: float = 30) -> float:
    """Where a tip at rest rests: its mean over the hold's last third of a second."""
    k = max(1, int(round(fps / 3)))
    return float(signal[end - k + 1 : end + 1].mean())


def settle_stats(signal: np.ndarray, start: int, stop: int, end: int, threshold: float = 2.0, fps: float = 30, held_still: bool | None = None) -> dict:
    """How a tip comes to rest after the head stops.

    `signal`: the tip's position along the motion, frame pixels. `start`: the frame the head sets off (index), `stop`:
    the frame the head has arrived (within 2 % of its travel), `end`: the last frame of the hold. Its resting place is
    its mean over the hold's last third of a second (rest_place), if it is at rest by then (at_rest). Lag: frames
    between the head and the tip each covering 90 % of their own travel. Overshoots: times it goes past its resting place by more than
    `threshold` px and comes back. Settled: the first frame after which it stays within `threshold` px, counted from
    the head's stop.

    If it is not at rest when the hold ends there is no resting place, and nothing is counted from the place it
    happened to be at: `settled` is False, `settle` reads "≥N" with N the frames the hold lasted (it had not come to
    rest in them), and travel, lag, overshoots and the settling frame are None. Record a longer hold
    (scripts/quality-record.ts `--settle`).
    """
    rested, moving = at_rest(signal, stop, end, fps, held_still=held_still)
    out: dict = {"settled": rested, "moving_at_hold_end_px": moving, "hold_frames": end - stop}
    if not rested:
        out.update({"settle": f"≥{end - stop}", "settle_frames": None, "settle_frames_at_least": end - stop, "travel": None, "final": None, "position_at_hold_end": float(signal[end]),
                    "peak_after_stop": None, "overshoots": None, "overshoot_px": None, "swings": None, "reach90_frame": None})
        return out
    final = rest_place(signal, end, fps)
    origin = float(signal[start])
    travel = final - origin
    after = signal[stop : end + 1] - final
    out.update({"travel": travel, "final": final})
    beyond = np.nonzero(np.abs(after) > threshold)[0]
    out["settle_frames"] = int(beyond[-1] + 1) if len(beyond) else 0
    out["settle"] = str(out["settle_frames"])
    out["peak_after_stop"] = float(np.abs(after).max()) if len(after) else 0.0
    # Excursions past the resting place, on the far side from where it came (or either side when it hardly travelled).
    if len(after):
        out["peak_frame_after_stop"] = int(np.abs(after).argmax())
    sign = np.sign(travel) if abs(travel) > threshold else 0
    state = 0
    overshoots = 0
    swings = 0
    largest = 0.0
    for value in signal[start : end + 1] - final:
        side = 1 if value > threshold else -1 if value < -threshold else 0
        if side != 0 and side != state:
            if state != 0 or (sign != 0 and side == sign) or sign == 0:
                swings += 1
            if sign != 0 and side == sign:
                overshoots += 1
            state = side
        if sign != 0 and value * sign > largest:
            largest = float(value * sign)
    out["overshoots"] = overshoots
    out["overshoot_px"] = largest
    out["swings"] = swings
    if abs(travel) > threshold:
        progress = (signal[start : end + 1] - origin) / travel
        reached = np.nonzero(progress >= 0.9)[0]
        out["reach90_frame"] = int(reached[0]) if len(reached) else None
    return out


def measure_stop(clip: Clip, axis: str, data: Path | None, name: str, head_width: float) -> dict:
    """The sudden stop: how far behind each hanging thing is, how often it goes past, and when it is still."""
    info, series = track_hanging(clip)
    head = head_series(clip, axis)
    asked = np.array([frame["asked"][axis] for frame in clip.frames])
    keys = clip.keys()
    out = {"axis": axis, "fps": clip.fps, "head_width": head_width, "events": []}
    if data:
        data.mkdir(parents=True, exist_ok=True)
        with (data / f"{name}-{clip.dir.name}-悬挂物.csv").open("w", newline="") as f:
            writer = csv.writer(f)
            header = ["frame", "t", f"asked_{axis}", f"drawn_{axis}"]
            for item in info:
                header += [f"{item['name']}|tip_x", f"{item['name']}|tip_y", f"{item['name']}|root_x", f"{item['name']}|root_y", f"{item['name']}|tip_without_physics_x", f"{item['name']}|tip_without_physics_y", f"{item['name']}|middle_x", f"{item['name']}|middle_y"]
            writer.writerow(header)
            for i, frame in enumerate(clip.frames):
                row = [frame["frame"], round(frame["t"], 4), round(float(asked[i]), 5), round(float(head[i]), 5)]
                for item in info:
                    row += [("" if np.isnan(v) else round(float(v), 2)) for v in series[item["name"]][i]]
                writer.writerow(row)
    # Each event: the head leaves one held pose for another.
    ordered = sorted(keys.items(), key=lambda kv: kv[1])
    for (_, a), (key_b, b) in zip(ordered, ordered[1:]):
        target = asked[b - 1]
        origin = asked[a - 1]
        if abs(target - origin) < 0.5:
            continue
        start = a - 1  # index of the last frame of the hold before
        travel = head[b - 1] - head[start]
        progress = (head[start:b] - head[start]) / travel
        head90 = int(np.nonzero(progress >= 0.9)[0][0])
        stop = start + int(np.nonzero(np.abs(progress - 1) <= 0.02)[0][0])
        ask_done = start + int(np.nonzero(np.abs(asked[start:b] - target) < 1e-6)[0][0])
        event = {"to": key_b, "from_frame": a, "asked_reached_frame": ask_done + 1, "head_reach90_frames": head90, "head_stop_frame": stop + 1, "head_stop_after_asked_frames": stop - ask_done, "hold_frames": b - 1 - stop,
                 # What the recorder said of the hold's end (older recordings say nothing): whether the whole figure was still.
                 "still_at_hold_end": (clip.frames[b - 1].get("held") or {}).get("still"), "not_settled": [], "things": []}
        for item in info:
            if not item["visible"]:
                continue
            s = series[item["name"]]
            # Across the picture, for a turn and for a tilt alike.
            tip = s[:, 0]
            stats = settle_stats(tip, start, stop, b - 1, fps=clip.fps, held_still=event["still_at_hold_end"])
            if stats.get("reach90_frame") is not None:
                stats["lag_frames"] = stats["reach90_frame"] - head90
            root = s[:, 2]
            hang = tip - root
            relative = settle_stats(hang, start, stop, b - 1, fps=clip.fps, held_still=event["still_at_hold_end"])
            base = s[:, 4]
            if not np.isnan(base).all():
                bend = tip - base
                stats["physics_offset_peak_px"] = float(np.nanmax(np.abs(bend[start:b])))
                stats["physics_offset_peak_frame_after_start"] = int(np.nanargmax(np.abs(bend[start:b])))
                stats["physics_offset_at_hold_end_px"] = float(bend[b - 1])
            if not stats["settled"] and item["tip_in_frame"]:
                event["not_settled"].append(item["name"])
            event["things"].append({**item, **stats, "relative_to_root": {k: relative[k] for k in ("settled", "settle", "settle_frames", "overshoots", "overshoot_px", "swings", "peak_after_stop", "travel")},
                                    "travel_percent_of_head": None if stats["travel"] is None else 100 * stats["travel"] / head_width})
        if event["not_settled"]:
            print(f"  ! {name} {clip.dir.name} → {key_b}: not at rest when the hold ended ({event['hold_frames']} frames): {', '.join(event['not_settled'])}; their settling reads ≥{event['hold_frames']} and they have no travel, lag or overshoot", file=sys.stderr)
        out["events"].append(event)
    return out


def measure_roll(clip: Clip) -> dict:
    """At each held tilt: how far the head is tilted (the line through the irises), and how far each hanging thing tilted with it."""
    keys = clip.keys()
    info, series = track_hanging(clip)
    out = {}

    def eye_line(frame: int) -> float | None:
        """The line through the irises' meshes, or None without an iris layer on each side."""
        verts = clip.verts(frame)
        centers = {}
        for side in ("L", "R"):
            names = [n for n in clip.names("irides", side) if "highlight" not in n]
            if not names:
                return None
            centers[side] = np.vstack([verts[clip.by_name[n].index]["drawn"] for n in names]).mean(axis=0)
        return math.degrees(math.atan2(centers["R"][1] - centers["L"][1], centers["R"][0] - centers["L"][0]))

    rest_line = eye_line(keys["front"])

    def lean(i: int, name: str, lower: bool = False) -> float:
        tip_x, tip_y, root_x, root_y = series[name][i][:4]
        if lower:
            root_x, root_y = series[name][i][6:8]
        return math.degrees(math.atan2(tip_x - root_x, tip_y - root_y))  # 0 = straight down, + toward image right

    for key in ("roll-neg", "roll-pos"):
        if key not in keys:
            continue
        frame = keys[key]
        line = eye_line(frame)
        # Without irises the head's tilt is not read off the picture, and nothing is said to follow it.
        head = None if line is None or rest_line is None else line - rest_line
        things = []
        for item in info:
            if not item["visible"] or item["length"] < 25:
                continue
            # A thing rigid on the head leans by −head (picture's y is down: the eye line turning + swings what hangs toward image left).
            change = lean(frame - 1, item["name"]) - lean(keys["front"] - 1, item["name"])
            lower = lean(frame - 1, item["name"], True) - lean(keys["front"] - 1, item["name"], True)
            follows = head is not None and abs(head) > 1e-6
            things.append({**item, "lean_at_rest_degrees": lean(keys["front"] - 1, item["name"]), "lean_change_degrees": change, "follows_head": change / -head if follows else None,
                           "lower_half_lean_change_degrees": lower, "lower_half_follows_head": lower / -head if follows else None})
        out[key] = {"frame": frame, "asked": clip.frames[frame - 1]["asked"]["headRoll"], "drawn": clip.frames[frame - 1]["drawn"]["headRoll"], "eye_line_degrees": head, "things": things}
    return out


def triangle_strain(layer, drawn: np.ndarray, rest_frame: np.ndarray) -> dict:
    """How a layer's triangles are drawn against the front frame: area ratios, and the larger stretch of each."""
    a, b, c = (rest_frame[layer.tris[:, i]] for i in range(3))
    da, db, dc = (drawn[layer.tris[:, i]] for i in range(3))
    e1, e2 = b - a, c - a
    f1, f2 = db - da, dc - da
    area0 = e1[:, 0] * e2[:, 1] - e1[:, 1] * e2[:, 0]
    area1 = f1[:, 0] * f2[:, 1] - f1[:, 1] * f2[:, 0]
    ok = np.abs(area0) > 1e-3
    ratio = area1[ok] / area0[ok]
    weights = np.abs(area0[ok])
    return {
        "area_under_half_share": float(weights[ratio < 0.5].sum() / weights.sum()),
        "area_over_1_5_share": float(weights[ratio > 1.5].sum() / weights.sum()),
        "flipped_share": float(weights[ratio <= 0].sum() / weights.sum()),
        "median_area_ratio": float(np.median(ratio)),
    }


def measure_pose(clip: Clip, key: str, front: dict, front_verts: list) -> dict:
    """A held pose against the front frame: how the face and eyes are squashed, and where the features went."""
    frame = clip.key(key)
    f = features(clip, frame)
    out = {"frame": frame, "drawn": clip.frames[frame - 1]["drawn"]}
    if "face" in f and "face" in front:
        out["face"] = {"width_percent": 100 * f["face"]["width"] / front["face"]["width"], "height_percent": 100 * f["face"]["height"] / front["face"]["height"], "box_width_percent": 100 * f["face"]["box_width"] / front["face"]["box_width"]}
    if "hair" in f and "hair" in front:
        out["hair_width_percent"] = 100 * f["hair"]["width"] / front["hair"]["width"]
    out["eyes"] = {}
    for side in ("L", "R"):
        eye = {}
        for part in ("lash", "white", "iris"):
            if side in f.get(part, {}) and side in front.get(part, {}):
                eye[part] = {"width_percent": 100 * f[part][side]["width"] / front[part][side]["width"], "height_percent": 100 * f[part][side]["height"] / front[part][side]["height"]}
        out["eyes"][side] = eye
    if "iris_distance" in f and "iris_distance" in front:
        out["iris_distance_ratio"] = f["iris_distance"] / front["iris_distance"]
        out["eye_line_degrees"] = f["eye_line_degrees"] - front["eye_line_degrees"]
        out["eye_mid_move"] = [f["eye_mid"][0] - front["eye_mid"][0], f["eye_mid"][1] - front["eye_mid"][1]]
    if "mouth" in f and "mouth" in front and "eye_mid" in f and "eye_mid" in front:
        out["eye_to_mouth_percent"] = 100 * (f["mouth"][1] - f["eye_mid"][1]) / (front["mouth"][1] - front["eye_mid"][1])
    if "face" in f and "face" in front and "eye_mid" in f and "eye_mid" in front:
        out["eye_to_chin_percent"] = 100 * (f["face"]["chin"][1] - f["eye_mid"][1]) / (front["face"]["chin"][1] - front["eye_mid"][1])
        out["face_top_to_eye_percent"] = 100 * (f["eye_mid"][1] - f["face"]["top"]) / (front["eye_mid"][1] - front["face"]["top"])
    verts = clip.verts(frame)
    for role in ("face",):
        for n in clip.names(role):
            layer = clip.by_name[n]
            out[f"mesh:{n}"] = triangle_strain(layer, verts[layer.index]["drawn"], front_verts[layer.index]["drawn"])
    out["features"] = f
    return out


def measure_poses(clip: Clip, keys: list[str], evidence: Path | None, name: str, title: str) -> dict:
    front_frame = clip.key("front")
    front = features(clip, front_frame)
    front_verts = clip.verts(front_frame)
    out = {"front": front}
    tiles = [label(clip.on_white(front_frame), "front")]
    for key in keys:
        if key not in clip.keys():
            continue
        out[key] = measure_pose(clip, key, front, front_verts)
        tiles.append(label(clip.on_white(clip.key(key)), key))
    if evidence:
        save_rgb(evidence / f"{name}-{title}.jpg", np.hstack(tiles)[::2, ::2] if len(tiles) > 3 else np.hstack(tiles), 88)
    return out


def measure_expr(clip: Clip, evidence: Path | None, name: str) -> dict:
    """The closed smiling eyes and the open mouth at the front, turned left, and turned left and up."""
    keys = clip.keys()
    out = {}
    for key, frame in keys.items():
        item = {"frame": frame, "drawn": clip.frames[frame - 1]["drawn"]}
        for side in ("L", "R"):
            mask = clip.solo_mask(frame, clip.names("eye-close", side) + clip.names("eye-close2", side), OPAQUE)
            box = bbox(mask)
            if box:
                ys, xs = np.nonzero(mask)
                slope = float(np.polyfit(xs, ys, 1)[0])
                thickness = float(mask.sum() / (box[2] - box[0] + 1))
                item[f"closed_eye_{side}"] = {"width": box[2] - box[0] + 1, "height": box[3] - box[1] + 1, "tilt_degrees": math.degrees(math.atan(slope)), "mean_thickness": thickness}
        mouth = clip.solo_mask(frame, [n for layer_role in ("mouth-open", "mouth-wide", "mouth-round", "mouth-narrow") for n in clip.names(layer_role)], OPAQUE)
        box = bbox(mouth)
        if box:
            item["open_mouth"] = {"width": box[2] - box[0] + 1, "height": box[3] - box[1] + 1}
        out[key] = item
    if evidence:
        # The eyes and mouth, enlarged 2.5 times, one tile per held pose.
        tiles = []
        for key, frame in keys.items():
            image = clip.on_white(frame)
            verts = clip.verts(frame)
            points = np.vstack([verts[clip.by_name[n].index]["drawn"] for n in clip.names("eyewhite") + clip.names("mouth-close")])
            cx, cy = points[:, 0].mean(), points[:, 1].mean() + 10
            half = 190
            x0, y0 = int(max(0, min(image.shape[1] - 2 * half, cx - half))), int(max(0, min(image.shape[0] - 2 * half, cy - half)))
            crop = cv2.resize(image[y0 : y0 + 2 * half, x0 : x0 + 2 * half], None, fx=2.5, fy=2.5, interpolation=cv2.INTER_CUBIC)
            tiles.append(label(crop, key, scale=1.1))
        rows = [np.hstack(tiles[i : i + 3]) for i in range(0, len(tiles), 3)]
        save_rgb(evidence / f"{name}-表情放大.jpg", np.vstack([r for r in rows if r.shape[1] == rows[0].shape[1]]), 88)
    return out


def main() -> None:
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    options = {sys.argv[i]: sys.argv[i + 1] for i in range(len(sys.argv) - 1) if sys.argv[i].startswith("--")}
    args = [a for a in args if a not in options.values()]
    root, out_path = Path(args[0]), Path(args[1])
    evidence = Path(options["--evidence"]) if "--evidence" in options else None
    data = Path(options["--data"]) if "--data" in options else None
    name = options.get("--name", root.name)
    result: dict = {"name": name}

    def has(clip: str) -> bool:
        return (root / clip / "clip.json").exists()

    # What every percentage is of. Never a made-up width: with none to be read and none given, nothing is measured.
    head_width, head_from, hair_outline = None, None, None
    why: list[str] = []
    for folder in ("yaw", "pitch", "roll", "diag", "stop", "stop-roll"):
        if not has(folder):
            continue
        clip = Clip(root / folder)
        if "front" not in clip.keys():
            why.append(f"{folder}: no front frame")
            continue
        if not clip.frames[clip.key("front") - 1].get("solos"):
            why.append(f"{folder}: its front frame has no layers drawn alone (recorded with --no-solo)")
            continue
        front = features(clip, clip.key("front"))
        if "no_eyes" in front:
            why.append(f"{folder}: the head's width is read at the irises' height, about their middle, and its front frame has no two irises ({front['no_eyes']})")
        elif "head" not in front:
            why.append(f"{folder}: no face or hair drawn alone across the eyes' middle at their height")
        if "head" in front:
            head_width, head_from, hair_outline = front["head"]["width"], f"the front frame of {folder}", front.get("hair", {}).get("width")
            break
    if "--head-width" in options:
        head_width, head_from = float(options["--head-width"]), "--head-width"
    if head_width is None:
        raise SystemExit(f"{root}: no head width to be read, and percentages of the head's width cannot be worked out without it. "
                         + ("; ".join(why) if why else "it has none of the clips yaw, pitch, roll, diag, stop, stop-roll")
                         + ". Give the width in frame pixels with --head-width (what is placed against the irises then comes out as none).")
    result["head_width"] = {"px": head_width, "from": head_from, "hair_outline_px": hair_outline,
                            "rule": "at rest, at eye height: the run of face and hair the eyes' middle is in (gaps under 9 px closed); hair standing off the head there is not counted, hair touching it is"}
    if hair_outline and head_from != "--head-width" and abs(hair_outline / head_width - 1) > 0.03:
        result["head_width"]["warning"] = f"the hair's outline at eye height ({hair_outline:.0f} px) is not the head's width ({head_width:.0f} px): hair stands off the head there; what is measured on the hair's outline (its centre, its width) includes it"
        print(f"  ! {name}: {result['head_width']['warning']}", file=sys.stderr)
    if has("yaw"):
        clip = Clip(root / "yaw")
        result["package"] = clip.meta["package"]
        result["envelope"] = clip.meta["envelope"]
        result["yaw"] = measure_yaw(clip, evidence, name, head_width)
        # The same going at an ordinary pace (0.6 s each way, eased), beside the sudden stop below.
        result["yaw_dynamics"] = measure_stop(clip, "headYaw", data, name, head_width)
    if has("pitch"):
        result["pitch"] = measure_poses(Clip(root / "pitch"), ["up", "down"], evidence, name, "点头")
    if has("diag"):
        result["diag"] = measure_poses(Clip(root / "diag"), ["left-up", "right-up", "left-down", "right-down"], evidence, name, "斜向")
    if has("roll"):
        clip = Clip(root / "roll")
        result["roll"] = measure_roll(clip)
        result["roll_dynamics"] = measure_stop(clip, "headRoll", data, name, head_width)
        result["roll_poses"] = measure_poses(clip, ["roll-neg", "roll-pos"], evidence, name, "歪头")
    if has("stop"):
        result["stop"] = measure_stop(Clip(root / "stop"), "headYaw", data, name, head_width)
    if has("stop-roll"):
        result["stop_roll"] = measure_stop(Clip(root / "stop-roll"), "headRoll", data, name, head_width)
    if has("expr"):
        result["expr"] = measure_expr(Clip(root / "expr"), evidence, name)
    result["recorded"] = {folder: Clip(root / folder).meta.get("recorded") for folder in ("yaw", "pitch", "roll", "diag", "stop", "stop-roll", "expr") if has(folder)}
    out_path.parent.mkdir(parents=True, exist_ok=True)
    out_path.write_text(json.dumps(result, ensure_ascii=False, indent=1, default=lambda o: o.tolist() if hasattr(o, "tolist") else str(o)))
    print(f"{name}: {out_path}")


if __name__ == "__main__":
    main()
