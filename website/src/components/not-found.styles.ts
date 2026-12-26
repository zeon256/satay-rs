import * as stylex from "@stylexjs/stylex"
import { at } from "../styles/tokens.stylex"

export const notFound = stylex.create({
  layout: {
    alignItems: "center",
    display: "grid",
    gap: "3rem 4rem",
    gridTemplateColumns: {
      default: "minmax(0, 1fr)",
      [at.lg]: "minmax(0, 7fr) minmax(0, 6fr)",
    },
  },
  copy: {
    alignItems: "flex-start",
    display: "flex",
    flexDirection: "column",
    gap: "1.5rem",
  },
})
