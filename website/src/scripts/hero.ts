import { CELL } from "../lib/dither"
import { drawEmbers, drawSkewer, SKEWER_SPAN } from "../lib/skewer"
import { cellCanvas, FILL_MS, FRAME_MS } from "./cell-canvas"
const SPIN_PER_SECOND = 0.4
const HOLD_MS = 2600
const EMPTY_MS = 500
/** Cells between the embers and the content above them. */
const EMBER_GAP = 2

const root = document.querySelector<HTMLElement>("[data-hero]")!
const surface = cellCanvas(root.querySelector("canvas")!)
const { cells } = surface
const content = [...root.querySelector("[data-hero-content]")!.children]
const stage = root.querySelector<HTMLElement>("[data-hero-stage]")!
const slotTag = root.querySelector<HTMLElement>("[data-hero-slot]")!
const options = [
  ...root.querySelectorAll<HTMLInputElement>('input[name="slot"]'),
]
const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)")

let shown = 0
let fill = reducedMotion.matches ? 1 : 0
let phase: "filling" | "holding" | "emptying" | "empty" = reducedMotion.matches
  ? "holding"
  : "filling"
let phaseMs = 0
let spin = 0.6
let push = 0
let emberTime = 0
let emberRows = 0
let cycling = true
let visible = true
let last = 0

function draw() {
  const rootBox = root.getBoundingClientRect()
  const stageBox = stage.getBoundingClientRect()
  // The canvas hangs from the bottom edge, so its first row can start above the section.
  const top = rootBox.bottom - cells.height * CELL
  cells.data.fill(0)
  drawEmbers(cells, emberRows, emberTime)
  drawSkewer(cells, {
    centerX: (stageBox.left - rootBox.left + stageBox.width / 2) / CELL,
    centerY: (stageBox.top - top + stageBox.height / 2) / CELL,
    scale: stageBox.width / CELL / SKEWER_SPAN,
    spin,
    fill,
    pattern: shown,
    dark: false,
  })
  surface.paint()
}

function fit() {
  surface.resize(root.clientWidth, root.clientHeight)
  const bottoms = content.map((item) => item.getBoundingClientRect().bottom)
  const room = root.getBoundingClientRect().bottom - Math.max(...bottoms)
  emberRows = Math.floor(room / CELL) - EMBER_GAP
  draw()
}

function show(index: number) {
  shown = index
  const option = options[index]!
  option.checked = true
  slotTag.textContent = option.dataset["label"]!
}

function enter(next: typeof phase) {
  phase = next
  phaseMs = 0
  slotTag.toggleAttribute("data-empty", next === "emptying" || next === "empty")
}

function advance(ms: number) {
  phaseMs += ms
  const progress = Math.min(1, phaseMs / FILL_MS)
  if (phase === "filling") {
    fill = progress
    if (progress === 1) enter("holding")
  } else if (phase === "holding") {
    if (cycling && phaseMs > HOLD_MS) enter("emptying")
  } else if (phase === "emptying") {
    fill = 1 - progress
    if (progress === 1) enter("empty")
  } else if (phaseMs > EMPTY_MS) {
    show((shown + 1) % options.length)
    enter("filling")
  }
}

function tick(now: number) {
  requestAnimationFrame(tick)
  const elapsed = now - last
  if (elapsed < FRAME_MS || !visible) return
  last = now
  // A tab that was in the background resumes where it left off.
  const ms = Math.min(elapsed, 100)
  spin += (SPIN_PER_SECOND * ms) / 1000 + push
  emberTime += ms / 1000
  push *= 0.9
  advance(ms)
  draw()
}

for (const [index, option] of options.entries()) {
  // `change` would miss a click on the option already showing, which has to stop
  // the cycle too. Arrow keys also arrive here as clicks.
  option.addEventListener("click", () => {
    cycling = false
    // A new block fills from nothing at once. The one showing keeps what it has.
    if (index !== shown) fill = reducedMotion.matches ? 1 : 0
    show(index)
    enter("filling")
    phaseMs = fill * FILL_MS
    draw()
  })
}

stage.addEventListener("pointerdown", (event) => {
  stage.setPointerCapture(event.pointerId)
})
stage.addEventListener("pointermove", (event) => {
  if (!stage.hasPointerCapture(event.pointerId)) return
  const turn = (event.movementX - event.movementY) * 0.008
  if (reducedMotion.matches) {
    spin += turn
    draw()
  } else {
    push = turn
  }
})

const sizes = new ResizeObserver(fit)
// The content can reflow without changing the height of the hero.
for (const element of [root, ...content]) sizes.observe(element)

new IntersectionObserver(([entry]) => {
  visible = entry!.isIntersecting
}).observe(root)

surface.readColors()
fit()
if (!reducedMotion.matches) requestAnimationFrame(tick)
