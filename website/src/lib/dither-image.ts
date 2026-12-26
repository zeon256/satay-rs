import sharp from "sharp"
import { CELL, threshold } from "./dither"

const COLUMNS = 104
const ROWS = 80
/** Rows between which the image dissolves, so the text below it stays clear. */
const DISSOLVE = [34, 56] as const
/** Color steps per channel, on top of zero. */
const STEPS = 3

export const DITHERED_WIDTH = COLUMNS * CELL
export const DITHERED_HEIGHT = ROWS * CELL

/** Dithers an image in its own colors, one pixel per cell. White is left out. */
export async function ditheredDataUrl(file: string) {
  const trimmed = await sharp(file).trim().toBuffer()
  const pixels = await sharp(trimmed)
    .resize(COLUMNS, ROWS, {
      fit: "contain",
      position: "top",
      background: "#0000",
    })
    .ensureAlpha()
    .raw()
    .toBuffer()

  const [from, to] = DISSOLVE
  for (let y = 0; y < ROWS; y++) {
    const density = (to - y) / (to - from)
    for (let x = 0; x < COLUMNS; x++) {
      const i = (y * COLUMNS + x) * 4
      const level = threshold(x, y)
      let white = true
      for (let c = i; c < i + 3; c++) {
        const step = Math.min(
          STEPS,
          Math.floor((pixels[c]! / 255) * STEPS + level)
        )
        pixels[c] = (step * 255) / STEPS
        white &&= step === STEPS
      }
      // An offset pattern, or the dissolve would only ever drop the dark cells.
      const lit =
        !white && pixels[i + 3]! > 127 && threshold(x + 3, y + 5) < density
      pixels[i + 3] = lit ? 255 : 0
    }
  }

  const png = await sharp(pixels, {
    raw: { width: COLUMNS, height: ROWS, channels: 4 },
  })
    .png({ palette: true })
    .toBuffer()
  return `data:image/png;base64,${png.toString("base64")}`
}
