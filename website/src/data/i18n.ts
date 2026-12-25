export type Lang = 'en' | 'zh-tw';

export const SITE = 'https://handdown.dev';
export const REPO = 'https://github.com/WayneWu1017/handdown';

export const LOCALE_TAG: Record<Lang, string> = {
  en: 'en',
  'zh-tw': 'zh-TW',
};

/** Route ids that are shared between locales (both exist under src/pages). */
export type Route = 'home' | 'start';

/** Localized research links. */
const SHARED_ROUTES: Record<string, Record<Lang, string>> = {
  benchmarks: { en: '/benchmarks/', 'zh-tw': '/zh-tw/benchmarks/' },
  benchmarksPaired: { en: '/benchmarks/paired/', 'zh-tw': '/zh-tw/benchmarks/paired/' },
  benchmarksModels: { en: '/benchmarks/models/', 'zh-tw': '/zh-tw/benchmarks/models/' },
  benchmarksField: { en: '/benchmarks/#field', 'zh-tw': '/zh-tw/benchmarks/#field' },
  benchmarksCloud: { en: '/benchmarks/#cloud', 'zh-tw': '/zh-tw/benchmarks/#cloud' },
  guideTokenSavings: {
    en: '/guides/reduce-claude-code-token-usage/',
    'zh-tw': '/zh-tw/guides/reduce-claude-code-token-usage/',
  },
};

export function route(lang: Lang, route: Route): string {
  const base = lang === 'en' ? '/' : '/zh-tw/';
  return route === 'home' ? base : `${base}${route}/`;
}

export function sharedRoute(key: keyof typeof SHARED_ROUTES, lang: Lang): string {
  return SHARED_ROUTES[key][lang];
}

// Benchmark JSON always points at the original, Traditional Chinese report.
export function reportUrl(lang: Lang, source: string): string {
  const path = lang === 'en' ? source.replace(/^docs\/reports\//, 'docs/reports/en/') : source;
  return `${REPO}/blob/main/${path}`;
}

/** Doc pages rendered from docs/*.md, each with its own route. */
export type DocPage = 'usage' | 'reference' | 'optional-features';

export function docsUrl(lang: Lang, page: DocPage = 'usage'): string {
  const base = lang === 'en' ? '/docs/' : '/zh-tw/docs/';
  return page === 'usage' ? base : `${base}${page}/`;
}

export function docsSourceUrl(lang: Lang, page: DocPage = 'usage'): string {
  return `${REPO}/blob/main/docs/${page}${lang === 'en' ? '' : '.zh-TW'}.md`;
}

/** Indexable pages, excluding query states and anchors. */
export const ALL_ROUTES: { path: string; lang: Lang }[] = [
  { path: '/', lang: 'en' },
  { path: '/start/', lang: 'en' },
  { path: '/docs/', lang: 'en' },
  { path: '/docs/reference/', lang: 'en' },
  { path: '/docs/optional-features/', lang: 'en' },
  { path: '/benchmarks/', lang: 'en' },
  { path: '/benchmarks/paired/', lang: 'en' },
  { path: '/benchmarks/models/', lang: 'en' },
  { path: '/guides/reduce-claude-code-token-usage/', lang: 'en' },
  { path: '/zh-tw/', lang: 'zh-tw' },
  { path: '/zh-tw/start/', lang: 'zh-tw' },
  { path: '/zh-tw/docs/', lang: 'zh-tw' },
  { path: '/zh-tw/docs/reference/', lang: 'zh-tw' },
  { path: '/zh-tw/docs/optional-features/', lang: 'zh-tw' },
  { path: '/zh-tw/benchmarks/', lang: 'zh-tw' },
  { path: '/zh-tw/benchmarks/paired/', lang: 'zh-tw' },
  { path: '/zh-tw/benchmarks/models/', lang: 'zh-tw' },
  { path: '/zh-tw/guides/reduce-claude-code-token-usage/', lang: 'zh-tw' },
];

/**
 * Language switch: keep the equivalent route, query and hash of the current URL.
 */
export function switchLang(current: URL): URL {
  const next = new URL(current.toString());
  const zh = current.pathname.startsWith('/zh-tw/');
  let path: string;
  if (zh) {
    path = current.pathname.replace(/^\/zh-tw/, '');
    if (path === '') path = '/';
  } else {
    path = current.pathname === '/' ? '/zh-tw/' : `/zh-tw${current.pathname}`;
  }
  next.pathname = path.endsWith('/') || path === '/' ? path : path + '/';
  return next;
}
