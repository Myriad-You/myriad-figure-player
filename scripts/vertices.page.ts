// The page's side of scripts/vertices.ts, bundled into the page as `MyriadVertices`: every layer's vertices where this
// player draws them, at the frames asked for. She is held and driven as scripts/parity.page.ts holds and drives her (no
// idle sway, breathing, wind, blinks or pointer; the driver set once, then stepped at 60 frames a second).

import type { Anime25DDriver } from '../src/motion/driver'
import { isRigManifest } from '../src/package/manifest/manifestValidation'
import { FigurePlayer } from '../src/player/player'

export interface VertexCase {
  name: string
  driver: Partial<Record<keyof Anime25DDriver, number | boolean>>
  seconds: number
  /** The frames (1 for the first sixtieth) to read; the last, `seconds` × 60, when not given. */
  sampled?: number[]
  physics?: boolean
}

/**
 * One layer at one frame: its vertices drawn (pixel canvas, after the shared body stage) and where each is in the art
 * (`rest`), x and y interleaved.
 */
export interface VertexLayer { name: string, role: string, opacity: number, drawn: number[], rest: number[] }
export interface VertexSample { frame: number, layers: VertexLayer[] }
export interface VertexRun { name: string, samples: VertexSample[] }

const STILL: Partial<Anime25DDriver> = { breathing: false, torsoBreath: false, hairWind: false, idleSway: false, autoBlink: false, followPointer: false, talking: false }

/** Rounded to 1e-4 px: well under what a frame shows, and the files stay small. */
const round = (v: number): number => Math.round(v * 1e4) / 1e4

export function framesOf(c: VertexCase): { last: number, sampled: number[] } {
  const last = Math.max(1, Math.round(c.seconds * 60))
  const sampled = (c.sampled ?? [last]).filter(f => f >= 1 && f <= last)
  return { last, sampled }
}

export async function run(manifest: { anime25dPlayback: never }, cases: VertexCase[]): Promise<VertexRun[]> {
  const out: VertexRun[] = []
  for (const c of cases) {
    const canvas = document.createElement('canvas')
    document.body.append(canvas)
    // Nothing in a held-still frame is random; a constant all the same, as the parity page has it.
    const player = new FigurePlayer(canvas, manifest.anime25dPlayback, isRigManifest(manifest) ? manifest : undefined, () => 0.5)
    try {
      // Vertices are in the package's pixel canvas whatever the canvas's size: a small one draws faster.
      const { width, height } = (manifest.anime25dPlayback as { pixelCanvas: { width: number, height: number } }).pixelCanvas
      player.resize(Math.round(width / 4), Math.round(height / 4), 1)
      await player.loadAtlas('/atlas.png')
      player.set({ ...STILL, ...c.driver, ...(c.physics === false ? { physics: false } : {}) } as Partial<Anime25DDriver>)
      const { last, sampled } = framesOf(c)
      const samples: VertexSample[] = []
      for (let frame = 1; frame <= last; frame++) {
        player.tick(1 / 60)
        if (!sampled.includes(frame)) continue
        const seen = player.inspect()
        samples.push({
          frame,
          layers: seen.layers.map((layer) => {
            const drawn: number[] = []
            for (let i = 0; i < layer.placed.length; i += 2) {
              const p = seen.draw({ x: layer.placed[i]!, y: layer.placed[i + 1]! })
              drawn.push(round(p.x), round(p.y))
            }
            return { name: layer.name, role: layer.role, opacity: round(layer.opacity), drawn, rest: Array.from(layer.rest, round) }
          }),
        })
      }
      out.push({ name: c.name, samples })
    }
    finally {
      player.dispose()
      canvas.remove()
    }
  }
  return out
}
