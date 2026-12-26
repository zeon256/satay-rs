import * as stylex from "@stylexjs/stylex"
import { at, font } from "../styles/tokens.stylex"

export const installTabs = stylex.create({
  root: { width: "100%" },
  tab: { cursor: "pointer", marginInlineEnd: -2, pointerEvents: "auto" },
  // Panels share one cell, so the page keeps its height between tabs.
  panels: {
    display: "grid",
    gap: "1.5rem",
    gridTemplateColumns: "minmax(0, 1fr)",
  },
  panel: {
    alignContent: "start",
    display: "grid",
    gap: "1.25rem",
    gridArea: "1 / 1",
    gridTemplateColumns: "minmax(0, 1fr)",
    visibility: { default: null, ":is([hidden])": "hidden" },
  },
  link: { alignItems: "center", display: "flex", gap: "0.625rem" },
  // As tall as a CodeBlock's line, so nothing moves between tabs.
  download: {
    lineHeight: "calc(0.9375rem * 1.7)",
    padding: "1rem",
  },
  // The tabs and what they show on one line. On a narrow screen it wraps back
  // to a frame under the tabs.
  row: { display: "flex", flexWrap: "wrap" },
  rowPanels: {
    flexGrow: { default: 1, [at.md]: 0 },
    gap: 0,
    marginBlockEnd: -2,
    width: "auto",
  },
  rowPanel: {
    alignItems: "center",
    display: "flex",
    gap: 0,
    justifyContent: "space-between",
    minHeight: "2.5rem",
    paddingInlineStart: "1rem",
  },
  command: {
    fontFamily: font.mono,
    fontSize: "1rem",
    overflowX: "auto",
  },
})
