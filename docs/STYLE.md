# Style guide

## Visual language

Dark space with neon accents, drawn as a Windows 95 desktop: beveled panels, pixel font, pixel icons, no rounded UI (the vinyl and click-wheel center are the exceptions).

Colors are CSS variables in `src/app.css`, and the `@theme` block there turns each into a Tailwind color (`bg-panel`, `text-cyan`, `border-edge-light`; `--text` is `text-fg`). Only these colors exist in Tailwind, so a made-up one fails visibly. Don't hard-code hex in components (the click-wheel SVG, the vinyl and the landing preview's tint are the exceptions).

The user can change all of these in Settings, so never copy a color's value elsewhere: use the variable. The values below are the defaults.

| Variable | Use |
|---|---|
| `--space` `#07071a` | background |
| `--panel` / `--panel-2` | window and sunken surfaces |
| `--panel-glass` / `--panel-2-glass` | translucent versions so the star background shows through |
| `--edge-light` / `--edge-dark` | bevel highlight and shadow |
| `--title` `#6a1bff` | title bars |
| `--text` / `--dim` | normal and secondary text |
| `--cyan` | song titles, active controls, hover fill |
| `--magenta` | labels, errors, section headings |
| `--lime` | "on" states (shuffle, repeat, checked) |
| `--yellow` | warnings |

- Font: Silkscreen (`--font`), small sizes (11-12 px for secondary text). Labels and buttons are typed in capitals in the markup (no `text-transform`); song and file names keep their own case.
- Bevels: raised for buttons and panels, `sunken` class for wells (screens, lists, inputs). Pressed state inverts the bevel.
- Icons: aconfuseddragon Windows 95 Plus packs in `static/icons`, shown through `Icon.svelte` at 16 or 32 px with `image-rendering: pixelated`. Keep the CC BY 4.0 credit in the About dialog.
- Artwork: a song's own thumbnail only, never a stock image. Audio-only playback shows the thumbnail; video shows only when the user turns video on.
- Mini mode: iPod layout, 300x555 logical px: screen on top (artwork, source label or error, two-line title, seek bar, spectrum, repeat icon beside the volume bar), pixel click-wheel below (MENU, |<, >|, SHUF, center play/pause).
- Hover: fill with `--cyan` and text `--space`. Active/on: `--lime` text.

## Code style

- TypeScript strict, Svelte 5 runes. Stores are classes in `*.svelte.ts` exported as singletons.
- Pure logic goes in plain `.ts` files (`windows/dockRules.ts`, `player/shortcuts.ts`, `library/providers.ts`, `player/media.ts`) so it can be tested without a window.
- Styling is Tailwind v4 utilities in the markup; components have no `<style>` block. PascalCase component files, camelCase module files.
  - `src/app.css` imports only Tailwind's theme and utilities (no preflight reset) and holds the base rules plus three shared looks, `.bevel`, `.sunken` and `.btn` (in the `components` layer, so a utility on the same element always wins). Spacing unit is 4px (`p-2` = 8px) and the font sizes are `text-sm` (11px) or arbitrary like `text-[14px]`.
  - Write full literal class names (no `` `p-${n}` ``): Tailwind finds classes by scanning the source text. Conditional classes use Svelte's array form: `class={["flex", on && "text-lime"]}`.
  - Never put two utilities for the same property on one element (such as `text-fg` and `text-lime`); pick one with a ternary, because their order in the CSS file decides the winner.
  - Buttons need `border-none bg-transparent` (there is no reset) unless they are `.btn`. A one-sided border is `border-b-2` alone: adding `border-solid` would draw the other sides at the default 3px.
  - Values computed at run time (panel positions, rotation, bar widths) stay inline `style=`.
  - A few classes are hooks for scripts, not styles, and must stay: `panelmenu` (FullLayout), `row` and `sel` (Explorer), `row` and `main` (Queue).
- Comments explain why, not what; one short doc comment on exported functions and types. No commented-out code.
- Accessibility: buttons are `<button>` with `aria-label` when icon-only; lists use `role="listbox"`; dialogs use `aria-modal="true"` (shortcuts check for it).
- Rust: `Result<T, String>` from commands with plain, user-readable error messages; helper functions small and unit-tested when they touch naming, parsing or paths. Never overwrite or delete user files without going through `free_stem` or the Recycle Bin.
- Names shown to the user are clean: no video IDs, no `.mp3` extensions in titles (`titleFromFile`).

## Git

Conventional commits (`feat:`, `fix:`, `chore:`, `docs:`, `refactor:`), one per feature or improvement, imperative present tense, under ~80 characters. Never commit `src-tauri/binaries/`, `target/`, `node_modules/`, `.env*`.
