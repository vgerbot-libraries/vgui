# vgui documentation site

Astro + Starlight site for vgui, with bilingual Start Here guides and API documentation.

## Commands

```sh
npm ci
npm run dev       # Starlight development server
npm run check     # Astro and TypeScript diagnostics
npm run build     # Check, build the site and Pagefind, then append cargo doc
npm run preview   # Preview the complete production build
npm run test:e2e  # Browser smoke tests; requires a build and Chromium
```

Install the test browser once with `npx playwright install chromium`.

`npm run dev` compiles examples with the incremental `wasm-dev` Cargo profile. `npm run build` uses the `release` profile. Both commands batch Cargo example builds and reuse generated bindings when the WASM input, profile, outputs, and `wasm-bindgen` version are unchanged. Set `VGUI_EXAMPLES` to a comma-separated list of Rust example names to build only those examples.

The WASM build compiles the counter and every registered component example for `wasm32-unknown-unknown`, then generates their browser bindings. Install the CLI version used by the workspace lockfile:

```sh
cargo install wasm-bindgen-cli --version 0.2.127 --locked
```

The Quick Start, counter example, and component guides display maintained Rust source beside precompiled WASM builds. `LiveRustExample.astro` reads that exact source through Vite raw imports; changing an example requires a local website rebuild to update both the displayed code and preview. The source is read-only in the documentation.

Component examples live in `crates/vgui-shadcn/examples/<name>.rs`. To add one, create a dual-target native/WASM application, register its package and name in `scripts/build-wasm.mjs`, and reference it with `<LiveRustExample example="<name>" />` in both locales. Use the same example name and order in English and Chinese, localizing only the labels and title. The build writes generated JavaScript and WebAssembly to `public/wasm/<name>/`; these files are ignored.

Component previews share the explicit `/vgui/wasm/index.html?example=<name>` static host, which validates the name and dynamically imports its bindings. The original counter remains at `/vgui/wasm/counter/index.html` for compatibility. Explicit `index.html` URLs avoid directory-index differences between preview and static-file servers.

Pagefind and the on-site API documentation are production-build features. `npm run dev` does not generate either one. Run `npm run build && npm run preview` to verify search and `/vgui/api/vgui/`.

The Rustdoc step runs `cargo doc --workspace --no-deps --locked` from the repository root, then copies `target/doc` to `dist/api`. Copying happens after Astro's Pagefind pass so generated Rustdoc pages do not replace or pollute the documentation search index.

## Content and locales

- English is the root locale; Simplified Chinese lives under `src/content/docs/zh-cn/`.
- Add matching relative paths for translated pages so Starlight's language selector preserves the current page.
- Shared navigation labels are in `src/content/i18n/en.json` and `zh-CN.json` and typed in `src/content.config.ts`.
- The GitHub Pages deployment uses base `/vgui`. Custom internal links must use `basePath` or `localizedPath` from `src/utils/paths.ts`, not hard-coded root URLs.
- Repository links and the version catalog are centralized in `src/config/site.ts`. Add a historical version only when its deployed snapshot exists.

The current `v0.1.0` entry mirrors the workspace version in the root `Cargo.toml`; update both during a release.

## Deployment

`.github/workflows/docs.yml` builds and tests the site, uploads `website/dist`, and deploys it to GitHub Pages on pushes to `master`/`main` or manual dispatch. Pull requests run the build without deploying.
