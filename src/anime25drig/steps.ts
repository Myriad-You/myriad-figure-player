// Load-time work written as a generator: each `yield` is a place where it may stop and let the page go on (draw a
// frame, take input). Run with runSteps it never stops, and is the plain function it reads as; run with
// runStepsSliced it gives the page back whenever a slice has run its time. Either way it does the same work in the
// same order, so it makes the same thing.

/**
 * Work that may stop at each `yield`, and returns `T`. A step may yield something to wait for (reads done off the
 * page): sliced, the work waits for it there; run straight through, nothing it waits for is ever asked.
 */
export type Steps<T> = Generator<PromiseLike<void> | undefined | void, T, void>

/** Runs `steps` to their end without stopping. */
export function runSteps<T>(steps: Steps<T>): T {
  for (;;) {
    const next = steps.next()
    if (next.done) return next.value
  }
}

/** How long one slice of load-time work may hold the page, at most, before it gives the page back. */
export const LOAD_SLICE_MS = 12

export interface SliceOptions {
  /** Each slice stops at the first `yield` past this many milliseconds. */
  sliceMs?: number
  signal?: AbortSignal
  /** Lets the page go on, and resolves when the work may go on. */
  pause?: () => Promise<void>
}

/**
 * Runs `steps` a slice at a time, letting the page go on between slices. Aborting stops them at the next pause: the
 * abort is thrown into them there, so what they made is released by their own error handling, and then rejects.
 */
export async function runStepsSliced<T>(steps: Steps<T>, { sliceMs = LOAD_SLICE_MS, signal, pause = pauseForPage }: SliceOptions = {}): Promise<T> {
  let started = performance.now()
  let next = steps.next()
  while (!next.done) {
    const wait = next.value
    if (wait) {
      try {
        await wait
      } catch (error) {
        next = steps.throw(error)
        continue
      }
      if (signal?.aborted) {
        next = steps.throw(abortError(signal))
        continue
      }
      started = performance.now()
    } else if (performance.now() - started >= sliceMs) {
      await pause()
      if (signal?.aborted) {
        next = steps.throw(abortError(signal))
        continue
      }
      started = performance.now()
    }
    next = steps.next()
  }
  return next.value
}

/** The error an aborted load rejects with: the signal's reason, or an AbortError. */
export function abortError(signal?: AbortSignal): unknown {
  if (signal?.reason !== undefined) return signal.reason
  const error = new Error('Anime2.5DRig load aborted')
  error.name = 'AbortError'
  return error
}

interface PageScheduler { yield?: () => Promise<void> }

/**
 * Lets the page go on: the browser's own yield where it has one, else a message to itself (a task, not throttled as
 * timers are), else a timer.
 */
export function pauseForPage(): Promise<void> {
  const scheduler = (globalThis as { scheduler?: PageScheduler }).scheduler
  if (typeof scheduler?.yield === 'function') return scheduler.yield()
  if (typeof MessageChannel === 'function') {
    return new Promise((resolve) => {
      const channel = new MessageChannel()
      channel.port1.onmessage = () => {
        channel.port1.close()
        resolve()
      }
      channel.port2.postMessage(null)
    })
  }
  return new Promise(resolve => setTimeout(resolve, 0))
}
