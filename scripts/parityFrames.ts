// A comparison's seconds as frames, sixty a second: the same count in the page (parity.page.ts) and for the native
// renders (parity.ts).

/** The frames drawn by `seconds`: one at least. */
export const frameAt = (seconds: number): number => Math.max(1, Math.round(seconds * 60))

/** The frames drawn before what is asked at `seconds`: none at 0. */
export const framesBefore = (seconds: number): number => Math.round(seconds * 60)
