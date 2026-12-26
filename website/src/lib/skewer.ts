import { ACCENT, type Cells, INK } from "./cells.ts"
import { threshold } from "./dither.ts"
import { flicker } from "./noise.ts"

/**
 * Draws the hero skewer into a caller-owned cell buffer. No canvas, no DOM: the
 * browser paints the cells on a canvas, the build turns them into PNGs.
 */

export interface SkewerFrame {
  /** Cell coordinates of the middle of the skewer. */
  centerX: number
  centerY: number
  /** Cells per scene unit. The whole skewer is about `SKEWER_SPAN` units wide. */
  scale: number
  /** Rotation around the stick, in radians. The slot turns the other way. */
  spin: number
  /** How much of the slot's block has materialized, 0 to 1. */
  fill: number
  /** Texture of the slot's block. */
  pattern: number
  /** Ink draws highlights on a dark page and shadows on a light one. */
  dark: boolean
}

type Vec3 = readonly [number, number, number]

export const SKEWER_SPAN = 5.9

const TILT = 0.5
const YAW = 0.5
const STICK_START = -3.7
const STICK_END = 3.8
const STICK_RADIUS = 0.085
const PIECE_X = 1.92
const REQUEST_HALF: Vec3 = [0.7, 0.82, 0.76]
const SLOT_HALF: Vec3 = [0.6, 0.6, 0.6]
const DECODE_HALF: Vec3 = [0.68, 0.78, 0.82]
const FRAME_HALF = 0.78
const FRAME_BAR = 0.06

const normalize = ([x, y, z]: Vec3): Vec3 => {
  const length = Math.hypot(x, y, z)
  return [x / length, y / length, z / length]
}
const cross = (a: Vec3, b: Vec3): Vec3 => [
  a[1] * b[2] - a[2] * b[1],
  a[2] * b[0] - a[0] * b[2],
  a[0] * b[1] - a[1] * b[0],
]

const AXIS: Vec3 = [
  Math.cos(TILT) * Math.cos(YAW),
  Math.sin(TILT),
  Math.cos(TILT) * Math.sin(YAW),
]
const SIDE = normalize(cross(AXIS, [0, 1, 0]))
const UP = cross(SIDE, AXIS)

/** Directions towards the light that draws in ink and the one that draws in accent. */
interface Lights {
  key: Vec3
  ember: Vec3
}
const LIGHTS: Lights = {
  key: normalize([-0.5, 0.85, 0.5]),
  ember: normalize([0.35, -1, 0.35]),
}
/** The decoder is lit the other way up, so its accent side is not the request's. */
const DECODE_LIGHTS: Lights = {
  key: normalize([0.5, -0.85, 0.5]),
  ember: normalize([-0.5, 1, 0.35]),
}

const AXIS_ON_SCREEN = Math.hypot(AXIS[0], AXIS[1])

/**
 * Where a point lands on screen, in scene units (y grows upwards): `x` along the
 * stick, then `off` away from it, at a right angle to the stick as drawn.
 */
export const project = (x: number, off: number) => ({
  u: x * AXIS[0] - (off * AXIS[1]) / AXIS_ON_SCREEN,
  v: x * AXIS[1] + (off * AXIS[0]) / AXIS_ON_SCREEN,
})
export const PIECES = { request: -PIECE_X, slot: 0, decode: PIECE_X }

/** Furthest any piece gets from the stick on screen, whatever its rotation. */
export const PIECE_REACH = Math.max(
  Math.hypot(REQUEST_HALF[1], REQUEST_HALF[2]),
  Math.hypot(FRAME_HALF, FRAME_HALF),
  Math.hypot(DECODE_HALF[1], DECODE_HALF[2])
)

interface Box {
  x: number
  half: Vec3
  /** Rows are the stick, up and side axes in world space. */
  basis: readonly [Vec3, Vec3, Vec3]
}

function boxAt(x: number, half: Vec3, spin: number): Box {
  const c = Math.cos(spin)
  const s = Math.sin(spin)
  const up: Vec3 = [
    UP[0] * c + SIDE[0] * s,
    UP[1] * c + SIDE[1] * s,
    UP[2] * c + SIDE[2] * s,
  ]
  const side: Vec3 = [
    SIDE[0] * c - UP[0] * s,
    SIDE[1] * c - UP[1] * s,
    SIDE[2] * c - UP[2] * s,
  ]
  return { x, half, basis: [AXIS, up, side] }
}

/** Nearest hit, reused across pixels to keep the inner loop allocation-free. */
const hit = { t: 0, x: 0, y: 0, z: 0, axis: 0, sign: 0 }
const ray = { ox: 0, oy: 0, oz: 0, dx: 0, dy: 0, dz: 0 }

/** View rays are parallel to -z, so a ray is fixed by its screen position (u, v). */
function aim(box: Box, u: number, v: number) {
  const [a, b, c] = box.basis
  ray.ox = u * a[0] + v * a[1] - box.x
  ray.oy = u * b[0] + v * b[1]
  ray.oz = u * c[0] + v * c[1]
  ray.dx = -a[2] || 1e-6
  ray.dy = -b[2] || 1e-6
  ray.dz = -c[2] || 1e-6
}

/** Slab test against a box centered at (cx, cy, cz). Updates `hit` when nearer. */
function slab(
  cx: number,
  cy: number,
  cz: number,
  hx: number,
  hy: number,
  hz: number,
  nearest: number
) {
  const ax = (cx - ray.ox) / ray.dx
  const bx = Math.abs(hx / ray.dx)
  const ay = (cy - ray.oy) / ray.dy
  const by = Math.abs(hy / ray.dy)
  const az = (cz - ray.oz) / ray.dz
  const bz = Math.abs(hz / ray.dz)
  let t = ax - bx
  let axis = 0
  if (ay - by > t) {
    t = ay - by
    axis = 1
  }
  if (az - bz > t) {
    t = az - bz
    axis = 2
  }
  if (t >= nearest || t >= Math.min(ax + bx, ay + by, az + bz)) return false
  hit.t = t
  hit.x = ray.ox + ray.dx * t
  hit.y = ray.oy + ray.dy * t
  hit.z = ray.oz + ray.dz * t
  hit.axis = axis
  hit.sign = (axis === 0 ? ray.dx : axis === 1 ? ray.dy : ray.dz) > 0 ? -1 : 1
  return true
}

function hitFrame(nearest: number) {
  const reach = FRAME_HALF - FRAME_BAR
  if (!slab(0, 0, 0, FRAME_HALF, FRAME_HALF, FRAME_HALF, nearest))
    return Infinity
  let best = nearest
  for (let i = 0; i < 4; i++) {
    const a = i & 1 ? reach : -reach
    const b = i & 2 ? reach : -reach
    if (slab(0, a, b, FRAME_HALF, FRAME_BAR, FRAME_BAR, best)) best = hit.t
    if (slab(a, 0, b, FRAME_BAR, FRAME_HALF, FRAME_BAR, best)) best = hit.t
    if (slab(a, b, 0, FRAME_BAR, FRAME_BAR, FRAME_HALF, best)) best = hit.t
  }
  return best < nearest ? best : Infinity
}

const dot = (a: Vec3, x: number, y: number, z: number) =>
  a[0] * x + a[1] * y + a[2] * z

/** Bends the face normal near box edges so the blocks read as rounded. */
function bevel(position: number, half: number) {
  const over = (Math.abs(position) - (half - 0.2)) / 0.2
  return over > 0 ? Math.sign(position) * over * over * 0.8 : 0
}

/** The request's marks: char stripes. */
const charred = (x: number, y: number, z: number) => {
  const stripe = (x + (y + z) * 0.35) * 2.2
  return Math.abs(stripe - Math.floor(stripe) - 0.5) < 0.13
}

/** The decoder's marks: a square outline inset on every face. */
function outlined(x: number, y: number, z: number, half: Vec3) {
  const a = Math.abs(x / half[0])
  const b = Math.abs(y / half[1])
  const c = Math.abs(z / half[2])
  // The largest is the face itself, so the middle one is the distance to its edge.
  const reach = a + b + c - Math.max(a, b, c) - Math.min(a, b, c)
  return reach > 0.5 && reach < 0.72
}

/** One texture per transport, so swapping it visibly changes the block. */
const TEXTURES: ReadonlyArray<(x: number, y: number, z: number) => boolean> = [
  (x) => Math.floor((x + 9) * 5) % 2 === 0,
  (_x, y, z) => Math.floor((y + z + 9) * 4) % 2 === 0,
  (x, y, z) => Math.floor(Math.hypot(x, y, z) * 11) % 2 === 0,
  (x, y, z) =>
    Math.floor((Math.abs(((x + 9) * 2.2) % 1) * 0.55 + y + z + 9) * 4.2) % 2 ===
    0,
  (x, y, z) =>
    (Math.floor((x + 9) * 3.4) +
      Math.floor((y + 9) * 3.4) +
      Math.floor((z + 9) * 3.4)) %
      2 ===
    0,
]

export function drawSkewer(cells: Cells, frame: SkewerFrame) {
  const { centerX, centerY, scale, spin, fill, dark } = frame
  const texture = TEXTURES[frame.pattern % TEXTURES.length]!
  const request = boxAt(-PIECE_X, REQUEST_HALF, spin)
  const slot = boxAt(0, SLOT_HALF, 1.36 - spin)
  const decode = boxAt(PIECE_X, DECODE_HALF, spin - 0.2)

  const reach = (SKEWER_SPAN / 2 + 0.4) * scale
  const left = Math.max(0, Math.floor(centerX - reach))
  const right = Math.min(cells.width, Math.ceil(centerX + reach))
  const top = Math.max(0, Math.floor(centerY - reach))
  const bottom = Math.min(cells.height, Math.ceil(centerY + reach))

  for (let py = top; py < bottom; py++) {
    const v = (centerY - py - 0.5) / scale
    for (let px = left; px < right; px++) {
      const u = (px + 0.5 - centerX) / scale
      // Distance from the stick on screen: skips the empty corners of the scene.
      if (Math.abs(v * AXIS[0] - u * AXIS[1]) > 1.35) continue

      const level = threshold(px, py)
      let nearest = Infinity
      let shade = -1
      let ember = 0
      let textured = false
      let owner: Box | undefined

      for (const piece of [request, decode]) {
        aim(piece, u, v)
        const [hx, hy, hz] = piece.half
        if (slab(0, 0, 0, hx, hy, hz, nearest)) {
          nearest = hit.t
          owner = piece
          const marked =
            piece === request
              ? charred(hit.x, hit.y, hit.z)
              : outlined(hit.x, hit.y, hit.z, piece.half)
          shade = marked ? 0.36 : 1
        }
      }

      aim(slot, u, v)
      if (
        level < fill &&
        slab(0, 0, 0, slot.half[0], slot.half[1], slot.half[2], nearest)
      ) {
        nearest = hit.t
        owner = slot
        textured = texture(hit.x, hit.y, hit.z)
        shade = 1
      }

      if (owner) {
        // `hit` holds the last accepted slab, which is the nearest one.
        const [a, b, c] = owner.basis
        const nx = hit.axis === 0 ? hit.sign : bevel(hit.x, owner.half[0])
        const ny = hit.axis === 1 ? hit.sign : bevel(hit.y, owner.half[1])
        const nz = hit.axis === 2 ? hit.sign : bevel(hit.z, owner.half[2])
        const length = Math.hypot(nx, ny, nz)
        const wx = (nx * a[0] + ny * b[0] + nz * c[0]) / length
        const wy = (nx * a[1] + ny * b[1] + nz * c[1]) / length
        const wz = (nx * a[2] + ny * b[2] + nz * c[2]) / length
        const marks = shade
        const lights = owner === decode ? DECODE_LIGHTS : LIGHTS
        shade = (0.1 + 0.95 * Math.max(0, dot(lights.key, wx, wy, wz))) * marks
        ember = textured
          ? 0.6 + shade * 0.5
          : Math.max(0, dot(lights.ember, wx, wy, wz)) * marks
      }

      let isFrame = false
      aim(slot, u, v)
      const frameHit = hitFrame(nearest)
      if (frameHit < nearest) {
        nearest = frameHit
        isFrame = true
      }

      // Stick: closest approach between the view ray and the axis.
      aim(slot, u, v)
      const across = ray.dy * ray.dy + ray.dz * ray.dz
      const t0 = -(ray.oy * ray.dy + ray.oz * ray.dz) / across
      const x = ray.ox + ray.dx * t0
      if (x > STICK_START && x < STICK_END) {
        const radius = STICK_RADIUS * Math.min(1, (STICK_END - x) / 0.55)
        const gap = Math.hypot(ray.oy + ray.dy * t0, ray.oz + ray.dz * t0)
        const t =
          t0 - Math.sqrt(Math.max(0, radius * radius - gap * gap) / across)
        if (gap < radius && t < nearest) {
          cells.data[py * cells.width + px] = level < 0.72 ? ACCENT : INK
          continue
        }
      }

      if (isFrame) {
        cells.data[py * cells.width + px] = INK
      } else if (owner) {
        if (ember > level) cells.data[py * cells.width + px] = ACCENT
        else if (dark ? shade > level : shade < level)
          cells.data[py * cells.width + px] = INK
      }
    }
  }
}

/** Heat rising from the bottom edge, solid at the last row so it meets the next section. */
export function drawEmbers(cells: Cells, rows: number, time: number) {
  const top = Math.max(0, cells.height - rows)
  for (let y = top; y < cells.height; y++) {
    const depth = (y - top + 1) / rows
    for (let x = 0; x < cells.width; x++) {
      const flame = flicker(x, y, time)
      const heat = depth * depth * 1.25 + (flame - 0.62) * 1.5 * (1 - depth)
      if (heat > threshold(x, y)) cells.data[y * cells.width + x] = ACCENT
    }
  }
}
