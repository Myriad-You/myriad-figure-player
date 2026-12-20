import assert from 'node:assert/strict'
import { test } from 'node:test'
import { isChromium, readbackSettings } from './readback'

const scope = (navigator?: object) => ({ navigator }) as unknown as typeof globalThis

test('a canvas to be read back is kept on the CPU in Chromium, and plain anywhere else', () => {
  const mac = 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7)'
  const chromium = [
    { userAgentData: { brands: [{ brand: 'Not;A=Brand' }, { brand: 'Chromium' }] }, userAgent: '' },
    { userAgent: `${mac} AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36` },
    { userAgentData: { brands: [] }, userAgent: `${mac} AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36` },
    { userAgent: `${mac} AppleWebKit/537.36 (KHTML, like Gecko) HeadlessChrome/140.0.0.0 Safari/537.36` },
    { userAgent: `${mac} AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Safari/537.36 Edg/140.0.0.0` },
  ]
  const others = [
    undefined,
    { userAgent: `${mac} AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15` },
    { userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:140.0) Gecko/20100101 Firefox/140.0' },
    // Chrome on iOS is WebKit.
    { userAgent: 'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) CriOS/140.0.0.0 Mobile/15E148 Safari/604.1' },
    { userAgentData: { brands: [{ brand: 'Another' }] }, userAgent: 'Chrome/140.0' },
  ]
  for (const navigator of chromium) {
    assert.equal(isChromium(scope(navigator)), true)
    assert.deepEqual(readbackSettings(scope(navigator)), { willReadFrequently: true })
  }
  for (const navigator of others) {
    assert.equal(isChromium(scope(navigator)), false)
    assert.equal(readbackSettings(scope(navigator)), undefined)
  }
})
