// The page's side of rust/scripts/host-oracle.ts, bundled into the page as `HostOracle`: the player on one package,
// laid out on the page at its own size, what a host asks of its arms and what is under a pointer.

import type { Anime25DArmAim } from '../../src/arm3d/arm3dReach'
import type { Anime25DArmSide } from '../../src/arms/armVariantPresenter'
import type { Anime25DDriver } from '../../src/motion/driver'
import type { Anime25DStage } from '../../src/stage/stage'
import type { VisibleTouchHit } from '../../src/player/touchVisibility'
import type { Anime25DPlaybackDocument } from '../../src/package/types'
import { FigurePlayer } from '../../src/player/player'
import { text } from './pose-oracle.page'

/** What is asked, then so many frames; `aims` by side, null to let an arm go; `loop`: the loop asked for from there on, seconds, null for none; `swap`: her package taken in place of itself first. */
export interface Stretch { driver: Partial<Record<keyof Anime25DDriver, number | boolean>>, aims?: Partial<Record<Anime25DArmSide, Anime25DArmAim | null>>, loop?: number | null, swap?: boolean, frames: number }
export interface Request { playback: Anime25DPlaybackDocument, atlas: string, stretches: Stretch[], /** Every so many pixels of the canvas, and of `near` (left, top, right, bottom, every), a pointer. */ every: number, near?: [number, number, number, number, number] }
export interface Answer {
  gestures: Record<Anime25DArmSide, string[]>
  aims: Record<Anime25DArmSide, Array<Anime25DArmAim | null>>
  after: Array<{ raised: Record<Anime25DArmSide, string | null>, pose: string, hits: Array<[x: number, y: number, hit: VisibleTouchHit | null]> }>
}

const STILL: Partial<Anime25DDriver> = { breathing: false, torsoBreath: false, hairWind: false, idleSway: false, autoBlink: false, followPointer: false, talking: false }

export async function run({ playback, atlas, stretches, every, near }: Request): Promise<Answer> {
  const { width, height } = playback.pixelCanvas
  const canvas = document.createElement('canvas')
  canvas.style.cssText = `position:absolute;left:0;top:0;width:${width}px;height:${height}px`
  document.body.append(canvas)
  const player = new FigurePlayer(canvas, playback, undefined, () => 0.5)
  player.resize(width, height, 1)
  await player.loadAtlas(atlas)
  const { stage } = player as unknown as { stage: Anime25DStage }
  player.set(STILL)
  const gestures = stage.armVariantGestures()
  // (And one it was not drawn with.)
  const aims = (side: Anime25DArmSide) => [...gestures[side], 'none'].map(gesture => stage.armGestureAim(side, gesture))
  const answer: Answer = { gestures, aims: { L: aims('L'), R: aims('R') }, after: [] }
  for (const stretch of stretches) {
    if (stretch.swap) await player.replaceLivePackage(playback, undefined, atlas)
    player.set(stretch.driver as Partial<Anime25DDriver>)
    if (stretch.loop !== undefined) player.setLoop(stretch.loop)
    for (const side of ['L', 'R'] as const) {
      const aim = stretch.aims?.[side]
      // (A number JSON cannot hold is written as a text.)
      if (aim !== undefined) stage.aimArm(side, aim && { ...aim, ...(aim.swivel === undefined ? {} : { swivel: Number(aim.swivel) }) })
    }
    for (let i = 0; i < stretch.frames; i++) player.tick(1 / 60)
    const hits: Answer['after'][number]['hits'] = []
    // (And off the canvas, its far edges first, where nothing of her is touched though she is drawn up to them.)
    for (let x = every / 2; x < width; x += every) hits.push([x, height, player.hitTestTouch(x, height)])
    for (let y = every / 2; y < height; y += every) hits.push([width, y, player.hitTestTouch(width, y)])
    for (const [left, top, right, bottom, step] of [[-every / 2, -every / 2, width + every, height + every, every], near ?? [0, 0, 0, 0, 1]]) {
      for (let y = top; y < bottom; y += step) {
        for (let x = left; x < right; x += step) hits.push([x, y, player.hitTestTouch(x, y)])
      }
    }
    answer.after.push({ raised: stage.raisedArmVariants(), pose: text(player.getPose()!), hits })
  }
  player.dispose()
  canvas.remove()
  return answer
}
