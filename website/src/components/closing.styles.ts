import * as stylex from "@stylexjs/stylex"
import { at } from "../styles/tokens.stylex"

/** The accent section every page ends on: a heading over two columns, the first for installing. */
export const closing = stylex.create({
  columns: {
    display: "grid",
    gap: "3.5rem 4rem",
    gridTemplateColumns: {
      default: "minmax(0, 1fr)",
      [at.lg]: "minmax(0, 5fr) minmax(0, 7fr)",
    },
    marginBlockStart: { default: "2.5rem", [at.lg]: "3.5rem" },
  },
  column: {
    alignItems: "flex-start",
    display: "flex",
    flexDirection: "column",
    gap: "1.25rem",
    minWidth: 0,
  },
  // The usual accent underline would disappear into the background.
  link: { textDecorationColor: "currentColor" },
})
