// The arm's fills and ink measure as they were first written, kept for the tests to hold the faster ones to: each
// gives the same bytes and numbers as its reference here. Not part of the package.
import type { Anime25DArmModel } from '../package/types'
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

/** Rings filled even-odd on a w × h grid, `scale` grid pixels to a ring unit, softened by `blur` pixels. */
function coverage(rings: Anime25DArmModel['armOutline'], w: number, h: number, scale: number, blur = 0): Float32Array {
  const canvas = document.createElement('canvas')
  canvas.width = w
  canvas.height = h
  const context = canvas.getContext('2d', { willReadFrequently: true })!
  if (blur > 0) context.filter = `blur(${blur}px)`
  context.fillStyle = '#fff'
  context.beginPath()
  for (const ring of rings) {
    ring.forEach(([x, y], i) => (i === 0 ? context.moveTo(x * scale, y * scale) : context.lineTo(x * scale, y * scale)))
    context.closePath()
  }
  context.fill('evenodd')
  const data = context.getImageData(0, 0, w, h).data
  context.canvas.width = 0
  const out = new Float32Array(w * h)
  for (let i = 0; i < out.length; i += 1) out[i] = data[i * 4 + 3] / 255
  return out
}

export function splitArm3DLayerReference(
  layer: { pixels: Uint8ClampedArray; width: number; height: number },
  model: Anime25DArmModel,
  scale: number,
  portrait: { whole: Uint8ClampedArray; arm: Uint8ClampedArray; near: Uint8ClampedArray },
  portraitOnly = false,
): { hand: Uint8ClampedArray; arm: Uint8ClampedArray; body: Uint8ClampedArray; portraitArm: Float32Array } {
  const { width: w, height: h, pixels } = layer
  const handCover = coverage(model.handOutline, w, h, scale)
  const handSoft = coverage(model.handOutline, w, h, scale, 4 * scale)
  const armCover = coverage(model.armOutline, w, h, scale, 2 * scale)
  const armHard = coverage(model.armOutline, w, h, scale)
  const [hx, hy] = model.hand[0]
  const size = Math.hypot(model.hand[9][0] - hx, model.hand[9][1] - hy)
  const fx = model.raised.wrist[0] - model.raised.elbow[0]
  const fy = model.raised.wrist[1] - model.raised.elbow[1]
  const fl = Math.hypot(fx, fy) || 1
  const hand = new Uint8ClampedArray(pixels.length)
  const arm = new Uint8ClampedArray(pixels.length)
  const body = new Uint8ClampedArray(pixels.length)
  const portraitArm = new Float32Array(w * h)
  // The forearm's sleeve within its tube's core (0–255): a dark sleeve drawn over a dark coat differs from
  // the portrait too little to be in the measured outline, which then keeps only scraps of it.
  const [ex, ey] = model.raised.elbow
  const cuffX = ex + fx * model.cuff
  const cuffY = ey + fy * model.cuff
  const R = model.radius
  const core = (p: number) => {
    const x = (p % w) / scale
    const y = Math.floor(p / w) / scale
    const vx = cuffX - ex
    const vy = cuffY - ey
    const t = Math.max(0, Math.min(1, ((x - ex) * vx + (y - ey) * vy) / Math.max(1e-6, vx * vx + vy * vy)))
    const k = (0.5 + 0.5 * t) * (R.length - 1)
    const j = Math.min(R.length - 2, Math.floor(k))
    const r = 0.8 * (R[j] + (R[j + 1] - R[j]) * (k - j))
    const d = Math.hypot(x - ex - vx * t, y - ey - vy * t)
    return Math.max(0, Math.min(1, (r - d) * scale + 0.5)) * 255
  }
  // How far down the raised forearm (0 elbow, 1 wrist); a forearm modelled bare past its cuff.
  const bare = model.bare !== undefined
  const alongFore = (p: number) => (((p % w) / scale - ex) * fx + (Math.floor(p / w) / scale - ey) * fy) / (fl * fl)
  // Within the bare forearm as measured (its middle off the bone by its shift), up to its wrist: its skin drawn over
  // the portrait's own skin hardly changes the picture, so is not in the measured outline, and the forearm would take
  // next to none of it. Past the wrist the band would run on up a finger held out along the forearm, hollowing it.
  const bareAt = (p: number) => {
    const x = (p % w) / scale - ex
    const y = Math.floor(p / w) / scale - ey
    const across = (x * -fy + y * fx) / fl - model.bareShift
    return Math.max(0, Math.min(1, ((model.bare ?? 0) - Math.abs(across)) * scale + 0.5))
  }
  for (let p = 0; p < w * h; p += 1) {
    const i = p * 4
    const a = pixels[i + 3]
    // The body: the gesture's beside its arm, over the portrait's under it.
    const near = Math.min(1, portrait.near[i + 3] / 255 * 3)
    const fa = portraitOnly ? 0 : a / 255 * (1 - armHard[p]) * near
    const pa = armHard[p] * portrait.arm[i + 3] / 255
    portraitArm[p] = pa
    // (A standing figure's arm is the modelled one wherever it is: the portrait's arm under a gesture's would stand
    // on where it hangs, a ring and a sleeve's top under the armpit of an arm raised away from them.)
    const ba = portraitOnly ? 0 : fa + pa * (1 - fa)
    if (ba > 0) {
      for (let c = 0; c < 3; c += 1) body[i + c] = (pixels[i + c] * fa + portrait.whole[i + c] * pa * (1 - fa)) / ba
      body[i + 3] = ba * 255
    }
    // The gesture's picture itself: the layer keeps only what differs from the portrait, so where it is
    // see-through the gesture drew what the portrait has (a dark sleeve over a dark coat). Left out, the
    // sleeve's texture would have holes there that its rings would fill as streaks.
    const armA = Math.max(core(p), Math.max(0, Math.min(255, (armCover[p] * 255 - 128) * 2.5 + 128)))
    const k = a / 255
    // The hand, and the bare forearm the wrist is modelled as: from just past the cuff on, the drawn skin.
    const handA = handCover[p] * Math.min(1, Math.max(0, (((p % w) / scale - hx) * fx + (Math.floor(p / w) / scale - hy) * fy) / fl + 0.12 * size) / (0.08 * size))
    const foreA = Math.max(
      0,
      bare ? bareAt(p) * Math.min(1, Math.max(0, (alongFore(p) - model.cuff - 0.02) / 0.05), Math.max(0, (1.04 - alongFore(p)) / 0.04)) : 0,
    )
    if (handA <= 0 && foreA <= 0 && armA <= 0) continue
    // Only where either picture has anything: within the model's outline but past both (off the figure's
    // edge, the portrait cut there) it is solid black, which the sleeve's texture would take for cloth.
    const have = k + (1 - k) * portrait.whole[i + 3] / 255
    // Painted away in the arm's picture, the hand is whole all the same some way in from its outline, over its skin.
    const fill = handA > 0 ? (1 - have) * Math.max(0, Math.min(1, (handSoft[p] - 0.9) / 0.07)) : 0
    for (let c = 0; c < 3; c += 1) {
      const seen = have > 0 ? (pixels[i + c] * k + portrait.whole[i + c] * (1 - k) * portrait.whole[i + 3] / 255) / have : 0
      arm[i + c] = seen
      hand[i + c] = fill > 0 ? (seen * have + model.skin[c] * fill) / (have + fill) : have > 0 || handA <= 0 ? seen : model.skin[c]
    }
    hand[i + 3] = Math.max(handA * (have + fill), foreA * have) * 255
    arm[i + 3] = armA * have
  }
  return { hand, arm, body, portraitArm }
}
