import type { Anime25DDriver } from '../motion/driver'
import type { Anime25DPlaybackLayer } from '../package/types'

/** What is read of a layer to tell whether it is a closed eye, and which. */
export type ClosedEyeLayer = Pick<Anime25DPlaybackLayer, 'fade' | 'role' | 'side'>

/** Two authored drawings share the one closed-eye channel, never two blinks. */
export class Anime25DClosedEyePresentation {
  private available = [false, false]
  private selected = [false, false]
  private mix = [0, 0]

  bind(layers: readonly ClosedEyeLayer[]): void {
    for (const [index, side] of (['L', 'R'] as const).entries()) {
      this.available[index] = layers.some(
        (layer) =>
          layer.role === 'eye-close2' &&
          layer.fade === 'eyeClose' &&
          layer.side === side,
      )
      this.selected[index] = false
      this.mix[index] = 0
    }
  }

  step(
    expression: Pick<Anime25DDriver, 'lidL' | 'lidR'>,
    dt: number,
  ): void {
    const response = 1 - Math.exp(-Math.max(0, dt) / 0.055)
    for (let index = 0; index < 2; index += 1) {
      const open = index === 0 ? expression.lidL : expression.lidR
      if (open < 0.28) this.selected[index] = true
      else if (open > 0.38) this.selected[index] = false
      const target = this.available[index] && this.selected[index] ? 1 : 0
      this.mix[index] += (target - this.mix[index]) * response
      if (Math.abs(target - this.mix[index]) < 0.0001) this.mix[index] = target
    }
  }

  opacity(
    layer: ClosedEyeLayer,
  ): number {
    if (layer.fade !== 'eyeClose') return 1
    const blend =
      layer.side === 'L' ? this.mix[0] : layer.side === 'R' ? this.mix[1] : 0
    return layer.role === 'eye-close2' ? blend : 1 - blend
  }
}
