/**
 * Automatic-activation tabs. Markup supplies the roles, ids and first selection.
 * Styles may hide a tab at some widths.
 */
for (const list of document.querySelectorAll<HTMLElement>('[role="tablist"]')) {
  const tabs = [...list.querySelectorAll<HTMLButtonElement>('[role="tab"]')]
  const shownTabs = () => tabs.filter((tab) => tab.checkVisibility())

  const select = (tab: HTMLButtonElement) => {
    for (const other of tabs) {
      const selected = other === tab
      other.setAttribute("aria-selected", String(selected))
      other.tabIndex = selected ? 0 : -1
      document.getElementById(other.getAttribute("aria-controls")!)!.hidden =
        !selected
    }
  }

  list.addEventListener("click", (event) => {
    const tab = (event.target as Element).closest<HTMLButtonElement>(
      '[role="tab"]'
    )
    if (tab) select(tab)
  })

  // Resizing can hide the selected tab.
  new ResizeObserver(() => {
    const shown = shownTabs()
    if (shown[0] && !shown.some((tab) => tab.ariaSelected === "true"))
      select(shown[0])
  }).observe(list)

  list.addEventListener("keydown", (event) => {
    const shown = shownTabs()
    const index = shown.indexOf(document.activeElement as HTMLButtonElement)
    const target = {
      ArrowRight: index + 1,
      ArrowDown: index + 1,
      ArrowLeft: index - 1,
      ArrowUp: index - 1,
      Home: 0,
      End: shown.length - 1,
    }[event.key]
    if (index < 0 || target === undefined) return
    event.preventDefault()
    const tab = shown[(target + shown.length) % shown.length]!
    select(tab)
    tab.focus()
  })
}
