import sharp from "sharp"
import { ACCENT, type Cells, INK } from "./cells.ts"
import { drawSkewer, SKEWER_SPAN } from "./skewer.ts"

interface Palette {
  dark: boolean
  ink: string
  accent: string
}

const rgba = (hex: string) =>
  [1, 3, 5].map((i) => Number.parseInt(hex.slice(i, i + 2), 16)).concat(255)

/** Renders a still of the skewer, one pixel per dither cell, on a transparent background. */
export function skewerPng(
  palette: Palette,
  width: number,
  height: number,
  pattern = 0
) {
  const cells: Cells = { data: new Uint8Array(width * height), width, height }
  drawSkewer(cells, {
    centerX: width / 2,
    centerY: height / 2,
    scale: width / SKEWER_SPAN,
    spin: 0.6,
    fill: 1,
    pattern,
    dark: palette.dark,
  })
  const ink = rgba(palette.ink)
  const accent = rgba(palette.accent)
  const pixels = Buffer.alloc(width * height * 4)
  for (const [i, cell] of cells.data.entries()) {
    if (cell === INK) pixels.set(ink, i * 4)
    else if (cell === ACCENT) pixels.set(accent, i * 4)
  }
  return sharp(pixels, { raw: { width, height, channels: 4 } })
}

export async function skewerDataUrl(palette: Palette) {
  const png = await skewerPng(palette, 186, 150)
    .png({ palette: true, colours: 4 })
    .toBuffer()
  return `data:image/png;base64,${png.toString("base64")}`
}
