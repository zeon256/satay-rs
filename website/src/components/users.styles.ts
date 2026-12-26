import * as stylex from "@stylexjs/stylex"
import { at, color } from "../styles/tokens.stylex"

export const user = stylex.create({
  list: {
    display: "grid",
    gap: "1.5rem",
    gridTemplateColumns: "repeat(auto-fit, minmax(min(100%, 18rem), 1fr))",
    marginBlockStart: { default: "2.5rem", [at.lg]: "3.5rem" },
  },
  item: {
    borderColor: color.ink,
    borderStyle: "solid",
    borderWidth: 2,
    display: "flex",
    flexDirection: "column",
    gap: "0.75rem",
    isolation: "isolate",
    overflow: "hidden",
    paddingBlockEnd: { default: "1.5rem", [at.md]: "2rem" },
    paddingBlockStart: { default: "1.5rem", [at.md]: "2rem" },
    paddingInline: { default: "1.5rem", [at.md]: "2rem" },
    position: "relative",
  },
  // The text starts where the art has dissolved.
  withArt: { paddingBlockStart: "15rem" },
  // The empty slot on the skewer.
  open: {
    backgroundColor: { default: null, ":hover": color.raised },
    borderStyle: "dashed",
    borderWidth: 4,
  },
  // Centered, and cropped evenly when the card is narrower.
  art: {
    insetInline: "-100%",
    marginInline: "auto",
    maxWidth: "none",
    opacity: 0.65,
    position: "absolute",
    zIndex: -1,
  },
  logo: {
    imageRendering: "pixelated",
    insetBlockStart: 16,
  },
  plus: {
    fill: color.accent,
    height: 128,
    insetBlockStart: 56,
    width: 128,
  },
  // Makes the whole card the link's target.
  cover: {
    "::after": { content: "''", inset: 0, position: "absolute" },
  },
  links: {
    display: "flex",
    flexWrap: "wrap",
    gap: "0.25rem 1.25rem",
    paddingBlockStart: "0.5rem",
  },
  linksEnd: { marginBlockStart: "auto" },
})
