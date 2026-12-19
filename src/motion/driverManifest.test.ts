import assert from 'node:assert/strict'
import { readFileSync, writeFileSync } from 'node:fs'
import { test } from 'node:test'
import { IDENTITY_DRIVER, sanitizeDriverPatch } from './driver'
import { driverManifest } from './driverManifest'

const FILE = new URL('../../docs/driver.json', import.meta.url)

test('docs/driver.json is the driver manifest, written out (DRIVER_MANIFEST_UPDATE=1 rewrites it)', () => {
  const written = `${JSON.stringify(driverManifest(), null, 2)}\n`
  if (process.env.DRIVER_MANIFEST_UPDATE === '1') writeFileSync(FILE, written)
  assert.equal(readFileSync(FILE, 'utf8'), written)
})

test('the manifest names every driver field once, numbers with a range around their rest', () => {
  const { numbers, switches } = driverManifest()
  const names = [...numbers, ...switches].map(field => field.name)
  assert.deepEqual(names, Object.keys(IDENTITY_DRIVER))
  for (const field of numbers) {
    assert.ok(field.min < field.max, field.name)
    assert.ok(field.min <= field.rest && field.rest <= field.max, field.name)
  }
  for (const field of switches) assert.equal(typeof field.rest, 'boolean', field.name)
})

test('the stage clamps each number to the range the manifest gives it', () => {
  for (const field of driverManifest().numbers) {
    const below = sanitizeDriverPatch({ [field.name]: field.min - 1 })
    const above = sanitizeDriverPatch({ [field.name]: field.max + 1 })
    assert.equal(below[field.name], field.min, field.name)
    assert.equal(above[field.name], field.max, field.name)
  }
})
