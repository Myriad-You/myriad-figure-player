"""One recorded clip (scripts/quality-record.ts) checked frame by frame and written as a small mp4 on white.

    python scripts/quality-clip.py <clip dir> <out.mp4> <out.csv> [--prune]

The csv has, per frame: what was asked and what the stage drew (head turn, nod, tilt), how many pixels are drawn, and
how much the picture changed from the frame before (pixels differing by more than 8/255). It prints what a clip must
not have: a frame the same as the one before while the pose asked for was changing (a repeated frame), a first frame
drawn much less than the rest (recorded before the figure was whole), and ends of holds where the drawn pose is not the
one asked for. `--prune` then deletes the frames that are not key frames (the mp4 and the csv are what is kept).

Frames go to ffmpeg one by one through a pipe, in order: nothing is skipped or doubled by a filter.
"""

from __future__ import annotations

import csv
import subprocess
import sys
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).parent))
from quality_lib import Clip  # noqa: E402

AXES = ["headYaw", "headPitch", "headRoll", "lidL", "jaw", "eyeSmile"]


def main() -> int:
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    prune = "--prune" in sys.argv
    clip = Clip(args[0])
    mp4, table = Path(args[1]), Path(args[2])
    mp4.parent.mkdir(parents=True, exist_ok=True)
    table.parent.mkdir(parents=True, exist_ok=True)
    width, height = clip.view["width"], clip.view["height"]
    ffmpeg = subprocess.Popen(
        ["ffmpeg", "-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{width}x{height}", "-r", str(clip.fps), "-i", "-",
         "-c:v", "libx264", "-preset", "slow", "-crf", "20", "-pix_fmt", "yuv420p", "-movflags", "+faststart", str(mp4)],
        stdin=subprocess.PIPE,
    )
    rows = []
    before = None
    problems: list[str] = []
    for record in clip.frames:
        frame = record["frame"]
        rgba = clip.rgba(frame)
        alpha = rgba[..., 3:4].astype(np.float32) / 255
        rgb = (rgba[..., :3].astype(np.float32) * alpha + 255 * (1 - alpha)).round().astype(np.uint8)
        ffmpeg.stdin.write(rgb.tobytes())
        drawn = int((rgba[..., 3] > 0).sum())
        changed = -1 if before is None else int((np.abs(rgb.astype(np.int16) - before.astype(np.int16)).max(axis=2) > 8).sum())
        rows.append({"frame": frame, "t": round(record["t"], 4), "key": record.get("key", ""),
                     **{f"asked_{a}": round(record["asked"][a], 5) for a in AXES},
                     **{f"drawn_{a}": round(record["drawn"][a], 5) for a in AXES},
                     "pixels_drawn": drawn, "pixels_changed": changed})
        before = rgb
    ffmpeg.stdin.close()
    if ffmpeg.wait() != 0:
        raise SystemExit("ffmpeg failed")
    with table.open("w", newline="") as f:
        writer = csv.DictWriter(f, fieldnames=list(rows[0].keys()))
        writer.writeheader()
        writer.writerows(rows)

    median = float(np.median([r["pixels_drawn"] for r in rows]))
    if rows[0]["pixels_drawn"] < 0.9 * median:
        problems.append(f"frame 1 has {rows[0]['pixels_drawn']} pixels drawn, the clip's median is {median:.0f}: recorded before the figure was whole?")
    for prev, row in zip(rows, rows[1:]):
        moving = max(abs(row[f"drawn_{a}"] - prev[f"drawn_{a}"]) for a in AXES) > 0.004
        if moving and row["pixels_changed"] == 0:
            problems.append(f"frame {row['frame']} is the same picture as {prev['frame']} while the pose moved")
    for row in rows:
        if not row["key"]:
            continue
        off = max(abs(row[f"drawn_{a}"] - row[f"asked_{a}"]) for a in AXES)
        if off > 0.01:
            problems.append(f"key frame {row['frame']} ({row['key']}): drawn pose is {off:.3f} off what was asked")
    still = sum(1 for r in rows[1:] if r["pixels_changed"] == 0)
    print(f"{clip.dir.name}: {len(rows)} frames, {still} unchanged from the one before (all while the pose was held), {len(problems)} problems; {mp4.name} {mp4.stat().st_size / 1e6:.1f} MB")
    for problem in problems:
        print(f"  ! {problem}")
    if prune:
        keep = {r["frame"] for r in rows if r["key"]}
        for record in clip.frames:
            if record["frame"] not in keep:
                (clip.dir / f"frames/{record['frame']:04d}.png").unlink(missing_ok=True)
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
