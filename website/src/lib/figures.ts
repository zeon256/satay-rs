import { ACCENT, EMPTY, INK } from "./cells"
import { cellPath, threshold } from "./dither"
import { flicker } from "./noise"

export const FIGURE_SIZE = 32
const CENTER = (FIGURE_SIZE - 1) / 2

type Cell = (x: number, y: number) => boolean
interface Figure {
  ink: Cell
  accent: Cell
}
/** Takes seconds. Zero is the still that the build draws and reduced motion keeps. */
type Motion = (time: number) => Figure

const box =
  (left: number, top: number, width: number, height = width): Cell =>
  (x, y) =>
    x >= left && x < left + width && y >= top && y < top + height
const outline =
  (left: number, top: number, size: number, line: number): Cell =>
  (x, y) =>
    box(left, top, size)(x, y) &&
    !box(left + line, top + line, size - 2 * line)(x, y)
const any =
  (...cells: Cell[]): Cell =>
  (x, y) =>
    cells.some((cell) => cell(x, y))
const both =
  (a: Cell, b: Cell): Cell =>
  (x, y) =>
    a(x, y) && b(x, y)
const density =
  (level: number | ((x: number, y: number) => number)): Cell =>
  (x, y) =>
    threshold(x, y) < (typeof level === "number" ? level : level(x, y))

/** How far `value` is through a stretch that begins at `start`, 0 to 1. */
const ramp = (value: number, start: number, length: number) =>
  Math.max(0, Math.min(1, (value - start) / length))
/** Rises to 1 halfway through a step and falls back. */
const bump = (time: number, start: number, duration: number) =>
  Math.sin(Math.PI * ramp(time, start, duration))
const mix = (from: number, to: number, amount: number) =>
  from + (to - from) * amount

const stick = box(0, 15, 32, 2)
const without =
  (cell: Cell, ...holes: Cell[]): Cell =>
  (x, y) =>
    cell(x, y) && !any(...holes)(x, y)

const pairBlocks = any(box(2, 11, 10), box(20, 11, 10))

/** What has been in the slot. The first is in the still. */
const FILLINGS: ReadonlyArray<Cell> = [
  density(0.5),
  (x) => x % 4 < 2,
  (x, y) => (x + y) % 4 < 2,
  (x, y) => Math.max(Math.abs(x - CENTER), Math.abs(y - CENTER)) % 4 < 2,
]

/** Left, top and width of each line in the listing. */
const LINES = [
  [3, 4, 14],
  [7, 8, 18],
  [7, 12, 11],
  [11, 16, 18],
  [11, 20, 15],
  [7, 24, 8],
  [3, 28, 3],
] as const
const STILL_LINE = 3

/**
 * The sizes a square passes through as it grows, from nothing to off the grid.
 * `line` is how much of its edge is ink and `fill` how much accent it holds.
 */
const SQUARES = [
  { half: 0, line: 0, fill: 1 },
  { half: 3, line: 0, fill: 1 },
  { half: 8, line: 1, fill: 0 },
  { half: 14, line: 1, fill: 0.25 },
  { half: 22, line: 1, fill: 0 },
]

/** How far a cell is from the middle of the stop sign, whose edge is at 13. */
function signReach(x: number, y: number) {
  const across = Math.abs(x - CENTER)
  const down = Math.abs(y - CENTER)
  return Math.max(across, down, ((across + down) * 13) / 18)
}

const figures = {
  /** Two blocks on a stick. Something passes through both, and neither one moves. */
  pair: (time) => {
    const front = (time % 4) * 14 - 8
    const glow = both(
      pairBlocks,
      density((x) => 1 - Math.abs(x - front) / 6)
    )
    return {
      ink: without(pairBlocks, glow),
      accent: any(
        glow,
        without(any(stick, box(Math.round(front) - 2, 13, 4, 6)), pairBlocks)
      ),
    }
  },
  /** A frame that stays, filled with one thing after another that isn't ours. */
  slot: (time) => {
    const t = time % 2.8
    const swaps = Math.floor(time / 2.8) + (t < 2 ? 0 : 1)
    const fill = t < 2 ? 1 - ramp(t, 1.4, 0.5) : ramp(t, 2.2, 0.5)
    return {
      ink: outline(7, 7, 18, 2),
      accent: any(
        both(
          both(box(9, 9, 14), FILLINGS[swaps % FILLINGS.length]!),
          density(fill)
        ),
        without(stick, box(7, 7, 18))
      ),
    }
  },
  /** Five characters fit. The sixth runs into the bar. */
  limit: (time) => {
    const t = time % 5.4
    // Deleted from the end, then typed again.
    const typed =
      t < 2.6
        ? 6 - Math.floor(ramp(t, 1.6, 0.6) * 6)
        : Math.floor(ramp(t, 2.6, 0.9) * 5)
    const sixth =
      t < 2.6
        ? both(box(28, 14, 4), density(typed === 6 ? 0.4 : 0))
        : both(
            box(t < 4 ? Math.round(32 - 5 * ramp(t, 3.7, 0.2)) : 28, 14, 4),
            density(1 - 0.6 * ramp(t, 4, 0.6))
          )
    const jolt = Math.round(4 * bump(t, 3.85, 0.45))
    return {
      ink: any(
        ...[0, 5, 10, 15, 20].slice(0, typed).map((x) => box(x, 14, 4)),
        sixth
      ),
      accent: box(25, 6 - jolt, 2, 20 + 2 * jolt),
    }
  },
  /** A stop sign that opens its mouth. The noise carries past its edge. */
  stop: (time) => {
    const t = time % 4
    const shouts = [1.4, 1.95]
    const open = Math.round(
      2 * Math.max(...shouts.map((start) => bump(t, start, 0.5)))
    )
    const mouth = box(8, 14 - open, 16, 4 + 2 * open)
    const rings = shouts.map((start) => mix(-3, 26, ramp(t, start, 1.2)))
    const ring = density((x, y) => {
      const reach = signReach(x, y)
      const nearest = Math.min(
        ...rings.map((radius) => Math.abs(reach - radius))
      )
      // Outside the sign it fades, so it never meets the edge of the grid.
      return ramp(19 - reach, 0, 6) * (1 - nearest / 3)
    })
    return {
      // Rings are cut out of the sign and drawn around it.
      ink: without((x, y) => signReach(x, y) < 13 !== ring(x, y), mouth),
      accent: mouth,
    }
  },
  /** Solid where it's known, unsettled where it isn't, but still a block. */
  unknown: (time) => ({
    ink: both(
      box(3, 7, 26, 18),
      density((x, y) => {
        const doubt = (x - 3) / 22
        // Swapping the axes turns heat that rises into heat that blows to the right.
        const heat = (flicker(y, -x, time) - 0.5) * Math.min(1, time)
        return 1.1 - doubt + heat * doubt * 1.4
      })
    ),
    accent: without(outline(1, 3, 30, 2), box(0, 0, 32, 5), box(0, 27, 32, 5)),
  }),
  /** Read a line at a time, the way a debugger steps. */
  listing: (time) => {
    const step = 0.8
    // The still has just read its line to the end.
    const read = time + STILL_LINE * step + 0.5
    const current = Math.floor(read / step) % LINES.length
    const [left, top, width] = LINES[current]!
    const mark = box(
      left,
      top,
      Math.min(width, Math.ceil((read % step) * 40)),
      2
    )
    return {
      ink: without(any(...LINES.map(([x, y, w]) => box(x, y, w, 2))), mark),
      accent: mark,
    }
  },
  /** The same shape inside itself, all the way in. */
  nested: (time) => {
    const grown = ramp(time % 3.4, 1.4, 2)
    const amount = grown * grown * (3 - 2 * grown)
    // Every square grows into the next one's place, so the loop has no seam.
    const squares = SQUARES.slice(1).map((to, i) => {
      const from = SQUARES[i]!
      return {
        half: Math.round(mix(from.half, to.half, amount)),
        line: mix(from.line, to.line, amount),
        fill: mix(from.fill, to.fill, amount),
      }
    })
    const cell = (x: number, y: number) => {
      const reach = Math.max(Math.abs(x - CENTER), Math.abs(y - CENTER)) + 0.5
      const square = squares.find(({ half }) => reach <= half)
      if (!square) return EMPTY
      const level = threshold(x, y)
      if (reach > square.half - 2) return level < square.line ? INK : ACCENT
      return level < square.fill ? ACCENT : EMPTY
    }
    return {
      ink: (x, y) => cell(x, y) === INK,
      accent: (x, y) => cell(x, y) === ACCENT,
    }
  },
  /** Room for one more: solid in the middle, dissolving at the tips. */
  plus: () => ({
    ink: () => false,
    accent: both(
      any(box(11, 0, 10, 32), box(0, 11, 32, 10)),
      density((x, y) => 1.5 - Math.hypot(x - CENTER, y - CENTER) / 14)
    ),
  }),
} satisfies Record<string, Motion>

export type FigureName = keyof typeof figures

export function figurePaths(name: FigureName, time = 0) {
  const { ink, accent } = figures[name](time)
  return {
    ink: cellPath(FIGURE_SIZE, FIGURE_SIZE, ink),
    accent: cellPath(FIGURE_SIZE, FIGURE_SIZE, accent),
  }
}
