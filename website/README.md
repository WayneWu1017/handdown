# handdown.dev

The Astro project builds English and Traditional Chinese pages for the homepage, the documentation pages, the setup guide, the benchmark index and the paired case study. English lives at `/` and Traditional Chinese at `/zh-tw/`.

The three documentation pages (`/docs/`, `/docs/reference/` and `/docs/optional-features/`, plus the `/zh-tw/docs/...` equivalents) are rendered at build time from `docs/usage(.zh-TW).md`, `docs/reference(.zh-TW).md` and `docs/optional-features(.zh-TW).md` by `renderDoc` in `src/data/docs.ts`. The repository header and language-switch line are stripped, links to the doc pages are rewritten to site paths (anchors kept) and other sibling `.md` links go to GitHub. The page copy (titles, tabs, leads) lives in `src/components/DocsContent.astro`; the routes are listed in `ALL_ROUTES` in `src/data/i18n.ts`. The quick start page shows the same agent setup sentence as `README.md` / `README.zh-TW.md` ("Let your agent do it"); keep both in step.

## Local development

Use Node 24 LTS or a compatible newer release, npm and Python 3.10+. From the repository root, run

```sh
npm --prefix website ci
npm --prefix website run dev
```

Visit [the English site](http://localhost:4321/) or [繁體中文](http://localhost:4321/zh-tw/). The setup guide supports `?os=linux` and the paired case study supports `?metric=time`.

## Verification

The browser suite uses an installed Chrome by default. To use Playwright Chromium, run `npx playwright install chromium` inside `website/` and set `E2E_BUNDLED=1` in the environment. The test preview runs on port 4372. From the repository root, run

```sh
python scripts/export_benchmarks.py --check
python -m unittest discover -s scripts
npm --prefix website run verify
npm --prefix website run preview
```

Verification checks the Astro and TypeScript sources, builds static HTML and exercises the site with Playwright. The tests check installer text without executing it. Only `website/dist/` is intended for static hosting. Serve directory index files and use the generated `404.html` for unknown paths.

## Updating the published data

The site reads `docs/benchmarks/data/field-tests.json` and `docs/benchmarks/data/ab-experiments.json` at build time. Regenerate them with `python scripts/export_benchmarks.py` after changing the source reports. Check the exported differences, localized descriptions, task labels and test expectations against the reports.

Report links use `reportUrl` in `src/data/i18n.ts`. Keep JSON source paths pointed at the Traditional Chinese originals in `docs/reports/`. Publish the full English text at the matching path under `docs/reports/en/` and add reciprocal links after the headings. Update both report indexes. Run `python -X utf8 -m unittest discover -s scripts -p test_report_translations.py` from the repository root to check the pairs.

Field delivery and native verification overlap. Keep retrospective evidence separate from explicitly classified outcomes. The paired detail uses the per-run appendix, summing both attempts in each workflow before computing the difference. Its task mix and time trade-offs apply to that study.

When adding a page, update both locales and the route list in `src/data/i18n.ts`. The sitemap uses the same paths as the static pages. The localized page settings exclude query states from canonical URLs.
