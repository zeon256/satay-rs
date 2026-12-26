import { ACCENT, type Cells, INK } from "../lib/cells"
import { CELL } from "../lib/dither"

/** Every canvas shares these, so they all move at one pace. */
export const FRAME_MS = 1000 / 24
/** How long a block or a building takes to materialize. */
export const FILL_MS = 520

/** Canvas pixels are little-endian ABGR when written as 32-bit words. */
function packColor(css: string) {
  const [r = 0, g = 0, b = 0] = css.match(/\d+/g)!.map(Number)
  return ((255 << 24) | (b << 16) | (g << 8) | r) >>> 0
}

/** Paints a cell buffer on a canvas, one pixel per cell, scaled up by CSS. */
export function cellCanvas(canvas: HTMLCanvasElement) {
  const context = canvas.getContext("2d")!
  const cells: Cells = { data: new Uint8Array(0), width: 0, height: 0 }
  let image: ImageData
  let pixels: Uint32Array
  let ink = 0
  let accent = 0

  return {
    cells,
    /** Covers a box given in CSS pixels. */
    resize(boxWidth: number, boxHeight: number) {
      const width = Math.ceil(boxWidth / CELL)
      const height = Math.ceil(boxHeight / CELL)
      if (cells.width === width && cells.height === height) return
      canvas.width = width
      canvas.height = height
      canvas.style.width = `${width * CELL}px`
      canvas.style.height = `${height * CELL}px`
      cells.data = new Uint8Array(width * height)
      cells.width = width
      cells.height = height
      image = context.createImageData(width, height)
      pixels = new Uint32Array(image.data.buffer)
    },
    /** Takes ink from the canvas's `color` and accent from its `border-color`. */
    readColors() {
      const style = getComputedStyle(canvas)
      ink = packColor(style.color)
      accent = packColor(style.borderTopColor)
    },
    paint() {
      for (let i = 0; i < pixels.length; i++) {
        const cell = cells.data[i]
        pixels[i] = cell === INK ? ink : cell === ACCENT ? accent : 0
      }
      context.putImageData(image, 0, 0)
    },
  }
}
