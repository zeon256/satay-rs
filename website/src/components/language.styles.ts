import * as stylex from "@stylexjs/stylex"
import { color } from "../styles/tokens.stylex"

// A label follows its radio. A tab is its own control.
const HOVER =
  ':is(input:hover:not(:checked) + *, [role="tab"]:hover:not([aria-selected="true"]))'
const SELECTED = ':is(input:checked + *, [aria-selected="true"])'
const FOCUS = ':is(input:focus-visible + *, [role="tab"]:focus-visible)'

export const language = stylex.create({
  // Sits on the frame below it, sharing one border.
  switch: {
    borderStyle: "none",
    display: "flex",
    marginBlockEnd: -2,
    minWidth: 0,
    position: "relative",
  },
  option: { display: "block", marginInlineEnd: -2, position: "relative" },
  radio: {
    appearance: "none",
    cursor: "pointer",
    inset: 0,
    outline: "none",
    position: "absolute",
  },
  label: {
    backgroundColor: {
      default: color.paper,
      [HOVER]: color.raised,
      [SELECTED]: color.ink,
    },
    borderColor: color.ink,
    borderStyle: "solid",
    borderWidth: 2,
    color: { default: color.ink, [SELECTED]: color.paper },
    display: "block",
    fontWeight: 650,
    lineHeight: 1,
    outline: {
      default: "none",
      [FOCUS]: `3px solid ${color.accentText}`,
    },
    paddingBlock: "0.75rem",
    paddingInline: "1rem",
    pointerEvents: "none",
    position: "relative",
    zIndex: { default: 0, [FOCUS]: 1 },
  },
  labelOnAccent: {
    backgroundColor: {
      default: "transparent",
      [HOVER]: color.line,
      [SELECTED]: color.onAccent,
    },
    borderColor: color.onAccent,
    color: { default: color.onAccent, [SELECTED]: color.paper },
  },
  stack: {
    display: "grid",
    gap: "1.5rem",
    gridTemplateColumns: "minmax(0, 1fr)",
  },
  textStack: { display: "grid", gridTemplateColumns: "minmax(0, 1fr)" },
  // A grid, so the frame inside grows to the tallest language.
  panel: { display: "grid", gridTemplateColumns: "minmax(0, 1fr)" },
  sample: {
    display: "grid",
    gridTemplateColumns: "minmax(0, 1fr)",
    gridTemplateRows: "auto minmax(0, 1fr)",
    minWidth: 0,
  },
})
