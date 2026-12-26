// The stencil bits of the figure's own buffer: each is cleared by itself, so one marked stands while others are written.

export const COLLAR_STENCIL = 4
export const CROWN_STENCIL = 8
/** The upper arm of a modelled arm, where what the portrait draws over it stays in front. */
export const ARM3D_STENCIL = 16
/** Where the face is painted, marked once in a frame that draws something from behind it. */
export const FACE_STENCIL = 32
