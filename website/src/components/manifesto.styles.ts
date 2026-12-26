import * as stylex from "@stylexjs/stylex"
import { at, color } from "../styles/tokens.stylex"

export const manifesto = stylex.create({
  title: {
    fontSize: "clamp(4rem, 13.5vw, 13rem)",
    lineHeight: 0.84,
    maxWidth: "9em",
  },
  opening: {
    display: "grid",
    gap: "1.5rem 3rem",
    gridTemplateColumns: {
      default: "minmax(0, 1fr)",
      [at.lg]: "repeat(3, minmax(0, 1fr))",
    },
    marginBlockStart: { default: "2.5rem", [at.lg]: "5rem" },
    paddingBlockEnd: "4rem",
  },
  tenet: {
    alignItems: "center",
    borderTopColor: color.line,
    borderTopStyle: "solid",
    borderTopWidth: { default: 1, ":first-child": 0 },
    display: "grid",
    gap: "2rem 4rem",
    gridTemplateColumns: {
      default: "minmax(0, 1fr)",
      [at.md]: "minmax(0, 4fr) minmax(0, 9fr)",
    },
    paddingBlockEnd: { default: "3rem", [at.lg]: "5rem" },
    paddingBlockStart: {
      default: "3rem",
      ":first-child": 0,
      [at.lg]: { default: "5rem", ":first-child": 0 },
    },
  },
  // Whole multiples of the 32-cell grid keep the pixels square.
  figure: {
    height: { default: 128, [at.lg]: 256 },
    width: { default: 128, [at.lg]: 256 },
  },
  figureAccent: { fill: color.accent },
  copy: {
    alignItems: "flex-start",
    display: "flex",
    flexDirection: "column",
    gap: "1.5rem",
    minWidth: 0,
  },
  reading: { display: "grid", gap: "1.25rem" },
})
