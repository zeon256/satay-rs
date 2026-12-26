import * as stylex from "@stylexjs/stylex"
import { at, color, font, space } from "./tokens.stylex"

export const text = stylex.create({
  title: {
    fontFamily: font.display,
    fontSize: "clamp(3.5rem, 8.4vw, 8rem)",
    fontWeight: 800,
    letterSpacing: "-0.012em",
    lineHeight: 0.88,
    textWrap: "balance",
  },
  h2: {
    fontFamily: font.display,
    fontSize: "clamp(2.75rem, 5.6vw, 5.25rem)",
    fontWeight: 800,
    letterSpacing: "-0.01em",
    lineHeight: 0.92,
    textWrap: "balance",
  },
  h3: {
    fontFamily: font.display,
    fontSize: "clamp(1.75rem, 2.6vw, 2.375rem)",
    fontWeight: 750,
    lineHeight: 1,
    textWrap: "balance",
  },
  lede: {
    fontSize: { default: "1.1875rem", [at.md]: "1.3125rem" },
    lineHeight: 1.45,
    maxWidth: space.measure,
    textWrap: "pretty",
  },
  body: {
    fontSize: "1.0625rem",
    lineHeight: 1.55,
    maxWidth: space.measure,
    textWrap: "pretty",
  },
  muted: { color: color.muted },
  code: {
    fontFamily: font.mono,
    fontSize: "0.97em",
    whiteSpace: "nowrap",
  },
  link: {
    fontWeight: 650,
    textDecorationLine: "underline",
    textDecorationThickness: { default: "2px", ":hover": "4px" },
    textUnderlineOffset: "0.2em",
    textDecorationColor: color.accent,
  },
  hidden: {
    clipPath: "inset(50%)",
    height: 1,
    overflow: "hidden",
    position: "absolute",
    whiteSpace: "nowrap",
    width: 1,
  },
})
