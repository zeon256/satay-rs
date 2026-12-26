import * as stylex from "@stylexjs/stylex"

/**
 * The page is always light. Every color is still a light-dark() pair, so a
 * section flips its whole palette by changing `color-scheme`. See the `invert`
 * tone in Section.astro.
 */
export const color = stylex.defineVars({
  paper: "light-dark(#e9f0dc, #0b2a1e)",
  raised: "light-dark(#f6f9ee, #103527)",
  ink: "light-dark(#0f3b2a, #e4efcb)",
  muted: "light-dark(#41634f, #a3bd9e)",
  line: "light-dark(#0f3b2a3d, #e4efcb33)",
  accent: "light-dark(#e9a20b, #f7b71d)",
  accentText: "light-dark(#875000, #f7b71d)",
  accentWash: "light-dark(#e9a20b38, #f7b71d24)",
  onAccent: "#0b2a1e",
})

export const font = stylex.defineVars({
  display: "var(--font-display)",
  sans: "var(--font-sans)",
  mono: "var(--font-mono)",
})

export const space = stylex.defineVars({
  gutter: "clamp(1.25rem, 4.5vw, 4.5rem)",
  section: "clamp(4.5rem, 9vw, 8.5rem)",
  measure: "38rem",
  page: "82rem",
})

/** `md` and `lg` overlap. A property that needs both must pair `mdOnly` with `lg`. */
export const at = stylex.defineConsts({
  md: "@media (min-width: 48rem)",
  mdOnly: "@media (min-width: 48rem) and (max-width: 67.99rem)",
  lg: "@media (min-width: 68rem)",
  still: "@media (prefers-reduced-motion: reduce)",
})
