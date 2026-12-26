/**
 * Writes the logo, icons and share images to public/. Run `pnpm brand` after
 * changing the mark, the palette or a share-image headline.
 */
import { readFile, writeFile } from "node:fs/promises"
import { createRequire } from "node:module"
import satori from "satori"
import sharp from "sharp"
import {
  MARK_SIZE,
  markPath,
  SMALL_MARK_SIZE,
  smallMarkPath,
} from "../src/lib/logo.ts"
import { DARK, LIGHT } from "../src/lib/palette.ts"
import { skewerPng } from "../src/lib/skewer-image.ts"

const out = (name: string) => new URL(`../public/${name}`, import.meta.url)

const svg = (size: number, body: string) =>
  `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${size} ${size}" shape-rendering="crispEdges">${body}</svg>\n`

/** The mark on a dark tile, scaled by whole pixels so the cells stay square. */
function tile(size: number, grid: number, path: string, cell: number) {
  const offset = Math.floor((size - grid * cell) / 2)
  return svg(
    size,
    `<path fill="${DARK.paper}" d="M0 0h${size}v${size}h-${size}z"/><path fill="${DARK.accent}" transform="translate(${offset} ${offset}) scale(${cell})" d="${path}"/>`
  )
}

const png = (source: string, size: number) =>
  sharp(Buffer.from(source), { density: 72 })
    .resize(size, size, { kernel: "nearest" })
    .png()
    .toBuffer()

/** An .ico file is a small header followed by a PNG. */
function ico(image: Buffer, size: number) {
  const header = Buffer.alloc(22)
  header.writeUInt16LE(1, 2)
  header.writeUInt16LE(1, 4)
  header.writeUInt8(size, 6)
  header.writeUInt8(size, 7)
  header.writeUInt16LE(1, 10)
  header.writeUInt16LE(32, 12)
  header.writeUInt32LE(image.length, 14)
  header.writeUInt32LE(header.length, 18)
  return Buffer.concat([header, image])
}

await writeFile(
  out("logo.svg"),
  svg(MARK_SIZE, `<path fill="${LIGHT.ink}" d="${markPath}"/>`)
)
await writeFile(
  out("logo-dark.svg"),
  svg(MARK_SIZE, `<path fill="${DARK.ink}" d="${markPath}"/>`)
)
await writeFile(
  out("favicon.svg"),
  svg(
    SMALL_MARK_SIZE,
    `<style>path{fill:${LIGHT.ink}}@media(prefers-color-scheme:dark){path{fill:${DARK.accent}}}</style><path d="${smallMarkPath}"/>`
  )
)
await writeFile(
  out("favicon.ico"),
  ico(await png(tile(32, SMALL_MARK_SIZE, smallMarkPath, 2), 32), 32)
)
await writeFile(
  out("apple-touch-icon.png"),
  await png(tile(180, MARK_SIZE, markPath, 5), 180)
)
await writeFile(
  out("icon-192.png"),
  await png(tile(192, MARK_SIZE, markPath, 5), 192)
)
await writeFile(
  out("icon-512.png"),
  await png(tile(512, MARK_SIZE, markPath, 14), 512)
)
await writeFile(
  out("logo.png"),
  await png(tile(512, MARK_SIZE, markPath, 16), 512)
)

const require = createRequire(import.meta.url)
const font = (file: string) => readFile(require.resolve(file))
const fonts = [
  {
    name: "display",
    weight: 800 as const,
    data: await font(
      "@fontsource/sofia-sans-extra-condensed/files/sofia-sans-extra-condensed-latin-800-normal.woff"
    ),
  },
  {
    name: "mono",
    weight: 500 as const,
    data: await font(
      "@fontsource/iosevka/files/iosevka-latin-500-normal.woff2"
    ),
  },
]

interface Card {
  file: string
  headline: string
  colors: typeof LIGHT
  pattern: number
}

const text = (value: string, style: object) => ({
  type: "div",
  props: { style, children: value },
})

async function shareImage({ file, headline, colors, pattern }: Card) {
  const mark = Buffer.from(
    svg(MARK_SIZE, `<path fill="${colors.ink}" d="${markPath}"/>`)
  ).toString("base64")
  const layout = {
    type: "div",
    props: {
      style: {
        background: colors.paper,
        boxSizing: "border-box",
        color: colors.ink,
        display: "flex",
        flexDirection: "column",
        height: "100%",
        justifyContent: "space-between",
        padding: 60,
        width: "100%",
      },
      children: [
        {
          type: "div",
          props: {
            style: { alignItems: "center", display: "flex", gap: 20 },
            children: [
              {
                type: "img",
                props: {
                  src: `data:image/svg+xml;base64,${mark}`,
                  width: 50,
                  height: 50,
                },
              },
              text("Satay", {
                fontFamily: "display",
                fontSize: 60,
                lineHeight: 1,
              }),
            ],
          },
        },
        text(headline, {
          fontFamily: "display",
          fontSize: 112,
          lineHeight: 0.88,
          width: 560,
        }),
        text("satay.inve.rs", { fontFamily: "mono", fontSize: 28 }),
      ],
    },
  }
  const base = await satori(layout as Parameters<typeof satori>[0], {
    width: 1200,
    height: 630,
    fonts,
  })
  const cell = 4
  const [width, height] = [152, 120]
  const skewer = await skewerPng(
    { dark: colors === DARK, ...colors },
    width,
    height,
    pattern
  )
    .resize(width * cell, height * cell, { kernel: "nearest" })
    .png()
    .toBuffer()
  await sharp(Buffer.from(base))
    .composite([{ input: skewer, left: 1200 - width * cell + 24, top: 75 }])
    .png({ palette: true })
    .toFile(out(file).pathname)
}

await shareImage({
  file: "og.png",
  headline: "OpenAPI clients that never open a socket",
  colors: DARK,
  pattern: 0,
})
await shareImage({
  file: "og-manifesto.png",
  headline: "Keep the socket out of the SDK",
  colors: LIGHT,
  pattern: 4,
})
