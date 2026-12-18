// The power spectrum of a short frame: a Hann window over its newest samples and an in-place radix-2 FFT. Small and
// dependency-free; the voice reading needs a few band energies from it, not a general transform.

/** About how much of the newest audio a frame's spectrum looks at: long enough to resolve F1, short enough to follow it. */
const WINDOW_SECONDS = 0.05
const MIN_SIZE = 64
const MAX_SIZE = 4096

/** The transform size used for `available` samples at `sampleRate`: the largest power of two in both bounds. */
export function spectrumSize(available: number, sampleRate: number): number {
  const wanted = Math.min(available, sampleRate * WINDOW_SECONDS, MAX_SIZE)
  if (!(wanted >= MIN_SIZE)) return 0
  return 2 ** Math.floor(Math.log2(wanted))
}

/**
 * One-sided power spectrum of the newest `size` samples, Hann-windowed, with the frame's mean removed first. Bin `k`
 * is `k * sampleRate / size` Hz. Reuses `scratch` when it is the right size.
 */
export function powerSpectrum(
  samples: ArrayLike<number>,
  size: number,
  scratch?: { real: Float64Array, imag: Float64Array },
): Float64Array {
  const real = scratch?.real.length === size ? scratch.real : new Float64Array(size)
  const imag = scratch?.imag.length === size ? scratch.imag : new Float64Array(size)
  const start = samples.length - size
  let mean = 0
  for (let index = 0; index < size; index += 1) mean += finite(samples[start + index]!)
  mean /= size
  for (let index = 0; index < size; index += 1) {
    const hann = 0.5 - 0.5 * Math.cos(2 * Math.PI * index / (size - 1))
    real[index] = (finite(samples[start + index]!) - mean) * hann
    imag[index] = 0
  }
  fft(real, imag)
  const power = new Float64Array(size / 2 + 1)
  for (let bin = 0; bin < power.length; bin += 1) power[bin] = real[bin]! * real[bin]! + imag[bin]! * imag[bin]!
  return power
}

/** Sum of `power` over [lowHz, highHz). */
export function bandPower(power: Float64Array, binHz: number, lowHz: number, highHz: number): number {
  const first = Math.max(0, Math.ceil(lowHz / binHz))
  const last = Math.min(power.length, Math.ceil(highHz / binHz))
  let sum = 0
  for (let bin = first; bin < last; bin += 1) sum += power[bin]!
  return sum
}

/** Power-weighted mean frequency over [lowHz, highHz), or `lowHz` when there is no power there. */
export function bandCentroid(power: Float64Array, binHz: number, lowHz: number, highHz: number): number {
  const first = Math.max(0, Math.ceil(lowHz / binHz))
  const last = Math.min(power.length, Math.ceil(highHz / binHz))
  let sum = 0
  let weighted = 0
  for (let bin = first; bin < last; bin += 1) {
    sum += power[bin]!
    weighted += power[bin]! * bin * binHz
  }
  return sum > 0 ? weighted / sum : lowHz
}

export interface EnvelopePeak {
  hz: number
  /** The envelope's level there, dB (relative: only differences between peaks mean anything). */
  db: number
}

/**
 * The resonance peaks of a frame's spectral envelope below `topHz`, lowest first. The envelope is an all-pole
 * (linear-prediction) fit of `order` poles to the pre-emphasised power spectrum below `topHz`, found from the
 * spectrum itself (selective linear prediction), so it follows the formants and not the voice's harmonics: a high
 * voice's widely spaced harmonics do not move its peaks the way they move raw band energies.
 */
export function envelopePeaks(
  power: Float64Array,
  binHz: number,
  sampleRate: number,
  topHz: number,
  order = 10,
  stepHz = 25,
): EnvelopePeak[] {
  const top = Math.min(power.length - 1, Math.floor(topHz / binHz))
  if (top < order * 2) return []
  // Autocorrelation of the band [0, topHz] taken as a whole band of its own: R(m) = Σ P(k) cos(π k m / top).
  const emphasis = 0.95
  const lags = new Float64Array(order + 1)
  for (let bin = 0; bin <= top; bin += 1) {
    const weight = (bin === 0 || bin === top ? 0.5 : 1)
      * (1 + emphasis * emphasis - 2 * emphasis * Math.cos(2 * Math.PI * bin * binHz / sampleRate))
    const value = power[bin]! * weight
    for (let lag = 0; lag <= order; lag += 1) lags[lag]! += value * Math.cos(Math.PI * bin * lag / top)
  }
  if (!(lags[0]! > 0)) return []
  // A −40 dB floor keeps the fit stable on a nearly pure tone.
  lags[0]! *= 1.0001
  const predictor = levinson(lags, order)
  if (!predictor) return []
  const bandHz = top * binHz
  const levels: number[] = []
  for (let hz = 0; hz <= bandHz; hz += stepHz) {
    const angle = Math.PI * hz / bandHz
    let real = 0
    let imag = 0
    for (let tap = 0; tap <= order; tap += 1) {
      real += predictor[tap]! * Math.cos(angle * tap)
      imag -= predictor[tap]! * Math.sin(angle * tap)
    }
    levels.push(-10 * Math.log10(Math.max(1e-30, real * real + imag * imag)))
  }
  const peaks: EnvelopePeak[] = []
  for (let index = 1; index < levels.length - 1; index += 1) {
    const here = levels[index]!
    const before = levels[index - 1]!
    const after = levels[index + 1]!
    if (!(here > before && here >= after)) continue
    // Parabolic refinement between the grid points.
    const curve = before - 2 * here + after
    const shift = curve < 0 ? 0.5 * (before - after) / curve : 0
    peaks.push({ hz: (index + shift) * stepHz, db: here - 0.25 * (before - after) * shift })
  }
  return peaks
}

/** The prediction polynomial (a[0] = 1) for autocorrelation `lags`, or null when they are degenerate. */
function levinson(lags: Float64Array, order: number): Float64Array | null {
  let coefficients = new Float64Array(order + 1)
  coefficients[0] = 1
  let error = lags[0]!
  for (let step = 1; step <= order; step += 1) {
    let sum = lags[step]!
    for (let tap = 1; tap < step; tap += 1) sum += coefficients[tap]! * lags[step - tap]!
    const reflection = -sum / error
    if (!Number.isFinite(reflection) || Math.abs(reflection) >= 1) return null
    const next = coefficients.slice()
    for (let tap = 1; tap < step; tap += 1) next[tap] = coefficients[tap]! + reflection * coefficients[step - tap]!
    next[step] = reflection
    coefficients = next
    error *= 1 - reflection * reflection
    if (!(error > 0)) return null
  }
  return coefficients
}

/** In-place iterative radix-2 FFT; `real.length` must be a power of two. */
export function fft(real: Float64Array, imag: Float64Array): void {
  const size = real.length
  for (let index = 1, reversed = 0; index < size; index += 1) {
    let bit = size >> 1
    for (; reversed & bit; bit >>= 1) reversed ^= bit
    reversed ^= bit
    if (index < reversed) {
      const r = real[index]!
      real[index] = real[reversed]!
      real[reversed] = r
      const i = imag[index]!
      imag[index] = imag[reversed]!
      imag[reversed] = i
    }
  }
  for (let span = 2; span <= size; span <<= 1) {
    const angle = -2 * Math.PI / span
    const stepReal = Math.cos(angle)
    const stepImag = Math.sin(angle)
    const half = span >> 1
    for (let start = 0; start < size; start += span) {
      let twiddleReal = 1
      let twiddleImag = 0
      for (let offset = 0; offset < half; offset += 1) {
        const a = start + offset
        const b = a + half
        const productReal = real[b]! * twiddleReal - imag[b]! * twiddleImag
        const productImag = real[b]! * twiddleImag + imag[b]! * twiddleReal
        real[b] = real[a]! - productReal
        imag[b] = imag[a]! - productImag
        real[a] = real[a]! + productReal
        imag[a] = imag[a]! + productImag
        const nextReal = twiddleReal * stepReal - twiddleImag * stepImag
        twiddleImag = twiddleReal * stepImag + twiddleImag * stepReal
        twiddleReal = nextReal
      }
    }
  }
}

function finite(value: number): number {
  return Number.isFinite(value) ? value : 0
}
