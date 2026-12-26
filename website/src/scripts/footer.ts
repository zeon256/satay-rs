import { CELL } from "../lib/dither"
import { createSkyline, drawSkyline, type Skyline } from "../lib/skyline"
import { cellCanvas, FILL_MS, FRAME_MS } from "./cell-canvas"

const root = document.querySelector<HTMLElement>("[data-footer]")!
const city = root.querySelector<HTMLElement>("[data-city]")!
const surface = cellCanvas(root.querySelector("canvas")!)
/** The logo and every block of text. The stars keep clear of them. */
const content = [...root.querySelectorAll("svg, p, nav")]
const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)")

let skyline: Skyline
let built = reducedMotion.matches ? 1 : 0
let time = 0
let visible = false
let cityVisible = false
let frame = 0
let last = 0

function draw() {
  surface.cells.data.fill(0)
  drawSkyline(surface.cells, skyline, built, time)
  surface.paint()
}

function tick(now: number) {
  frame = requestAnimationFrame(tick)
  const elapsed = now - last
  if (elapsed < FRAME_MS) return
  last = now
  // The first frame after a stop resumes where the last one left off.
  const ms = Math.min(elapsed, 100)
  if (cityVisible) built = Math.min(1, built + ms / FILL_MS)
  time += ms / 1000
  draw()
}

surface.readColors()

const sizes = new ResizeObserver(() => {
  surface.resize(root.clientWidth, root.clientHeight)
  const { width, height } = surface.cells
  const rootBox = root.getBoundingClientRect()
  // The canvas hangs from the bottom edge, so its first row can start above the footer.
  const top = rootBox.bottom - height * CELL
  const avoid = content.map((element) => {
    const box = element.getBoundingClientRect()
    return {
      left: (box.left - rootBox.left) / CELL,
      top: (box.top - top) / CELL,
      right: (box.right - rootBox.left) / CELL,
      bottom: (box.bottom - top) / CELL,
    }
  })
  skyline = createSkyline(width, height, avoid)
  draw()
})
// Text can reflow without changing the footer's own size.
for (const element of [root, ...content]) sizes.observe(element)

const views = new IntersectionObserver((entries) => {
  for (const { target, isIntersecting } of entries) {
    if (target === root) visible = isIntersecting
    else cityVisible = isIntersecting
  }
  // The footer is off screen most of the time, so the loop only runs in view.
  cancelAnimationFrame(frame)
  if (visible && !reducedMotion.matches) frame = requestAnimationFrame(tick)
})
views.observe(root)
views.observe(city)
