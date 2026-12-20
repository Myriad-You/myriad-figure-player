// The worker that reads an atlas's pixels off the page's thread, as source text: it is started from a Blob, so a
// host's bundler has no worker file to find or copy, and nothing to configure. It is self-contained on purpose
// (no imports, no helpers from around it), and written as plain ES2017 that runs as a classic worker as it stands.
//
// Requests, each but 'close' answered by a reply with the same `seq`:
//   { seq, kind: 'open', atlas, blob, rects, touch, settings }: decodes `blob` and keeps it as atlas `atlas`; replies
//     with `rects`' crops and, if `touch`, the whole atlas's alpha.
//   { seq, kind: 'read', atlas, rects, settings }: replies with crops of an atlas kept open.
//   { kind: 'close', atlas }: lets the atlas go.
// `rects` is an Int32Array of [x, y, w, h] crops, `settings` what the canvases are asked for with (readback.ts). A
// reply is { seq, crops, touch } with each crop's RGBA bytes (an ArrayBuffer, or null where it could not be read) in
// the order asked, and the alpha as { alpha, width, height } or null; every buffer is transferred. Or
// { seq, error, unable } when the atlas cannot be read here (a blob that does not decode), `unable` when no atlas can
// be (no OffscreenCanvas, no 2D context): the page then reads it itself. A crop that fails alone (a canvas
// tainted by a cross-origin atlas) is null, as it is on the page.
//
// A crop is read exactly as readLayerPixels reads one on the page: drawn 1:1 into a canvas its own size, then
// read back; the alpha exactly as readTouchAtlas reads it: the atlas drawn whole at its own size, read back. The
// canvases are asked for with the settings the page's are: a browser may keep those with and without willReadFrequently
// on different backings (CPU and GPU), which round semi-transparent pixels differently, and the bytes are to be the
// page's.

export const ATLAS_READ_WORKER_SOURCE = `'use strict';
var atlases = new Map();
function unable(message) {
  var error = new Error(message);
  error.unable = true;
  return error;
}
function context2d(canvas, settings) {
  var context = canvas.getContext('2d', settings);
  if (!context) throw unable('no 2D context');
  return context;
}
function crops(bitmap, rects, settings, transfer) {
  var out = [];
  for (var i = 0; i < rects.length; i += 4) {
    var w = rects[i + 2];
    var h = rects[i + 3];
    var canvas = new OffscreenCanvas(w, h);
    var context = context2d(canvas, settings);
    var bytes = null;
    try {
      context.drawImage(bitmap, rects[i], rects[i + 1], w, h, 0, 0, w, h);
      bytes = context.getImageData(0, 0, w, h).data.buffer;
    } catch (error) {
      bytes = null;
    }
    canvas.width = 0;
    canvas.height = 0;
    out.push(bytes);
    if (bytes) transfer.push(bytes);
  }
  return out;
}
function touch(bitmap, settings, transfer) {
  var canvas = new OffscreenCanvas(bitmap.width, bitmap.height);
  var context = context2d(canvas, settings);
  var result = null;
  try {
    context.drawImage(bitmap, 0, 0);
    var pixels = context.getImageData(0, 0, bitmap.width, bitmap.height).data;
    var alpha = new Uint8Array(bitmap.width * bitmap.height);
    for (var k = 0; k < alpha.length; k++) alpha[k] = pixels[k * 4 + 3];
    result = { alpha: alpha.buffer, width: bitmap.width, height: bitmap.height };
    transfer.push(alpha.buffer);
  } catch (error) {
    result = null;
  }
  canvas.width = 0;
  canvas.height = 0;
  return result;
}
self.onmessage = async function (event) {
  var data = event.data;
  if (data.kind === 'close') {
    var closing = atlases.get(data.atlas);
    atlases.delete(data.atlas);
    if (closing) closing.close();
    return;
  }
  try {
    if (typeof OffscreenCanvas !== 'function') throw unable('no OffscreenCanvas');
    var bitmap = atlases.get(data.atlas);
    if (data.kind === 'open') {
      bitmap = await createImageBitmap(data.blob, { premultiplyAlpha: 'premultiply' });
      atlases.set(data.atlas, bitmap);
    }
    if (!bitmap) throw new Error('no such atlas');
    var transfer = [];
    var read = crops(bitmap, data.rects, data.settings, transfer);
    var alpha = data.touch ? touch(bitmap, data.settings, transfer) : null;
    self.postMessage({ seq: data.seq, crops: read, touch: alpha }, transfer);
  } catch (error) {
    self.postMessage({ seq: data.seq, error: String(error), unable: Boolean(error && error.unable) });
  }
};
`
