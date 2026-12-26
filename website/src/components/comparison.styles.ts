import * as stylex from "@stylexjs/stylex"
import { at, color } from "../styles/tokens.stylex"

export const comparison = stylex.create({
  body: {
    backgroundColor: color.raised,
    borderColor: color.ink,
    borderStyle: "solid",
    borderWidth: 2,
    display: "grid",
    gridTemplateColumns: "minmax(0, 1fr)",
  },
  // Both panes use these rows, so lines stay level even where one side wraps.
  split: {
    gridTemplateColumns: {
      default: "minmax(0, 1fr)",
      [at.lg]: "minmax(0, 1fr) minmax(0, 1fr)",
    },
    gridTemplateRows: {
      default: null,
      [at.lg]: "repeat(var(--rows), auto)",
    },
  },
  // The base has a pane of its own on wide screens.
  foldedOnly: { display: { default: "grid", [at.lg]: "none" } },
  pane: {
    gridRow: { default: null, [at.lg]: "1 / -1" },
    gridTemplateRows: { default: null, [at.lg]: "subgrid" },
    minWidth: 0,
  },
  beside: { display: { default: "none", [at.lg]: "grid" } },
  frame: {
    borderInlineStartColor: color.ink,
    borderInlineStartStyle: "solid",
    borderInlineStartWidth: { default: 0, [at.lg]: 2 },
    display: { default: "block", [at.lg]: "grid" },
    position: "relative",
  },
  pre: {
    gridRow: { default: null, [at.lg]: "1 / -1" },
    gridTemplateRows: { default: null, [at.lg]: "subgrid" },
  },
  folded: { display: { default: "block", [at.lg]: "none" } },
  code: { display: "contents" },
  // The first two lines run beside the copy button.
  line: {
    paddingInlineEnd: { default: "0.75rem", ":nth-child(-n + 2)": "2.75rem" },
  },
  changed: {
    backgroundColor: `color-mix(in srgb, ${color.ink} 8%, transparent)`,
  },
  added: { boxShadow: `inset 4px 0 ${color.accent}` },
  // The checkerboard matches the 4px cells of the site's dithering.
  gap: {
    backgroundImage: `repeating-conic-gradient(${color.line} 0 25%, transparent 0 50%)`,
    backgroundSize: "8px 8px",
    display: "block",
    opacity: 0.6,
  },
  copy: {
    display: "grid",
    height: "2.75rem",
    insetBlockStart: 0,
    insetInlineEnd: 0,
    position: "absolute",
  },
  summary: { marginBlockStart: "1rem" },
})
