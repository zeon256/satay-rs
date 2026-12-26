import * as stylex from "@stylexjs/stylex"
import { at } from "../styles/tokens.stylex"

export const types = stylex.create({
  intro: {
    alignItems: "end",
    display: "grid",
    gap: "1.5rem 4rem",
    gridTemplateColumns: {
      default: "minmax(0, 1fr)",
      [at.lg]: "minmax(0, 1fr) minmax(0, 1fr)",
    },
  },
  example: {
    display: "grid",
    gap: { default: "2rem", [at.lg]: "1.5rem" },
    gridTemplateColumns: {
      default: "minmax(0, 1fr)",
      [at.lg]: "minmax(0, 5fr) minmax(0, 7fr)",
    },
    marginBlockStart: { default: "2.5rem", [at.lg]: "4rem" },
  },
  spec: {
    display: "grid",
    gridTemplateColumns: "minmax(0, 1fr)",
    gridTemplateRows: "auto minmax(0, 1fr)",
  },
  // As tall as the language switch, so both frames start on one line.
  label: {
    borderColor: "transparent",
    borderStyle: "solid",
    borderWidth: 2,
    fontWeight: 650,
    lineHeight: 1,
    marginBlockEnd: -2,
    paddingBlock: "0.75rem",
  },
  note: { marginBlock: { default: "1rem 3.5rem", [at.lg]: "1rem 5rem" } },
})
