import * as stylex from "@stylexjs/stylex"
import { at, color, font, space } from "../styles/tokens.stylex"

export const footer = stylex.create({
  root: {
    backgroundColor: color.paper,
    color: color.ink,
    colorScheme: "dark",
    isolation: "isolate",
    overflow: "clip",
    position: "relative",
  },
  inner: {
    alignItems: "center",
    display: "grid",
    gap: "3rem 4rem",
    gridTemplateColumns: {
      default: "minmax(0, 1fr)",
      [at.md]: "minmax(0, 5fr) minmax(0, 8fr)",
    },
    marginInline: "auto",
    maxWidth: `calc(${space.page} + 2 * ${space.gutter})`,
    paddingBlock: { default: "4rem", [at.lg]: "6rem" },
    paddingInline: space.gutter,
  },
  // Whole multiples of the 25-cell grid keep the pixels square.
  mark: {
    color: color.accent,
    height: { default: 200, [at.lg]: 300 },
    width: { default: 200, [at.lg]: 300 },
  },
  // Stars avoid each line's box, so the boxes are only as wide as the text.
  copy: { display: "grid", gap: "1.25rem", justifyItems: "start" },
  word: { fontSize: "clamp(3rem, 6vw, 5rem)" },
  pronunciation: {
    color: color.muted,
    fontFamily: font.sans,
    fontSize: "0.35em",
    fontWeight: 400,
  },
  links: {
    display: "flex",
    flexWrap: "wrap",
    gap: "0.5rem 1.5rem",
    marginBlockStart: "0.75rem",
  },
  // Makes room for the city at the bottom of the canvas, light beams included.
  city: {
    height: 320,
    marginBlockStart: { default: "-2rem", [at.lg]: "-4rem" },
  },
  canvas: {
    // The painter reads its two colors back from these properties.
    borderColor: color.accent,
    borderWidth: 0,
    bottom: 0,
    color: color.ink,
    imageRendering: "pixelated",
    insetInlineStart: 0,
    maxWidth: "none",
    pointerEvents: "none",
    position: "absolute",
    zIndex: -1,
  },
})
