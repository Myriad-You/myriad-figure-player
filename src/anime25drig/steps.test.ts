import type { Steps } from './steps'
import assert from 'node:assert/strict'
import test from 'node:test'
import { runSteps, runStepsSliced } from './steps'

function* counting(log: string[], count: number): Steps<number> {
  let sum = 0
  try {
    for (let i = 0; i < count; i++) {
      log.push(`step ${i}`)
      sum += i
      yield
    }
    return sum
  } catch (error) {
    log.push('released')
    throw error
  }
}

test('steps run straight through make what they make sliced, and sliced they let the page go at every yield past the slice', async () => {
  const straight: string[] = []
  const sliced: string[] = []
  assert.equal(runSteps(counting(straight, 5)), 10)
  let pauses = 0
  const result = await runStepsSliced(counting(sliced, 5), { sliceMs: 0, pause: async () => { pauses += 1 } })
  assert.equal(result, 10)
  assert.deepEqual(sliced, straight)
  assert.equal(pauses, 5)
})

test('steps sliced with time to spare do not stop', async () => {
  let pauses = 0
  assert.equal(await runStepsSliced(counting([], 5), { sliceMs: 60_000, pause: async () => { pauses += 1 } }), 10)
  assert.equal(pauses, 0)
})

test('an abort stops sliced steps at the next pause, throwing into them so they release what they made', async () => {
  const log: string[] = []
  const controller = new AbortController()
  const run = runStepsSliced(counting(log, 10), {
    sliceMs: 0,
    signal: controller.signal,
    pause: async () => {
      if (log.length === 2) controller.abort()
    },
  })
  await assert.rejects(run, (error: Error) => error.name === 'AbortError')
  assert.deepEqual(log, ['step 0', 'step 1', 'released'])
})

test('steps that yield something to wait for wait for it, and a failure there is thrown into them', async () => {
  const log: string[] = []
  function* waiting(): Steps<string> {
    try {
      yield Promise.resolve().then(() => { log.push('read') })
      log.push('after read')
      yield Promise.reject(new Error('worker gone'))
      return 'unreached'
    } catch (error) {
      log.push(`caught ${(error as Error).message}`)
      throw error
    }
  }
  await assert.rejects(runStepsSliced(waiting(), { sliceMs: 60_000 }), /worker gone/)
  assert.deepEqual(log, ['read', 'after read', 'caught worker gone'])
  // Straight through, what is yielded is never waited for.
  function* plain(): Steps<number> {
    yield undefined
    return 1
  }
  assert.equal(runSteps(plain()), 1)
})

test('the default pause lets other tasks run', async () => {
  const timer = { ran: false }
  setTimeout(() => { timer.ran = true }, 0)
  function* long(): Steps<boolean> {
    // Busy until the timer has run, or long past when it would have.
    const until = Date.now() + 500
    while (!timer.ran && Date.now() < until) yield
    return timer.ran
  }
  assert.equal(await runStepsSliced(long(), { sliceMs: 1 }), true)
})
