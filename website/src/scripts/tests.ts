const page = document.documentElement
const runs = document.querySelectorAll<HTMLElement>("[data-test-run]")

const views = new IntersectionObserver(
  (entries) => {
    for (const { target, isIntersecting } of entries) {
      if (!isIntersecting) continue
      ;(target as HTMLElement).dataset["run"] = "playing"
      views.unobserve(target)
    }
  },
  { threshold: 0.6 }
)

/** Each language plays once, the first time its output can be seen. */
function watch() {
  views.disconnect()
  for (const run of runs) {
    const { run: state, langIs } = run.dataset
    if (state === "waiting" && langIs === page.dataset["lang"])
      views.observe(run)
  }
}

for (const run of runs) run.dataset["run"] = "waiting"
watch()
new MutationObserver(watch).observe(page, { attributeFilter: ["data-lang"] })
