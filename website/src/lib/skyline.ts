import { ACCENT, type Cells, EMPTY, INK } from "./cells"
import { threshold } from "./dither"
import { flicker, hash, noise } from "./noise"

/**
 * Draws the footer's night skyline into a caller-owned cell buffer. The cities sit
 * west to east: Kuala Lumpur, Singapore, Jakarta. Narrow pages crop to Singapore.
 */

/** Rows of water under the city. */
const WATER = 14
/** Rows the glow behind the city climbs above the water. */
const GLOW = 48

/** The buildings hold still, so they are drawn once per size with these extra cells. */
const WALL = 3
const WINDOW = 4

export interface Skyline {
  /** `EMPTY` is open sky, `INK` a lit wall, `WALL` a dark one, `WINDOW` comes and goes. */
  scene: Uint8Array
  width: number
  /** First row of water. */
  horizon: number
  singapore: number
  jakarta: number
  stars: Star[]
}

interface Star {
  x: number
  y: number
  /** Where in its twinkle the star starts, in radians. */
  phase: number
  /** Grows into a cross at its brightest. */
  big: boolean
}

/** An area in cells. */
export interface Box {
  left: number
  top: number
  right: number
  bottom: number
}

/**
 * Ink density of a building, `dx` columns right of its middle and `up` rows above
 * the water. `OUT` is outside it.
 */
type Shape = (dx: number, up: number) => number
const OUT = -1

interface Building {
  shape: Shape
  /** Furthest the shape gets from its middle column, and its height. */
  reach: number
  height: number
  windows: boolean
}

const DECK = 30
/** How far each row of the SkyPark's hull is cut back at the ends, bottom row first. */
const HULL = [7, 3, 1, 0]

const marinaBaySands: Building = {
  reach: 36,
  height: DECK + 6,
  windows: true,
  shape(dx, up) {
    if (up >= DECK + HULL.length) {
      const palms = Math.abs(((dx + 60) % 20) - 10) < (up === DECK + 4 ? 5 : 2)
      return palms && dx > -30 && dx < 26 ? 0.7 : OUT
    }
    if (up >= DECK) {
      const cut = HULL[up - DECK]!
      return dx >= -36 + cut && dx <= 30 - cut ? 1 : OUT
    }
    for (let middle = -20; middle <= 20; middle += 20) {
      const x = dx - middle
      const splay = Math.max(0, (16 - up) / 16)
      if (Math.abs(x) > 6 + splay * splay * 2.5) continue
      // Each tower is two slabs that part towards the ground.
      if (Math.abs(x) < (13 - up) * 0.22) return OUT
      return x === 0 ? 0 : x < 0 ? 0.75 : 0.3
    }
    return OUT
  },
}

/** Heights where a Petronas tower steps in by one cell on each side. */
const PETRONAS_STEPS = [22, 30, 36, 40, 43, 46]

const petronas: Building = {
  reach: 16,
  height: 56,
  windows: true,
  shape(dx, up) {
    const half = PETRONAS_STEPS.filter((step) => up < step).length
    const x = dx < 0 ? dx + 10 : dx - 10
    if (Math.abs(x) <= half) {
      if (half === 0 || up % 5 === 4) return 1
      return 0.5 - (x / half) * 0.35
    }
    const across = Math.abs(dx)
    if (across > 4) return OUT
    if (up === 21 || up === 22) return 1
    return up > 13 && up < 21 && Math.round((21 - up) / 2) === across ? 1 : OUT
  },
}

const MONAS_TOP = 45

const monas: Building = {
  reach: 15,
  height: MONAS_TOP,
  windows: false,
  shape(dx, up) {
    const x = Math.abs(dx)
    if (up < 7) return x <= 5 ? 0.35 : OUT
    if (up < 12) return x <= 8 + (up - 7) * 1.6 ? (up === 11 ? 1 : 0.55) : OUT
    if (up >= MONAS_TOP - 3) return x <= 4 ? 1 : OUT
    return x <= 3.3 - (up - 12) * 0.06 ? (dx < 1 ? 0.9 : 0.3) : OUT
  },
}

const wisma46: Building = {
  reach: 7,
  height: 52,
  windows: true,
  shape(dx, up) {
    if (dx === 2) return 1
    if (dx > 2) return dx <= 7 && up < 33 ? 0.25 : OUT
    // The glass side curves up to the mast like a pen nib.
    const curve = (2 - dx) / 9
    return dx >= -7 && up < 26 + 16 * Math.sqrt(1 - curve * curve) ? 0.6 : OUT
  },
}

/** Windows sit on a grid, and most rooms never have a light on. */
const isWindow = (dx: number, up: number, x: number) =>
  up % 3 === 1 && dx % 2 !== 0 && hash(up * 911 + x) > 0.65

function build(skyline: Skyline, middle: number, building: Building) {
  const { scene, width, horizon } = skyline
  const { shape, reach, height, windows } = building
  const inside = (dx: number, up: number) =>
    up >= 0 && up < height && shape(dx, up) !== OUT
  for (let up = 0; up <= height; up++) {
    const y = horizon - 1 - up
    if (y < 0) return
    for (let dx = -reach - 1; dx <= reach + 1; dx++) {
      const x = middle + dx
      if (x < 0 || x >= width) continue
      let cell = EMPTY
      if (inside(dx, up)) {
        const ink = shape(dx, up)
        if (ink > threshold(x, y)) cell = INK
        else cell = WALL
        if (windows && ink < 1 && isWindow(dx, up, x)) cell = WINDOW
      } else if (
        inside(dx - 1, up) ||
        inside(dx + 1, up) ||
        inside(dx, up - 1)
      ) {
        // A dark outline keeps the glow off the walls.
        cell = WALL
      }
      if (cell !== EMPTY) scene[y * width + x] = cell
    }
  }
}

/** Dark, low buildings between the landmarks. They stay clear of Marina Bay Sands. */
function buildStreets(skyline: Skyline, size: number, tallest: number) {
  const { scene, width, horizon, singapore } = skyline
  for (let x = 0; x < width; x++) {
    const dx = x - singapore
    if (Math.abs(dx) < 41) continue
    const block = Math.floor(dx / size)
    const roof = Math.floor(4 + hash(block * size) * (tallest - 4))
    for (let up = 0; up < roof; up++)
      scene[(horizon - 1 - up) * width + x] = isWindow(dx, up, x)
        ? WINDOW
        : WALL
  }
}

/** The sky holds at most one star per block of this many cells, so they never clump. */
const STAR_BLOCK = 13
/** Cells kept dark around everything the stars avoid. */
const STAR_MARGIN = 6

function placeStars(skyline: Skyline, avoid: readonly Box[]) {
  const { scene, stars, width, horizon } = skyline
  const lowest = horizon - GLOW
  for (let row = 0; row * STAR_BLOCK < lowest; row++) {
    for (let column = 0; column * STAR_BLOCK < width; column++) {
      const seed = (row * 977 + column) * 4
      const x = Math.floor((column + hash(seed)) * STAR_BLOCK)
      const y = Math.floor((row + hash(seed + 1)) * STAR_BLOCK)
      // One cell in from every edge leaves room for the cross.
      if (x < 1 || x >= width - 1 || y < 1 || y >= lowest) continue
      if (scene[y * width + x] !== EMPTY) continue
      const isCovered = avoid.some(
        (box) =>
          x > box.left - STAR_MARGIN &&
          x < box.right + STAR_MARGIN &&
          y > box.top - STAR_MARGIN &&
          y < box.bottom + STAR_MARGIN
      )
      if (isCovered) continue
      stars.push({
        x,
        y,
        phase: hash(seed + 2) * 2 * Math.PI,
        big: hash(seed + 3) > 0.8,
      })
    }
  }
}

/** Stars stay out of the `avoid` areas. */
export function createSkyline(
  width: number,
  height: number,
  avoid: readonly Box[]
): Skyline {
  const singapore = Math.floor(width / 2)
  // At least 79 keeps the neighbors off phones, and whole on a 768px tablet.
  const apart = Math.round(Math.min(130, Math.max(79, width * 0.33)))
  const jakarta = singapore + apart
  const kualaLumpur = singapore - apart
  const skyline: Skyline = {
    scene: new Uint8Array(width * height),
    width,
    horizon: height - WATER,
    singapore,
    jakarta,
    stars: [],
  }
  buildStreets(skyline, 11, 22)
  buildStreets(skyline, 7, 13)
  build(skyline, kualaLumpur, petronas)
  build(skyline, singapore, marinaBaySands)
  build(skyline, jakarta + 28, wisma46)
  build(skyline, jakarta, monas)
  placeStars(skyline, avoid)
  return skyline
}

/** A twinkle lasts about 4 seconds, as long as the hero shows each transport. */
const TWINKLE = 1.5

function drawStars(cells: Cells, skyline: Skyline, time: number) {
  const { data } = cells
  const { stars, width } = skyline
  for (const { x, y, phase, big } of stars) {
    const light = Math.sin(time * TWINKLE + phase)
    if (light < -0.3) continue
    const i = y * width + x
    data[i] = INK
    if (big && light > 0.7)
      data[i - 1] = data[i + 1] = data[i - width] = data[i + width] = INK
  }
}

/** The light show on the SkyPark: where each beam starts, leans and how fast it sweeps. */
const BEAMS = [
  // Fast enough that beams and water shimmer as much as the hero's skewer and embers.
  { x: -25, lean: -0.45, speed: 0.8 },
  { x: 19, lean: 0.4, speed: 0.68 },
]
const BEAM_FOOT = DECK + HULL.length
const BEAM_LENGTH = 30

function drawBeams(cells: Cells, skyline: Skyline, time: number) {
  const { scene, width, horizon, singapore } = skyline
  for (const { x: foot, lean, speed } of BEAMS) {
    const slope = lean + 0.4 * Math.sin(time * speed + foot)
    for (let rise = 1; rise < BEAM_LENGTH; rise++) {
      const y = horizon - 1 - BEAM_FOOT - rise
      if (y < 0) break
      const middle = singapore + foot + rise * slope
      const half = 1.5 + rise * 0.22
      const light = 1 - rise / BEAM_LENGTH
      const from = Math.max(0, Math.ceil(middle - half))
      const to = Math.min(width - 1, Math.floor(middle + half))
      for (let x = from; x <= to; x++) {
        const fade = 1 - Math.abs(x - middle) / half
        const i = y * width + x
        if (scene[i] === EMPTY && light * fade > threshold(x, y))
          cells.data[i] = INK
      }
    }
  }
}

const FLAME = 10

/** The gold flame on top of Monas. */
function drawFlame(cells: Cells, skyline: Skyline, time: number) {
  const { width, horizon, jakarta } = skyline
  for (let up = 0; up < FLAME; up++) {
    const y = horizon - 1 - MONAS_TOP - up
    if (y < 0) return
    const tip = up / FLAME
    const sway = (noise(0, up * 0.2 - time * 2.1) - 0.5) * 5 * tip
    const half = 4.6 * Math.sqrt(tip + 0.35) * (1 - tip)
    const from = Math.max(0, Math.ceil(jakarta + sway - half))
    const to = Math.min(width - 1, Math.floor(jakarta + sway + half))
    for (let x = from; x <= to; x++) cells.data[y * width + x] = ACCENT
  }
}

/** Mirrors the finished rows above the water, squeezed, rippling and thinning out. */
function drawWater(cells: Cells, skyline: Skyline, time: number) {
  const { data } = cells
  const { width, horizon } = skyline
  // The first row stays dark, which sets the city apart from its reflection.
  for (let depth = 1; depth < WATER; depth++) {
    const y = horizon + depth
    const source = (horizon - depth * 3) * width
    const strength = 0.7 - (depth / WATER) * 0.6
    const swell = Math.sin(depth * 1.7 - time * 0.8) * (0.5 + depth * 0.15)
    for (let x = 0; x < width; x++) {
      if (threshold(x, y) > strength) continue
      const chop = (noise(x * 0.09, depth * 0.6 + time * 0.3) - 0.5) * 5
      const from = Math.min(
        width - 1,
        Math.max(0, Math.round(x + swell + chop))
      )
      data[y * width + x] = data[source + from]!
    }
  }
}

/**
 * Draws one frame into cleared cells the skyline was created for. `built` is how
 * much of the city has materialized, 0 to 1, and `time` is in seconds.
 */
export function drawSkyline(
  cells: Cells,
  skyline: Skyline,
  built: number,
  time: number
) {
  const { data } = cells
  const { scene, width, horizon } = skyline
  // The Petronas towers are the tallest, so nothing here starts above them.
  for (let y = Math.max(0, horizon - petronas.height); y < horizon; y++) {
    const height = 1 - (horizon - y) / GLOW
    for (let x = 0; x < width; x++) {
      const i = y * width + x
      const level = threshold(x, y)
      const cell = level < built ? scene[i]! : EMPTY
      if (cell === INK) {
        data[i] = INK
      } else if (cell === WINDOW) {
        const room = hash(i)
        if ((room * 9 + time * (0.02 + room * 0.03)) % 1 < 0.7) data[i] = ACCENT
      } else if (cell === EMPTY && height > 0) {
        const haze = flicker(x, y, time)
        if (height * (height * 1.05 + (haze - 0.5) * 0.8) > level)
          data[i] = ACCENT
      }
    }
  }
  drawStars(cells, skyline, time)
  if (built === 1) drawBeams(cells, skyline, time)
  drawFlame(cells, skyline, time)
  drawWater(cells, skyline, time)
}
