import { type FigureName, figurePaths } from "../lib/figures"
import { FRAME_MS } from "./cell-canvas"

const figures = [
  ...document.querySelectorAll<SVGSVGElement>("[data-figure]"),
].map((svg) => {
  const [ink, accent] = svg.querySelectorAll("path")
  return {
    svg,
    name: svg.dataset["figure"] as FigureName,
    ink: ink!,
    accent: accent!,
    time: 0,
  }
})
const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)")
const inView = new Set<Element>()

let frame = 0
let last = 0

function tick(now: number) {
  frame = requestAnimationFrame(tick)
  const elapsed = now - last
  if (elapsed < FRAME_MS) return
  last = now
  // The first frame after a stop resumes where the last one left off.
  const seconds = Math.min(elapsed, 100) / 1000
  for (const figure of figures) {
    if (!inView.has(figure.svg)) continue
    figure.time += seconds
    const { ink, accent } = figurePaths(figure.name, figure.time)
    figure.ink.setAttribute("d", ink)
    figure.accent.setAttribute("d", accent)
  }
}

const views = new IntersectionObserver((entries) => {
  for (const { target, isIntersecting } of entries) {
    if (isIntersecting) inView.add(target)
    else inView.delete(target)
  }
  cancelAnimationFrame(frame)
  if (inView.size > 0 && !reducedMotion.matches)
    frame = requestAnimationFrame(tick)
})
for (const { svg } of figures) views.observe(svg)
