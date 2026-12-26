const root = document.documentElement
const radios = document.querySelectorAll<HTMLInputElement>(
  "[data-lang-switch] input"
)

/** Every switch on the page shows the same choice. */
function sync() {
  for (const radio of radios) radio.checked = radio.value === root.dataset.lang
}

for (const radio of radios) {
  radio.addEventListener("change", () => {
    root.dataset.lang = radio.value
    sync()
    try {
      localStorage.setItem("lang", radio.value)
    } catch {
      // Private windows can refuse storage; the choice then lasts for this page.
    }
  })
}

sync()
