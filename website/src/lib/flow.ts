import sharp from "sharp"
import { threshold } from "./dither"

/** Cells in one wave. It moves one cell per frame, so this is also the frame count. */
const LENGTH = 96
/** Cells across a stick. */
const THICKNESS = 2

async function maskUrl(alpha: Uint8Array, width: number, height: number) {
  const pixels = Buffer.alloc(alpha.length * 4)
  for (const [i, value] of alpha.entries()) pixels[i * 4 + 3] = value
  const png = await sharp(pixels, { raw: { width, height, channels: 4 } })
    .png({ palette: true, colours: 2 })
    .toBuffer()
  return `url("data:image/png;base64,${png.toString("base64")}")`
}

/**
 * Sprites of a dithered wave traveling along a stick, one pixel per cell. The
 * wave moves but the cells don't: each one only switches on and off.
 */
export async function flowVars() {
  const across = LENGTH * THICKNESS
  const right = new Uint8Array(LENGTH * across)
  const down = new Uint8Array(LENGTH * across)
  for (let frame = 0; frame < LENGTH; frame++) {
    for (let x = 0; x < LENGTH; x++) {
      // Never thin enough to stop reading as a line.
      const density = 0.7 + 0.4 * Math.cos((2 * Math.PI * (x - frame)) / LENGTH)
      for (let y = 0; y < THICKNESS; y++) {
        if (density <= threshold(x, y)) continue
        const row = frame * THICKNESS + y
        right[row * LENGTH + x] = 255
        down[x * across + row] = 255
      }
    }
  }
  return {
    "--flow-right": await maskUrl(right, LENGTH, across),
    "--flow-down": await maskUrl(down, across, LENGTH),
  }
}
