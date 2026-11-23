# STYLE.md

## Visual language

Dark space with neon accents, drawn as a Windows 95 desktop: beveled panels, pixel font, pixel icons, no rounded UI (the vinyl and click-wheel center are the exceptions).

Colors are CSS variables in `src/app.css`. Use them; don't hard-code hex in components (the click-wheel SVG is the one exception).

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
- Pure logic goes in plain `.ts` files (`dockRules.ts`, `shortcuts.ts`, `providers.ts`, `media.ts`) so it can be tested without a window.
- Components: `<script lang="ts">`, markup, then scoped `<style>`. PascalCase component files, camelCase module files.
- Comments explain why, not what; one short doc comment on exported functions and types. No commented-out code.
- Accessibility: buttons are `<button>` with `aria-label` when icon-only; lists use `role="listbox"`; dialogs use `aria-modal="true"` (shortcuts check for it).
- Rust: `Result<T, String>` from commands with plain, user-readable error messages; helper functions small and unit-tested when they touch naming, parsing or paths. Never overwrite or delete user files without going through `free_stem` or the Recycle Bin.
- Names shown to the user are clean: no video IDs, no `.mp3` extensions in titles (`titleFromFile`).

## Git

Conventional commits (`feat:`, `fix:`, `chore:`, `docs:`, `refactor:`), one per feature or improvement, imperative present tense, under ~80 characters. Never commit `src-tauri/binaries/`, `target/`, `node_modules/`, `.env*`.
