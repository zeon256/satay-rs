import * as stylex from "@stylexjs/stylex"
import { at, color } from "../styles/tokens.stylex"

// A pseudo-class value outranks a plain one, so the selected tab must be kept
// out of :hover. Otherwise its paper text lands on a paper background.
const HOVER = ':is(:hover:not([aria-selected="true"]))'
const SELECTED = ':is([aria-selected="true"])'

export const transport = stylex.create({
  intro: {
    alignItems: "end",
    display: "grid",
    gap: "1.5rem 4rem",
    gridTemplateColumns: {
      default: "minmax(0, 1fr)",
      [at.lg]: "minmax(0, 1fr) minmax(0, 1fr)",
    },
  },
  example: { marginBlockStart: { default: "2.5rem", [at.lg]: "4rem" } },
  // Each language keeps its own height, so a frame never outgrows its code.
  languages: { alignItems: "start" },
  // Sits on the frame below it, sharing one border.
  head: {
    backgroundColor: color.raised,
    borderColor: color.ink,
    borderStyle: "solid",
    borderWidth: 2,
    display: "grid",
    gridTemplateColumns: {
      default: "minmax(0, 1fr)",
      [at.lg]: "minmax(0, 1fr) minmax(0, 1fr)",
    },
    marginBlockEnd: -2,
  },
  base: {
    display: { default: "none", [at.lg]: "flex" },
    flexDirection: "column",
    lineHeight: 1.3,
    padding: "0.625rem 1.125rem",
  },
  // The gaps show the background, which draws the lines between tabs.
  tabs: {
    backgroundColor: color.ink,
    display: { default: "grid", [at.md]: "flex" },
    gap: 2,
    gridTemplateColumns: "auto auto",
    justifySelf: { default: "stretch", [at.md]: "start" },
    paddingInlineEnd: { default: 0, [at.md]: 2 },
    paddingInlineStart: { default: 0, [at.lg]: 2 },
  },
  // Labels stack from tablets up, so every tab fits half of the frame.
  tab: {
    alignItems: { default: "center", [at.md]: "start" },
    backgroundColor: {
      default: color.raised,
      [HOVER]: color.paper,
      [SELECTED]: color.ink,
    },
    borderStyle: "none",
    color: {
      default: color.ink,
      [SELECTED]: color.paper,
    },
    cursor: "pointer",
    display: "flex",
    flexDirection: { default: "row", [at.md]: "column" },
    flexWrap: { default: "wrap", [at.md]: "nowrap" },
    gap: { default: "0 0.375rem", [at.md]: 0 },
    gridColumn: { default: null, ":nth-child(odd):last-child": "1 / -1" },
    lineHeight: { default: null, [at.md]: 1.3 },
    outlineOffset: -5,
    paddingBlock: { default: "0.6875rem", [at.md]: "0.625rem" },
    paddingInline: { default: "0.75rem", [at.md]: "1.125rem" },
    textAlign: "start",
  },
  // Wide screens show the base in a pane of its own.
  baseTab: { display: { default: "flex", [at.lg]: "none" } },
  label: { fontWeight: 700 },
  panel: { display: { default: "block", ":is([hidden])": "none" } },
  // Stands in for the tab where there's no script.
  heading: { fontWeight: 700, marginBlock: "2rem 0.75rem" },
  baseHeading: { display: { default: "block", [at.lg]: "none" } },
})
