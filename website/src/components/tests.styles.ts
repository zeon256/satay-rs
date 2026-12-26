import * as stylex from "@stylexjs/stylex"
import { at, color } from "../styles/tokens.stylex"

export const tests = stylex.create({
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
  frame: {
    borderColor: color.onAccent,
    borderStyle: "solid",
    borderWidth: 2,
  },
  // The output has no background, so the section shows through the frame.
  dark: {
    backgroundColor: color.paper,
    color: color.ink,
    colorScheme: "dark",
  },
  bar: { paddingInlineStart: { default: "1rem", [at.md]: "1.5rem" } },
  cells: {
    display: "grid",
    gridTemplateColumns: {
      default: "minmax(0, 1fr)",
      [at.lg]: "minmax(0, 1fr) minmax(0, 1fr)",
    },
  },
  cell: {
    alignContent: "start",
    borderColor: color.line,
    borderInlineStartWidth: {
      default: 0,
      [at.lg]: { default: 0, ":nth-child(even)": 1 },
    },
    borderStyle: "solid",
    borderTopWidth: {
      default: 1,
      ":first-child": 0,
      [at.lg]: { default: 1, ":nth-child(-n + 2)": 0 },
    },
    borderWidth: 0,
    display: "grid",
    gap: "1.25rem",
    gridTemplateColumns: "minmax(0, 1fr)",
    paddingBlock: { default: "1.5rem", [at.md]: "2rem" },
  },
  intent: {
    alignItems: "center",
    display: "flex",
    gap: "1.5rem",
    paddingInline: { default: "1rem", [at.md]: "1.5rem" },
  },
  copy: { display: "grid", gap: "0.5rem" },
  // Lines up with the text above, on top of the padding each line has.
  pre: {
    paddingBlock: 0,
    paddingInlineStart: { default: "0.25rem", [at.md]: "0.375rem" },
  },
  output: { fontWeight: 600 },
})
