// @ts-check
import sitemap from "@astrojs/sitemap"
import arborium from "@infiniteunion/astro-arborium"
import stylex from "@stylexjs/unplugin/vite"
import { defineConfig, fontProviders } from "astro/config"

const browsers = ["chrome123", "edge123", "firefox120", "safari17.5"]

/**
 * @param {string} name
 * @param {`--${string}`} cssVariable
 * @param {string} file
 * @param {string} weight
 * @param {string[]} fallbacks
 */
const variableFont = (name, cssVariable, file, weight, fallbacks) => ({
  name,
  cssVariable,
  provider: fontProviders.local(),
  fallbacks,
  options: {
    /** @type {[{ src: [string], weight: string, style: "normal" }]} */
    variants: [{ src: [file], weight, style: "normal" }],
  },
})

/**
 * Iosevka has no variable build, so each weight the site uses is its own file.
 *
 * @param {string} weight
 * @returns {{ src: [string], weight: string, style: "normal" }}
 */
const iosevka = (weight) => ({
  src: [`@fontsource/iosevka/files/iosevka-latin-${weight}-normal.woff2`],
  weight,
  style: "normal",
})

export default defineConfig({
  site: process.env.SITE_URL ?? "https://satay.inve.rs",
  prefetch: true,
  // Collapse whitespace the way HTML does, so text can wrap before an inline tag.
  compressHTML: true,
  // Code themes come from src/styles/syntax.css so they follow the site palette.
  integrations: [arborium({ theme: false }), sitemap()],
  fonts: [
    variableFont(
      "Sofia Sans Extra Condensed",
      "--font-display",
      "@fontsource-variable/sofia-sans-extra-condensed/files/sofia-sans-extra-condensed-latin-wght-normal.woff2",
      "1 1000",
      ["Arial Narrow", "sans-serif"]
    ),
    variableFont(
      "Sofia Sans",
      "--font-sans",
      "@fontsource-variable/sofia-sans/files/sofia-sans-latin-wght-normal.woff2",
      "1 1000",
      ["system-ui", "sans-serif"]
    ),
    {
      name: "Iosevka",
      cssVariable: "--font-mono",
      provider: fontProviders.local(),
      fallbacks: ["ui-monospace", "monospace"],
      options: { variants: [iosevka("400"), iosevka("500"), iosevka("600")] },
    },
  ],
  build: { inlineStylesheets: "never" },
  vite: {
    // light-dark() must survive the build: inverted sections rely on it.
    build: { cssTarget: browsers },
    plugins: [stylex()],
    // Arborium finds its grammars relative to its own package, so don't bundle it.
    ssr: { external: ["@infiniteunion/astro-arborium"] },
  },
})
