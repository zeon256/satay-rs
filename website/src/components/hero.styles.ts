import * as stylex from "@stylexjs/stylex"
import { at, color, font, space } from "../styles/tokens.stylex"

export const STAGE_ASPECT = 1.24

export const hero = stylex.create({
  root: { isolation: "isolate", overflow: "clip", position: "relative" },
  canvas: {
    // The renderer reads its two colors back from these properties.
    borderColor: color.accent,
    borderWidth: 0,
    color: color.ink,
    bottom: 0,
    imageRendering: "pixelated",
    insetInlineStart: 0,
    maxWidth: "none",
    pointerEvents: "none",
    position: "absolute",
    zIndex: -1,
  },
  // Two rows side by side: the skewer beside the copy, then both sets of
  // controls, which start on the same line.
  inner: {
    alignContent: "center",
    alignItems: "center",
    columnGap: "2rem",
    display: "grid",
    gridAutoFlow: { default: "row", [at.lg]: "column" },
    gridTemplateColumns: {
      default: "minmax(0, 1fr)",
      [at.lg]: "minmax(0, 11fr) minmax(0, 13fr)",
    },
    gridTemplateRows: { default: "none", [at.lg]: "auto auto" },
    marginInline: "auto",
    maxWidth: `calc(${space.page} + 2 * ${space.gutter})`,
    // With the 4rem header, the hero fills at least the first screen.
    minHeight: "calc(100svh - 4rem)",
    // The embers fill what is left below the content, and this is their least.
    paddingBlockEnd: "11.5rem",
    paddingBlockStart: { default: "3rem", [at.lg]: "2rem" },
    paddingInline: space.gutter,
    rowGap: { default: "2.5rem", [at.lg]: "2rem" },
  },
  copy: {
    alignItems: "flex-start",
    display: "flex",
    flexDirection: "column",
    gap: "1.75rem",
  },
  stage: {
    aspectRatio: STAGE_ASPECT,
    cursor: "grab",
    // The drawing ends above the stage's lower edge, so what follows moves up.
    marginBlockEnd: { default: "-1.5rem", [at.lg]: "-2.5rem" },
    position: "relative",
    touchAction: "pan-y",
    userSelect: "none",
    // Runs past the column, and grows into the margin when the screen is tall.
    width: {
      default: "100%",
      [at.lg]: `max(100% + 5vw, min((100svh - 38rem) * ${STAGE_ASPECT}, 100% + (100vw - ${space.page}) / 2))`,
    },
    ":active": { cursor: "grabbing" },
  },
  poster: {
    height: "100%",
    imageRendering: "pixelated",
    objectFit: "contain",
    width: "100%",
  },
  tag: {
    backgroundColor: color.paper,
    borderColor: color.ink,
    borderStyle: "solid",
    borderWidth: 2,
    fontFamily: font.mono,
    fontSize: { default: "0.8125rem", [at.md]: "0.9375rem" },
    fontWeight: 600,
    lineHeight: 1,
    paddingBlock: "0.375rem",
    paddingInline: { default: "0.375rem", [at.md]: "0.5rem" },
    position: "absolute",
    transform: "translate(-100%, -100%)",
    whiteSpace: "nowrap",
  },
  slotTag: {
    backgroundColor: color.accent,
    color: color.onAccent,
    transitionDuration: "160ms",
    transitionProperty: "opacity",
    transitionTimingFunction: "steps(3)",
    opacity: { default: 1, ":is([data-empty])": 0 },
  },
  controls: { alignSelf: "start", minWidth: 0, position: "relative" },
  options: {
    borderStyle: "none",
    display: "flex",
    flexWrap: "wrap",
    minWidth: 0,
  },
  note: { flexBasis: "100%", marginBlock: "0.375rem 0.875rem" },
  option: {
    display: "block",
    marginBlockEnd: -2,
    marginInlineEnd: -2,
    position: "relative",
  },
  radio: {
    appearance: "none",
    cursor: "pointer",
    inset: 0,
    outline: "none",
    position: "absolute",
  },
  optionLabel: {
    backgroundColor: {
      default: color.paper,
      ":is(input:hover + *)": color.raised,
      ":is(input:checked + *)": color.accent,
    },
    borderColor: color.ink,
    borderStyle: "solid",
    borderWidth: 2,
    color: { default: color.ink, ":is(input:checked + *)": color.onAccent },
    display: "block",
    fontWeight: 600,
    lineHeight: 1,
    outline: {
      default: "none",
      ":is(input:focus-visible + *)": `3px solid ${color.accentText}`,
    },
    paddingBlock: "0.75rem",
    paddingInline: "0.875rem",
    pointerEvents: "none",
    position: "relative",
    zIndex: { default: 0, ":is(input:focus-visible + *)": 1 },
  },
})
