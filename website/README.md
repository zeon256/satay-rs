# Satay website

The site at [satay.inve.rs](https://satay.inve.rs). It's a static [Astro](https://astro.build) build styled with [StyleX](https://stylexjs.com). Code is highlighted by [astro-arborium](https://github.com/InfiniteUnion/astro-arborium).

## Commands

Run these in `website/`. You need Node 22.23.4 or later and pnpm.

| Command        | What it does                                           |
| -------------- | ------------------------------------------------------ |
| `pnpm install` | Installs dependencies                                  |
| `pnpm dev`     | Starts the dev server on `localhost:4321`              |
| `pnpm build`   | Writes the site to `dist/`                             |
| `pnpm preview` | Serves `dist/` locally                                 |
| `pnpm check`   | Checks formatting, lint and types                      |
| `pnpm brand`   | Rewrites the logo, icons and share images in `public/` |

Set `SITE_URL` when you deploy somewhere other than `https://satay.inve.rs`. Canonical links, share images and the sitemap use it.

## Where things live

- `src/snippets/`: the code shown on the site, as real source files. When codegen changes, update these. The transport examples are whole programs that should compile next to a generated client. What's marked in them is worked out by comparing the files, so keep the shared lines identical. `tests.*` holds three tests, one for each box under "Test it without a server", and `tests-output-*.txt` is what running them prints. The blank lines in `call.*` split it into the three steps under "Everything except the network call".
- `src/data/`: text for the transport examples, the `x-satay` examples, the manifesto and the project list.
- `src/lib/lines.ts`: renders code that wraps on small screens without losing its indentation.
- `src/lib/terminal.ts`: renders what the tests print so it can play back: the command types itself, then the results follow. Without JavaScript, or for people who prefer reduced motion, it's all there from the start.
- `src/lib/diff.ts`: lines up two transport examples and finds the words that differ, at build time.
- `src/lib/languages.ts`: the languages in the Rust/TypeScript switch. After you add one, `pnpm check` lists every sample that still needs it.
- `src/styles/tokens.stylex.ts`: colors, fonts, spacing and breakpoints. Each color is a `light-dark()` pair: the page is always light, and the footer and inverted sections use the dark half.
- `src/components/*.styles.ts`: StyleX styles for the component with the same name. They're separate files because `stylex.create` has to run at the top level of a module, and Astro frontmatter doesn't.
- `src/lib/skewer.ts`: draws the hero into a buffer. The browser paints that buffer on a canvas, and the build turns it into PNGs.
- `src/lib/skyline.ts`: draws the footer's skyline of Kuala Lumpur, Singapore and Jakarta into the same kind of buffer.
- `src/lib/icons.ts`: the small icons, drawn as text. They're never dithered. That's for embers and large art.
- `src/lib/figures.ts`: draws the manifesto's icons as SVG paths for a given second. The build draws second 0, which is also what people who prefer reduced motion see.

## Add your project

1. Add an entry to `src/data/users.ts`.
2. If it has a logo, put an image of about 320×320 with a transparent background in `public/users/` and set `logo`. The build dithers it into the card's background.
3. Open a pull request.
