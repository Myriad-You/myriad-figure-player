"""Reads what scripts/quality-record.ts writes (one clip's folder) for scripts/quality-measure.py and friends.

Needs numpy and opencv-python(-headless).
"""

from __future__ import annotations

import json
import sys
from dataclasses import dataclass
from pathlib import Path

try:
    import cv2
    import numpy as np
except ImportError as error:  # said at once and plainly: the system's python3 has neither
    raise SystemExit(f"{sys.executable} lacks {error.name}: the quality scripts need numpy and opencv-python (run them with a python that has both; scripts/quality-sweep.ts takes it from $QUALITY_PYTHON)") from None


@dataclass
class Layer:
    index: int
    name: str
    role: str
    side: str | None
    start: int  # first vertex in the concatenated rest / uv arrays
    count: int
    base: bool
    rest: np.ndarray  # (count, 2) canvas pixels
    uv: np.ndarray  # (count, 2)
    tris: np.ndarray  # (n, 3)


class Clip:
    def __init__(self, folder: str | Path):
        self.dir = Path(folder)
        self.meta = json.loads((self.dir / "clip.json").read_text())
        self.view = self.meta["view"]
        self.fps = self.meta["fps"]
        self.frames = self.meta["frames"]
        rest = np.fromfile(self.dir / "static/rest.f32", dtype=np.float32).reshape(-1, 2)
        uv = np.fromfile(self.dir / "static/uv.f32", dtype=np.float32).reshape(-1, 2)
        indices = np.fromfile(self.dir / "static/indices.u16", dtype=np.uint16)
        self.layers: list[Layer] = []
        at = 0
        iat = 0
        for i, layer in enumerate(self.meta["layers"]):
            n = layer["vertices"]
            tris = indices[iat : iat + layer["indices"]].reshape(-1, 3).astype(np.int64)
            self.layers.append(Layer(i, layer["name"], layer["role"], layer["side"], at, n, layer["base"], rest[at : at + n], uv[at : at + n], tris))
            at += n
            iat += layer["indices"]
        self.by_name = {layer.name: layer for layer in self.layers}
        self._atlas: np.ndarray | None = None
        self._alpha: np.ndarray | None = None
        self._paint: dict[int, tuple[np.ndarray, np.ndarray]] = {}
        self._points: dict[int, tuple[np.ndarray, np.ndarray]] = {}

    # --- frames ---------------------------------------------------------------------------------------------------
    def n(self) -> int:
        return len(self.frames)

    def key(self, name: str) -> int:
        """The frame number (1-based) of the key frame `name`."""
        for frame in self.frames:
            if frame.get("key") == name:
                return frame["frame"]
        raise KeyError(name)

    def keys(self) -> dict[str, int]:
        return {frame["key"]: frame["frame"] for frame in self.frames if frame.get("key")}

    def rgba(self, frame: int) -> np.ndarray:
        """Frame `frame` (1-based), straight RGBA uint8, (h, w, 4)."""
        image = cv2.imread(str(self.dir / f"frames/{frame:04d}.png"), cv2.IMREAD_UNCHANGED)
        return cv2.cvtColor(image, cv2.COLOR_BGRA2RGBA)

    def on_white(self, frame: int) -> np.ndarray:
        """Frame `frame` laid on white, RGB uint8."""
        return on_white(self.rgba(frame))

    def to_frame(self, points: np.ndarray) -> np.ndarray:
        """Canvas pixels to frame pixels."""
        v = self.view
        return points * v["scale"] - np.array([v["x0"], v["y0"]], dtype=np.float64)

    def verts(self, frame: int) -> list[dict]:
        """Per layer: opacity, drawn (count, 2) in frame pixels, base (hair without its follow-through) or None."""
        blob = np.fromfile(self.dir / f"verts/{frame:04d}.f32", dtype=np.float32)
        out = []
        at = 0
        for layer in self.layers:
            opacity = float(blob[at])
            at += 1
            drawn = self.to_frame(blob[at : at + layer.count * 2].reshape(-1, 2).astype(np.float64))
            at += layer.count * 2
            base = None
            if layer.base:
                base = self.to_frame(blob[at : at + layer.count * 2].reshape(-1, 2).astype(np.float64))
                at += layer.count * 2
            out.append({"opacity": opacity, "drawn": drawn, "base": base})
        return out

    def solo(self, frame: int, name: str) -> np.ndarray | None:
        """Layer `name` drawn alone at key frame `frame`: straight RGBA the size of the frame, or None if not drawn."""
        record = self.frames[frame - 1]
        for solo in record.get("solos", []):
            if solo["name"] == name:
                crop = cv2.cvtColor(cv2.imread(str(self.dir / solo["file"]), cv2.IMREAD_UNCHANGED), cv2.COLOR_BGRA2RGBA)
                full = np.zeros((self.view["height"], self.view["width"], 4), dtype=np.uint8)
                full[solo["y"] : solo["y"] + solo["height"], solo["x"] : solo["x"] + solo["width"]] = crop
                return full
        return None

    def seen(self, frame: int, name: str) -> np.ndarray | None:
        """Where layer `name` is seen in the picture at key frame `frame` (a mask the size of the frame), or None if
        it is not drawn: where the picture changes when the layer is taken out of it, as the recorder found by drawing
        it so. Not by colour: an ear under a cheek of the same skin colour is seen nowhere.
        """
        record = self.frames[frame - 1]
        for solo in record.get("solos", []):
            if solo["name"] == name:
                if "seenFile" not in solo:
                    raise SystemExit(f"{self.dir}: recorded before the recorder saved where each layer is seen; record it again (scripts/quality-record.ts)")
                crop = cv2.imread(str(self.dir / solo["seenFile"]), cv2.IMREAD_UNCHANGED)
                full = np.zeros((self.view["height"], self.view["width"]), dtype=bool)
                full[solo["y"] : solo["y"] + solo["height"], solo["x"] : solo["x"] + solo["width"]] = crop[..., 3] > 0
                return full
        return None

    def shown(self, frame: int, name: str, solid: int = 200) -> tuple[np.ndarray, np.ndarray] | None:
        """For layer `name` at key frame `frame`: its solid pixels (alpha ≥ `solid` drawn alone), and those of them
        seen in the picture. None if it is not drawn."""
        solo = self.solo(frame, name)
        if solo is None:
            return None
        mask = solo[..., 3] >= solid
        return mask, mask & self.seen(frame, name)

    def solo_mask(self, frame: int, names: list[str], threshold: int = 96) -> np.ndarray:
        """Where any of the layers `names`, drawn alone, is at least `threshold` opaque."""
        mask = np.zeros((self.view["height"], self.view["width"]), dtype=bool)
        for name in names:
            solo = self.solo(frame, name)
            if solo is not None:
                mask |= solo[..., 3] >= threshold
        return mask

    def painted(self, layer: Layer, reach: int = 3) -> np.ndarray:
        """Per vertex of `layer`: whether the atlas has paint (alpha ≥ 128) within `reach` texels of it.

        A garment's piece cut out to swing shares the whole garment's mesh; only the vertices under its own paint say
        where the piece is.
        """
        if self._atlas is None:
            self._atlas = cv2.dilate(self.alpha().astype(np.uint8), np.ones((2 * reach + 1, 2 * reach + 1), np.uint8))
        h, w = self._atlas.shape
        x = np.clip(np.round(layer.uv[:, 0] * w - 0.5).astype(int), 0, w - 1)
        y = np.clip(np.round(layer.uv[:, 1] * h - 0.5).astype(int), 0, h - 1)
        return self._atlas[y, x] > 0

    def paint_points(self, layer: Layer) -> tuple[np.ndarray, np.ndarray]:
        """Every atlas texel of `layer`'s paint, as a point of its mesh: the vertices of the triangle it lies in (k, 3)
        and its barycentric weights there (k, 3). Wherever the mesh is drawn, the texel is drawn at the weights times
        those vertices (a triangle is drawn affinely), so following these follows the paint itself, however far the
        mesh's vertices lie from it. A texel under more than one triangle is taken once, in the first."""
        if layer.index not in self._points:
            self._points[layer.index] = paint_points(self.alpha(), layer.uv, layer.tris)
        return self._points[layer.index]

    def alpha(self) -> np.ndarray:
        """Where the atlas has paint (alpha ≥ 128), (h, w) bool."""
        if self._alpha is None:
            atlas = cv2.imread(str(Path(self.meta["package"]) / "atlas.png"), cv2.IMREAD_UNCHANGED)
            if atlas is None:
                raise SystemExit(f"no atlas at {Path(self.meta['package']) / 'atlas.png'} (the package the clip was recorded from)")
            self._alpha = (atlas[..., 3] >= 128) if atlas.ndim == 3 and atlas.shape[2] == 4 else np.ones(atlas.shape[:2], dtype=bool)
        return self._alpha

    def triangle_paint(self, layer: Layer) -> tuple[np.ndarray, np.ndarray]:
        """Per triangle of `layer`: how many atlas texels it covers, and how many of those carry paint."""
        if layer.index not in self._paint:
            self._paint[layer.index] = triangle_paint(self.alpha(), layer.uv, layer.tris)
        return self._paint[layer.index]

    def paint_under(self, layer: Layer, pick: np.ndarray | None = None) -> int:
        """The layer's paint, in atlas texels, under its triangles (those `pick` picks, or all), each texel once."""
        return paint_under(self.alpha(), layer.uv, layer.tris if pick is None else layer.tris[pick])

    def names(self, role: str, side: str | None = None) -> list[str]:
        return [layer.name for layer in self.layers if layer.role == role and (side is None or layer.side == side)]


def _texel_triangles(alpha: np.ndarray, uv: np.ndarray, tris: np.ndarray, weights: bool = False):
    """Each triangle's place in the atlas: (x0, y0, mask over its box, the paint in its box), and with `weights` each
    texel's barycentric weights over its box (h, w, 3). Texel centres decide."""
    h, w = alpha.shape
    points = uv.astype(np.float64) * [w, h]
    for t in tris:
        p = points[t]
        x0, y0 = np.floor(p.min(axis=0)).astype(int)
        x1, y1 = np.ceil(p.max(axis=0)).astype(int)
        x0, y0, x1, y1 = max(0, x0), max(0, y0), min(w, x1 + 1), min(h, y1 + 1)
        if x1 <= x0 or y1 <= y0:
            yield (x0, y0, None, None, None) if weights else (x0, y0, None, None)
            continue
        gx, gy = np.meshgrid(np.arange(x0, x1) + 0.5, np.arange(y0, y1) + 0.5)
        a, b, c = p
        den = (b[1] - c[1]) * (a[0] - c[0]) + (c[0] - b[0]) * (a[1] - c[1])
        if abs(den) < 1e-12:
            yield (x0, y0, None, None, None) if weights else (x0, y0, None, None)
            continue
        w0 = ((b[1] - c[1]) * (gx - c[0]) + (c[0] - b[0]) * (gy - c[1])) / den
        w1 = ((c[1] - a[1]) * (gx - c[0]) + (a[0] - c[0]) * (gy - c[1])) / den
        inside = (w0 >= 0) & (w1 >= 0) & (w0 + w1 <= 1)
        if weights:
            yield x0, y0, inside, alpha[y0:y1, x0:x1], np.stack([w0, w1, 1 - w0 - w1], axis=-1)
        else:
            yield x0, y0, inside, alpha[y0:y1, x0:x1]


def triangle_paint(alpha: np.ndarray, uv: np.ndarray, tris: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """Per triangle (uv into the atlas whose paint is `alpha`): the texels it covers, and those of them with paint.

    Whether a triangle carries paint is asked of its inside, not of its corners: a lock of hair a few triangles wide
    has most of its paint in triangles with a corner off the paint.
    """
    texels = np.zeros(len(tris), dtype=np.int64)
    paint = np.zeros(len(tris), dtype=np.int64)
    for i, (_, _, inside, under) in enumerate(_texel_triangles(alpha, uv, tris)):
        if inside is not None:
            texels[i] = int(inside.sum())
            paint[i] = int((inside & under).sum())
    return texels, paint


def paint_under(alpha: np.ndarray, uv: np.ndarray, tris: np.ndarray) -> int:
    """The paint under the triangles together, in texels, each texel counted once however many triangles cover it."""
    if len(tris) == 0:
        return 0
    h, w = alpha.shape
    points = uv[np.unique(tris)].astype(np.float64) * [w, h]
    ox, oy = max(0, int(np.floor(points[:, 0].min()))), max(0, int(np.floor(points[:, 1].min())))
    covered = np.zeros((max(1, min(h, int(np.ceil(points[:, 1].max())) + 1) - oy), max(1, min(w, int(np.ceil(points[:, 0].max())) + 1) - ox)), dtype=bool)
    for x0, y0, inside, under in _texel_triangles(alpha, uv, tris):
        if inside is not None:
            covered[y0 - oy : y0 - oy + inside.shape[0], x0 - ox : x0 - ox + inside.shape[1]] |= inside & under
    return int(covered.sum())


def paint_points(alpha: np.ndarray, uv: np.ndarray, tris: np.ndarray) -> tuple[np.ndarray, np.ndarray]:
    """The paint under the triangles, one entry per texel (each once): the vertices of the triangle it is in (k, 3)
    and its barycentric weights there (k, 3)."""
    corners, weights = [np.zeros((0, 3), dtype=np.int64)], [np.zeros((0, 3))]
    if len(tris) == 0:
        return corners[0], weights[0]
    taken = np.zeros(alpha.shape, dtype=bool)
    for t, (x0, y0, inside, under, bary) in zip(tris, _texel_triangles(alpha, uv, tris, weights=True)):
        if inside is None:
            continue
        box = taken[y0 : y0 + inside.shape[0], x0 : x0 + inside.shape[1]]
        new = inside & under & ~box
        box |= new
        ys, xs = np.nonzero(new)
        corners.append(np.repeat(t[None, :], len(xs), axis=0))
        weights.append(bary[ys, xs])
    return np.concatenate(corners), np.concatenate(weights)


def on_white(rgba: np.ndarray) -> np.ndarray:
    alpha = rgba[..., 3:4].astype(np.float32) / 255
    return (rgba[..., :3].astype(np.float32) * alpha + 255 * (1 - alpha)).round().astype(np.uint8)


def bbox(mask: np.ndarray) -> tuple[int, int, int, int] | None:
    """x0, y0, x1, y1 (inclusive) of a boolean mask."""
    ys, xs = np.nonzero(mask)
    if len(xs) == 0:
        return None
    return int(xs.min()), int(ys.min()), int(xs.max()), int(ys.max())


def centroid(mask: np.ndarray) -> tuple[float, float] | None:
    ys, xs = np.nonzero(mask)
    if len(xs) == 0:
        return None
    return float(xs.mean()), float(ys.mean())


def save_rgb(path: str | Path, rgb: np.ndarray, quality: int = 90) -> None:
    Path(path).parent.mkdir(parents=True, exist_ok=True)
    cv2.imwrite(str(path), cv2.cvtColor(rgb, cv2.COLOR_RGB2BGR), [cv2.IMWRITE_JPEG_QUALITY, quality])


def label(rgb: np.ndarray, text: str, at: tuple[int, int] = (12, 30), scale: float = 0.8, color=(20, 20, 20)) -> np.ndarray:
    """ASCII text on a copy of the picture (OpenCV's fonts have no CJK)."""
    out = rgb.copy()
    cv2.putText(out, text, at, cv2.FONT_HERSHEY_SIMPLEX, scale, (255, 255, 255), 4, cv2.LINE_AA)
    cv2.putText(out, text, at, cv2.FONT_HERSHEY_SIMPLEX, scale, color, 2, cv2.LINE_AA)
    return out
