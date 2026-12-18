import assert from 'node:assert/strict'
import test from 'node:test'
import { bandPower, envelopePeaks, fft, powerSpectrum, spectrumSize } from './spectrum'
import { voice, VOWELS } from './synth.test-support'

test('the transform size is about 50 ms of audio, a power of two, within what is there', () => {
  assert.equal(spectrumSize(2048, 48000), 2048)
  assert.equal(spectrumSize(2048, 44100), 2048)
  assert.equal(spectrumSize(1024, 48000), 1024)
  assert.equal(spectrumSize(4096, 16000), 512)
  assert.equal(spectrumSize(30, 48000), 0)
  // Under ~16 ms no spectrum is read: 512 samples at 48 kHz are 11 ms.
  assert.equal(spectrumSize(600, 48000), 0)
  assert.equal(spectrumSize(100, 8000), 0)
  assert.equal(spectrumSize(256, 16000), 256)
  assert.equal(spectrumSize(2048, Number.NaN), 0)
})

test('the FFT of a single cosine is one pair of bins', () => {
  const real = new Float64Array(64)
  const imag = new Float64Array(64)
  for (let index = 0; index < 64; index += 1) real[index] = Math.cos(2 * Math.PI * 5 * index / 64)
  fft(real, imag)
  for (let bin = 0; bin < 64; bin += 1) {
    const magnitude = Math.hypot(real[bin]!, imag[bin]!)
    assert.ok(Math.abs(magnitude - (bin === 5 || bin === 59 ? 32 : 0)) < 1e-9, `bin ${bin}: ${magnitude}`)
  }
})

test('a tone\'s power lands in its band', () => {
  const sampleRate = 48000
  const samples = new Float32Array(2048)
  for (let index = 0; index < samples.length; index += 1) samples[index] = 0.5 * Math.sin(2 * Math.PI * 700 * index / sampleRate)
  const power = powerSpectrum(samples, 2048)
  const binHz = sampleRate / 2048
  const whole = bandPower(power, binHz, 0, 24000)
  assert.ok(bandPower(power, binHz, 600, 800) / whole > 0.999)
})

test('the envelope finds a vowel\'s first two resonances within 10%, whatever the pitch', () => {
  for (const f0 of [110, 220, 330]) {
    const samples = voice({ f0, formants: VOWELS.female.a, rms: 0.1 }, 0.2, 48000)
    const size = spectrumSize(samples.length, 48000)
    const peaks = envelopePeaks(powerSpectrum(samples, size), 48000 / size, 48000, 4000)
    assert.ok(Math.abs(peaks[0]!.hz - 850) < 85, `${f0} Hz voice: F1 at ${peaks[0]!.hz}`)
    assert.ok(Math.abs(peaks[1]!.hz - 1350) < 135, `${f0} Hz voice: F2 at ${peaks[1]!.hz}`)
  }
})

test('there is no envelope for silence', () => {
  assert.deepEqual(envelopePeaks(powerSpectrum(new Float32Array(2048), 2048), 48000 / 2048, 48000, 4000), [])
})
