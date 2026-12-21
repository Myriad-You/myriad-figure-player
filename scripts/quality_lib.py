"""Reads what scripts/quality-record.ts writes (one clip's folder) for scripts/quality-measure.py and friends.

Needs numpy, opencv-python(-headless) and Pillow.
"""

from __future__ import annotations

import json
from dataclasses import dataclass
from pathlib import Path

import cv2
import numpy as np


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
            atlas = cv2.imread(str(Path(self.meta["package"]) / "atlas.png"), cv2.IMREAD_UNCHANGED)
            alpha = atlas[..., 3] if atlas.ndim == 3 and atlas.shape[2] == 4 else np.full(atlas.shape[:2], 255, np.uint8)
            self._atlas = cv2.dilate((alpha >= 128).astype(np.uint8), np.ones((2 * reach + 1, 2 * reach + 1), np.uint8))
        h, w = self._atlas.shape
        x = np.clip(np.round(layer.uv[:, 0] * w - 0.5).astype(int), 0, w - 1)
        y = np.clip(np.round(layer.uv[:, 1] * h - 0.5).astype(int), 0, h - 1)
        return self._atlas[y, x] > 0

    def names(self, role: str, side: str | None = None) -> list[str]:
        return [layer.name for layer in self.layers if layer.role == role and (side is None or layer.side == side)]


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
