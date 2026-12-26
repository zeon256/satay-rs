import { cellPath } from "./dither.ts"

/** Three pieces on a stick: solid, half, sparse. */
const DENSITIES: ReadonlyArray<(x: number, y: number) => boolean> = [
  () => true,
  (x, y) => (x + y) % 2 === 0,
  (x, y) => x % 2 === 0 && y % 2 === 0,
]

const pieceAt = (
  x: number,
  y: number,
  size: number,
  origins: ReadonlyArray<readonly [number, number]>
) =>
  origins.some(([left, top], piece) => {
    const px = x - left
    const py = y - top
    return (
      px >= 0 && py >= 0 && px < size && py < size && DENSITIES[piece]!(px, py)
    )
  })

export const MARK_SIZE = 25
export const markPath = cellPath(
  MARK_SIZE,
  MARK_SIZE,
  (x, y) =>
    (x + y === MARK_SIZE - 1 && (x < 2 || y < 2)) ||
    pieceAt(x, y, 7, [
      [2, 16],
      [9, 9],
      [16, 2],
    ])
)

/** Redrawn on a 16-cell grid so it stays sharp in a browser tab. */
export const SMALL_MARK_SIZE = 16
export const smallMarkPath = cellPath(
  SMALL_MARK_SIZE,
  SMALL_MARK_SIZE,
  (x, y) =>
    (x === 15 && y === 0) ||
    pieceAt(x, y, 5, [
      [0, 11],
      [5, 6],
      [10, 1],
    ])
)
