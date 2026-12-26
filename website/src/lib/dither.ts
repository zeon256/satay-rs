/** Size of one dither cell in CSS pixels. Shared by the tiles and the hero canvas. */
export const CELL = 4

/** 8×8 ordered-dither thresholds in (0, 1), indexed by `(y & 7) * 8 + (x & 7)`. */
export const BAYER = Float32Array.from({ length: 64 }, (_, i) => {
  const x = i & 7
  const y = i >> 3
  let value = 0
  for (let bit = 0; bit < 3; bit++) {
    const shift = 2 - bit
    const xb = (x >> bit) & 1
    const yb = (y >> bit) & 1
    value |= ((xb ^ yb) << (2 * shift + 1)) | (yb << (2 * shift))
  }
  return (value + 0.5) / 64
})

export const threshold = (x: number, y: number) => BAYER[(y & 7) * 8 + (x & 7)]!

/** SVG path covering every lit cell, with horizontal runs merged. */
export function cellPath(
  width: number,
  height: number,
  lit: (x: number, y: number) => boolean
) {
  let path = ""
  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      if (!lit(x, y)) continue
      const start = x
      while (x + 1 < width && lit(x + 1, y)) x++
      const run = x - start + 1
      path += `M${start} ${y}h${run}v1h-${run}z`
    }
  }
  return path
}

function maskUrl(
  width: number,
  height: number,
  lit: (x: number, y: number) => boolean
) {
  const svg = `<svg xmlns='http://www.w3.org/2000/svg' width='${width * CELL}' height='${height * CELL}' viewBox='0 0 ${width} ${height}' shape-rendering='crispEdges'><path d='${cellPath(width, height, lit)}'/></svg>`
  return `url("data:image/svg+xml,${encodeURIComponent(svg)}")`
}

const EDGE_ROWS = 32

/** Mask tiles used by the stylesheets, set as custom properties on `<html>`. */
export const ditherVars = {
  "--dither-edge": maskUrl(
    8,
    EDGE_ROWS,
    (x, y) => (y + 0.5) / EDGE_ROWS > threshold(x, y)
  ),
}
