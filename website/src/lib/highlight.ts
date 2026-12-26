import { highlightCode } from "@infiniteunion/astro-arborium/highlight"

/** Text in one color. `tags` are arborium's elements around it, outermost first. */
export interface Token {
  tags: ReadonlyArray<string>
  text: string
}

const PART = /<(\/?)([a-z][\w-]*)[^>]*>|([^<]+)/g

const characters: Readonly<Record<string, string>> = {
  "&amp;": "&",
  "&lt;": "<",
  "&gt;": ">",
  "&quot;": '"',
  "&#39;": "'",
}

const entities: Readonly<Record<string, string>> = {
  "&": "&amp;",
  "<": "&lt;",
  ">": "&gt;",
}

export const escapeHtml = (text: string) =>
  text.replace(/[&<>]/g, (character) => entities[character]!)

/** Highlights `code` and splits it into lines. Tokens never cross a line break. */
export async function tokenize(language: string, code: string) {
  const html = await highlightCode(language, code.trimEnd())
  const lines: Token[][] = [[]]
  const open: string[] = []
  for (const [, closing, tag, escaped] of html.matchAll(PART)) {
    if (tag) {
      if (closing) open.pop()
      else open.push(tag)
      continue
    }
    const parts = escaped!
      .replace(/&#?\w+;/g, (entity) => characters[entity] ?? entity)
      .split("\n")
    for (const [index, text] of parts.entries()) {
      if (index > 0) lines.push([])
      if (text) lines.at(-1)!.push({ tags: [...open], text })
    }
  }
  return lines
}

export const tokensToHtml = (
  tokens: ReadonlyArray<Token>,
  textToHtml = escapeHtml
) =>
  tokens
    .map(({ tags, text }) =>
      tags.reduceRight(
        (html, tag) => `<${tag}>${html}</${tag}>`,
        textToHtml(text)
      )
    )
    .join("")

/** Highlights `code` and wraps each line in a `<span>`. */
export async function highlightLines(
  language: string,
  code: string,
  lineClass: string
) {
  const lines = await tokenize(language, code)
  return lines
    .map((line) => `<span class="${lineClass}">${tokensToHtml(line)}\n</span>`)
    .join("")
}
