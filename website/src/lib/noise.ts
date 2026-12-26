/** A fixed pseudo-random number in [0, 1) for each integer. */
export function hash(i: number) {
  const wave = Math.sin(i * 127.1 + 311.7) * 43758.5453
  return wave - Math.floor(wave)
}

const LATTICE = 64
const lattice = Float32Array.from({ length: LATTICE * LATTICE }, (_, i) =>
  hash(i)
)

/** Smooth value noise in [0, 1). */
export function noise(x: number, y: number) {
  const xi = Math.floor(x)
  const yi = Math.floor(y)
  const fx = x - xi
  const fy = y - yi
  const sx = fx * fx * (3 - 2 * fx)
  const sy = fy * fy * (3 - 2 * fy)
  const x0 = xi & (LATTICE - 1)
  const x1 = (xi + 1) & (LATTICE - 1)
  const y0 = (yi & (LATTICE - 1)) * LATTICE
  const y1 = ((yi + 1) & (LATTICE - 1)) * LATTICE
  const upper = lattice[y0 + x0]! + (lattice[y0 + x1]! - lattice[y0 + x0]!) * sx
  const lower = lattice[y1 + x0]! + (lattice[y1 + x1]! - lattice[y1 + x0]!) * sx
  return upper + (lower - upper) * sy
}

/** Rising heat in [0, 1). The hero's embers and the footer's sky share it, and its pace. */
export function flicker(x: number, y: number, time: number) {
  return (
    noise(x * 0.055, y * 0.07 + time * 0.9) * 0.65 +
    noise(x * 0.17, y * 0.2 + time * 2.1) * 0.35
  )
}
