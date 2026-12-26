import * as stylex from "@stylexjs/stylex"
import { at, color, font, space } from "../styles/tokens.stylex"

export const header = stylex.create({
  // The script sets `data-tone` to the tone of the section under the bar.
  bar: {
    backgroundColor: {
      default: color.paper,
      ':is([data-tone="accent"])': color.accent,
      // Until the script runs, so a page that opens on the accent never flashes.
      ':is(:not([data-tone]):has(~ main > [data-tone="accent"]:first-child))':
        color.accent,
    },
    borderBottomColor: color.line,
    borderBottomStyle: "solid",
    borderBottomWidth: 1,
    color: {
      default: color.ink,
      ':is([data-tone="accent"])': color.onAccent,
    },
    colorScheme: { default: "light", ':is([data-tone="invert"])': "dark" },
    position: "sticky",
    top: 0,
    transitionDuration: "160ms",
    transitionProperty: "background-color, border-color, color",
    transitionTimingFunction: "steps(3)",
    zIndex: 10,
  },
  inner: {
    alignItems: "center",
    display: "flex",
    gap: "1.75rem",
    height: "4rem",
    marginInline: "auto",
    maxWidth: `calc(${space.page} + 2 * ${space.gutter})`,
    paddingInline: space.gutter,
  },
  brand: {
    alignItems: "center",
    display: "flex",
    fontFamily: font.display,
    fontWeight: 800,
    gap: "0.625rem",
    lineHeight: 1,
    marginInlineEnd: "auto",
    minWidth: 0,
    textDecoration: "none",
  },
  mark: { flexShrink: 0, height: 25, width: 25 },
  title: {
    // Section titles are longer than the name, so they shrink on small screens.
    fontSize: {
      default: "1.9rem",
      ":is([data-section])": "clamp(1.25rem, 5vw, 1.9rem)",
    },
    textWrap: "balance",
  },
  nav: {
    display: { default: "none", [at.lg]: "flex" },
    flexShrink: 0,
    // Tighter where the longest section title would otherwise wrap.
    gap: "clamp(1.125rem, 4.2vw - 1.75rem, 1.75rem)",
  },
  link: {
    fontWeight: 550,
    paddingBlock: "0.5rem",
    textDecorationColor: {
      default: color.accent,
      ':is([data-tone="accent"] *)': color.onAccent,
    },
    textDecorationLine: {
      default: "none",
      ":hover": "underline",
      ':is([aria-current="page"])': "underline",
    },
    textDecorationThickness: "3px",
    textUnderlineOffset: "0.4em",
  },
  repo: { display: { default: "none", [at.lg]: "block" }, flexShrink: 0 },
  menu: { display: { default: "block", [at.lg]: "none" }, flexShrink: 0 },
  summary: {
    cursor: "pointer",
    fontWeight: 650,
    listStyle: "none",
    paddingBlock: "0.625rem",
    "::-webkit-details-marker": { display: "none" },
  },
  sheet: {
    backgroundColor: {
      default: color.paper,
      ':is([data-tone="accent"] *)': color.accent,
    },
    borderBottomColor: color.ink,
    borderBottomStyle: "solid",
    borderBottomWidth: 4,
    display: "grid",
    insetInline: 0,
    paddingBlock: "1rem 1.5rem",
    paddingInline: space.gutter,
    position: "absolute",
    top: "4rem",
  },
  sheetLink: {
    fontFamily: font.display,
    fontSize: "2.25rem",
    fontWeight: 750,
    lineHeight: 1,
    paddingBlock: "0.625rem",
    textDecoration: "none",
  },
})
