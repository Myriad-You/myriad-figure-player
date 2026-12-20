// How a 2D canvas is asked for that a picture is drawn into only to be read back.
//
// Chromium keeps a plain 2D canvas on the GPU, where a semi-transparent pixel can come back one level off what the
// CPU gives for the same picture, by the GPU that drew it: an outline found by its colour, and the mesh cut along it,
// then hung on the machine. A canvas asked for with `willReadFrequently` is kept on the CPU, and is the faster to read.
// WebKit and Firefox read the same bytes either way, and WebKit is slower to read a worker's crops so asked: there the
// canvas is the plain one.

/**
 * Whether this is Chromium or a browser built on it. Only a secure page is told the brands; another has the user agent,
 * where a headless one is HeadlessChrome.
 */
export function isChromium(scope: typeof globalThis = globalThis): boolean {
  const browser = scope.navigator as (Navigator & { userAgentData?: { brands?: readonly { brand: string }[] } }) | undefined
  const brands = browser?.userAgentData?.brands
  // None at all where only the user agent was overridden.
  if (brands?.length) return brands.some(({ brand }) => brand === 'Chromium')
  return /Chrom(?:e|ium)\/\d/.test(browser?.userAgent ?? '')
}

/** getContext('2d')'s settings for a canvas to be read back: nothing but in Chromium. */
export function readbackSettings(scope: typeof globalThis = globalThis): CanvasRenderingContext2DSettings | undefined {
  return isChromium(scope) ? { willReadFrequently: true } : undefined
}
