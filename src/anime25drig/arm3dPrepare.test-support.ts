// The arm's fills and ink measure as they were first written, kept for the tests to hold the faster ones to: each
// gives the same bytes and numbers as its reference here. Not part of the package.
import { ARM3D_INK } from './arm3dPrepare'

export function ringFillReference(px: Uint8Array, w: number, h: number, inset = 0): void {
  const rowHas = Array.from({ length: h }, () => false)
  const near = new Int32Array(w)
  const dist = new Int32Array(w)
  const ahead = new Int32Array(w)
  const behind = new Int32Array(w)
  for (let y = 0; y < h; y += 1) {
    const row = y * w * 4
    near.fill(-1)
    dist.fill(1 << 30)
    let any = false
    for (let x = 0; x < w; x += 1) {
      if (px[row + x * 4 + 3] > 0) {
        near[x] = x
        dist[x] = 0
        any = true
      }
    }
    if (!any) continue
    rowHas[y] = true
    // Twice round each way, so the nearest written texel is found across the seam too.
    for (let pass = 0; pass < 2; pass += 1) {
      for (let k = 1; k < 2 * w; k += 1) {
        const x = k % w
        const p = (k - 1) % w
        if (near[p] >= 0 && dist[p] + 1 < dist[x]) {
          near[x] = near[p]
          dist[x] = dist[p] + 1
        }
      }
      for (let k = 2 * w - 2; k >= 0; k -= 1) {
        const x = k % w
        const p = (k + 1) % w
        if (near[p] >= 0 && dist[p] + 1 < dist[x]) {
          near[x] = near[p]
          dist[x] = dist[p] + 1
        }
      }
    }
    // Each written texel's run on from it, each way (twice round, across the seam).
    if (inset > 0) {
      ahead.fill(0)
      behind.fill(0)
      for (let k = 2 * w - 1; k >= 0; k -= 1) ahead[k % w] = dist[k % w] === 0 ? Math.min(w, 1 + ahead[(k + 1) % w]) : 0
      for (let k = 0; k < 2 * w; k += 1) behind[k % w] = dist[k % w] === 0 ? Math.min(w, 1 + behind[(k + w - 1) % w]) : 0
    }
    for (let x = 0; x < w; x += 1) {
      if (dist[x] === 0) continue
      const toward = (near[x] - x + w) % w <= w / 2 ? 1 : -1
      const run = inset > 0 ? (toward > 0 ? ahead : behind)[near[x]] : 1
      const s = row + ((near[x] + toward * Math.min(inset, (run - 1) >> 1) + w) % w) * 4
      const d = row + x * 4
      px[d] = px[s]
      px[d + 1] = px[s + 1]
      px[d + 2] = px[s + 2]
      px[d + 3] = 255
    }
  }
  for (let y = 0; y < h; y += 1) {
    if (rowHas[y]) continue
    let best = -1
    for (let k = 1; k < h && best < 0; k += 1) {
      if (y - k >= 0 && rowHas[y - k]) best = y - k
      else if (y + k < h && rowHas[y + k]) best = y + k
    }
    if (best >= 0) px.copyWithin(y * w * 4, best * w * 4, (best + 1) * w * 4)
  }
}

export function spreadFillReference(px: Uint8Array, w: number, h: number): void {
  if ((w & (w - 1)) !== 0 || (h & (h - 1)) !== 0) throw new Error('spreadFill: a power of two each way')
  interface Level { w: number; h: number; c: Float32Array; a: Float32Array }
  const levels: Level[] = [{ w, h, c: new Float32Array(w * h * 3), a: new Float32Array(w * h) }]
  for (let i = 0; i < w * h; i += 1) {
    if (px[i * 4 + 3] === 0) continue
    levels[0].a[i] = 1
    for (let k = 0; k < 3; k += 1) levels[0].c[i * 3 + k] = px[i * 4 + k]
  }
  // Each level half the last: what is written under each texel, summed, and how much of it is.
  while (levels[levels.length - 1].w > 1 && levels[levels.length - 1].h > 1) {
    const from = levels[levels.length - 1]
    const to: Level = { w: from.w >> 1, h: from.h >> 1, c: new Float32Array((from.w >> 1) * (from.h >> 1) * 3), a: new Float32Array((from.w >> 1) * (from.h >> 1)) }
    for (let y = 0; y < to.h; y += 1) {
      for (let x = 0; x < to.w; x += 1) {
        const o = y * to.w + x
        for (const i of [2 * y * from.w + 2 * x, 2 * y * from.w + 2 * x + 1, (2 * y + 1) * from.w + 2 * x, (2 * y + 1) * from.w + 2 * x + 1]) {
          to.a[o] += from.a[i] / 4
          for (let k = 0; k < 3; k += 1) to.c[o * 3 + k] += from.c[i * 3 + k] / 4
        }
      }
    }
    levels.push(to)
  }
  // The last level as plain colour where it has any.
  const top = levels[levels.length - 1]
  for (let i = 0; i < top.a.length; i += 1) {
    if (top.a[i] <= 0) continue
    for (let k = 0; k < 3; k += 1) top.c[i * 3 + k] /= top.a[i]
    top.a[i] = 1
  }
  // Back down: what a level lacks, from the one above it (between its texels, so no blocks show).
  for (let l = levels.length - 2; l >= 0; l -= 1) {
    const to = levels[l]
    const from = levels[l + 1]
    for (let y = 0; y < to.h; y += 1) {
      const fy = Math.min(from.h - 1, Math.max(0, (y - 0.5) / 2))
      const y0 = Math.floor(fy)
      const y1 = Math.min(from.h - 1, y0 + 1)
      const ty = fy - y0
      for (let x = 0; x < to.w; x += 1) {
        const o = y * to.w + x
        if (to.a[o] >= 1) continue
        const fx = (x - 0.5) / 2
        const x0 = ((Math.floor(fx) % from.w) + from.w) % from.w
        const x1 = (x0 + 1) % from.w
        const tx = fx - Math.floor(fx)
        let a = 0
        const c = [0, 0, 0]
        for (const [i, wt] of [[y0 * from.w + x0, (1 - tx) * (1 - ty)], [y0 * from.w + x1, tx * (1 - ty)], [y1 * from.w + x0, (1 - tx) * ty], [y1 * from.w + x1, tx * ty]] as const) {
          a += from.a[i] * wt
          for (let k = 0; k < 3; k += 1) c[k] += from.c[i * 3 + k] * wt
        }
        if (a <= 0) continue
        // (The level above is whole by now: all of what is lacking here comes from it.)
        const lack = 1 - to.a[o]
        for (let k = 0; k < 3; k += 1) to.c[o * 3 + k] += c[k] / a * lack
        to.a[o] = 1
      }
    }
  }
  const { c, a } = levels[0]
  for (let i = 0; i < w * h; i += 1) {
    if (px[i * 4 + 3] > 0 || a[i] <= 0) continue
    for (let k = 0; k < 3; k += 1) px[i * 4 + k] = Math.round(c[i * 3 + k])
    px[i * 4 + 3] = 255
  }
}

export function arm3DInkReference(arm: Uint8ClampedArray, width: number, height: number): number {
  const solid = (x: number, y: number) => x >= 0 && y >= 0 && x < width && y < height && arm[(y * width + x) * 4 + 3] > 250
  const ringed = (x: number, y: number, r: number) => {
    for (let k = 0; k < 8; k += 1) {
      const a = k * Math.PI / 4
      if (!solid(Math.round(x + Math.cos(a) * r), Math.round(y + Math.sin(a) * r))) return false
    }
    return true
  }
  const luma = (x: number, y: number) => {
    const i = (y * width + x) * 4
    return 0.299 * arm[i] + 0.587 * arm[i + 1] + 0.114 * arm[i + 2]
  }
  const r = Math.max(2, Math.round(Math.max(width, height) / 400))
  const edge: number[] = []
  const inside: number[] = []
  for (let y = 0; y < height; y += 2) {
    for (let x = 0; x < width; x += 2) {
      if (!solid(x, y)) continue
      if (!ringed(x, y, r * 2)) edge.push(luma(x, y))
      else if (ringed(x, y, r * 5) && !ringed(x, y, r * 9)) inside.push(luma(x, y))
    }
  }
  if (edge.length < 200 || inside.length < 200) return ARM3D_INK
  edge.sort((a, b) => a - b)
  inside.sort((a, b) => a - b)
  const cloth = inside[inside.length >> 1]
  if (cloth < 1) return ARM3D_INK
  return Math.max(ARM3D_INK, Math.min(0.8, edge[Math.floor(edge.length * 0.2)] / cloth))
}
