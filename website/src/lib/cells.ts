/** What a dither cell can hold. Renderers fill these in and the painter colors them. */
export const EMPTY = 0
export const INK = 1
export const ACCENT = 2

export interface Cells {
  data: Uint8Array
  width: number
  height: number
}
