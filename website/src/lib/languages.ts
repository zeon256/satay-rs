/**
 * Languages Satay generates. The first is the default. Every sample on the site
 * is a `PerLanguage`, so adding one here makes `pnpm check` list what's missing.
 */
export const languages = [
  { id: "rust", label: "Rust" },
  { id: "typescript", label: "TypeScript" },
] as const

export type Language = (typeof languages)[number]["id"]
export type PerLanguage<T> = Readonly<Record<Language, T>>

/**
 * Children of a `data-lang-stack` share one grid cell, so switching language
 * never moves the page. `data-lang` is set by script: without it, every language
 * stays visible.
 */
export const languageCss = [
  ":root[data-lang] [data-lang-stack]>*{grid-area:1/1}",
  ...languages.map(
    ({ id }) =>
      `:root[data-lang="${id}"] [data-lang-is]:not([data-lang-is="${id}"]){visibility:hidden}`
  ),
].join("")
