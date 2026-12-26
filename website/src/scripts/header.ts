const bar = document.querySelector<HTMLElement>("[data-header]")!
const title = bar.querySelector<HTMLElement>("[data-header-title]")!
const brand = title.textContent
const sections = [...document.querySelectorAll<HTMLElement>("main > section")]
const reducedMotion = matchMedia("(prefers-reduced-motion: reduce)")
const below = new Set<Element>()
let current = 0

/** Gives the bar the background of the section under it. Past the last one is the footer, which is dark. */
function showTone(index: number) {
  const section = sections[index]
  bar.dataset["tone"] = section
    ? (section.dataset["tone"] ?? "paper")
    : "invert"
}

/** Shows the title of the section under the bar. One that opens a page has an h1 and shows the name. */
function showTitle(index: number) {
  const heading = sections[index]?.querySelector("h2")?.textContent.trim()
  const next = heading ?? brand
  const from = index > current ? "0.75rem" : "-0.75rem"
  current = index
  if (next === title.textContent) return
  title.textContent = next
  title.toggleAttribute("data-section", heading !== undefined)
  if (reducedMotion.matches) return
  title.animate(
    { opacity: [0, 1], translate: [`0 ${from}`, "0 0"] },
    { duration: 160, easing: "ease-out" }
  )
}

// The margin leaves out what the bar covers, so the first section still
// intersecting is the one the bar's lower edge is in.
const observer = new IntersectionObserver(
  (entries) => {
    for (const { target, isIntersecting } of entries) {
      if (isIntersecting) below.add(target)
      else below.delete(target)
    }
    const found = sections.findIndex((section) => below.has(section))
    const index = found < 0 ? sections.length : found
    showTone(index)
    showTitle(index)
  },
  { rootMargin: `-${bar.offsetHeight}px 0px 0px` }
)
for (const section of sections) observer.observe(section)

const menu = document.querySelector<HTMLDetailsElement>("[data-menu]")
menu?.addEventListener("click", (event) => {
  if (event.target instanceof HTMLAnchorElement) menu.open = false
})
document.addEventListener("keydown", (event) => {
  if (event.key !== "Escape" || !menu?.open) return
  menu.open = false
  menu.querySelector("summary")?.focus()
})
