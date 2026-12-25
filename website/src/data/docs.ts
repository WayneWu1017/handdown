import { readFile } from 'node:fs/promises';
import { createSatteriMarkdownProcessor } from '@astrojs/markdown-satteri';
import { docsSourceUrl, docsUrl, REPO, type DocPage, type Lang } from './i18n';

export const DOC_PAGES: DocPage[] = ['usage', 'reference', 'optional-features'];

export interface DocHeading {
  depth: number;
  slug: string;
  text: string;
}

export interface RenderedDoc {
  html: string;
  headings: DocHeading[];
  sourceUrl: string;
}

function withoutRepositoryHeader(markdown: string): string {
  const lines = markdown.split(/\r?\n/);
  let start = 0;

  while (start < lines.length && lines[start].trim() === '') start += 1;
  if (lines[start]?.startsWith('# ')) start += 1;
  while (start < lines.length && lines[start].trim() === '') start += 1;

  // Every doc file starts with an "English | 繁體中文" line linking the
  // language switch; it must not appear on the site pages.
  const languageSwitcher = lines[start] ?? '';
  if (
    languageSwitcher.includes('|') &&
    DOC_PAGES.some((page) => languageSwitcher.includes(`${page}.md`) || languageSwitcher.includes(`${page}.zh-TW.md`))
  ) {
    start += 1;
  }

  return lines.slice(start).join('\n');
}

function rewriteHref(href: string): string {
  // Same-folder links to the doc pages become their site path, keeping any anchor.
  const pageMatch = href.match(/^(usage|reference|optional-features)(\.zh-TW)?\.md(#.*)?$/);
  if (pageMatch) {
    return docsUrl(pageMatch[2] ? 'zh-tw' : 'en', pageMatch[1] as DocPage) + (pageMatch[3] ?? '');
  }
  // Sibling guides have no page here; link to them on GitHub.
  if (/^[\w-]+(\.zh-TW)?\.md(#|$)/.test(href)) return `${REPO}/blob/main/docs/${href}`;
  if (href.startsWith('../')) return `${REPO}/blob/main/${href.slice(3)}`;
  if (href.startsWith('reports/')) return `${REPO}/blob/main/docs/${href}`;
  return href;
}

function postProcessHtml(html: string): string {
  const links = html.replace(/<a\b[^>]*>/g, (tag) => {
    const hrefMatch = tag.match(/\bhref="([^"]*)"/);
    if (!hrefMatch) return tag;

    const href = rewriteHref(hrefMatch[1]);
    let rewritten = tag.replace(hrefMatch[0], `href="${href}"`);
    if (href.startsWith('https://')) {
      rewritten = rewritten
        .replace(/\s+target="[^"]*"/g, '')
        .replace(/\s+rel="[^"]*"/g, '')
        .replace(/>$/, ' target="_blank" rel="noopener">');
    }
    return rewritten;
  });

  return links.replace(
    /<table\b[^>]*>[\s\S]*?<\/table>/g,
    (table) => `<div class="doc-table-wrap">${table}</div>`,
  );
}

export async function renderDoc(lang: Lang, page: DocPage = 'usage'): Promise<RenderedDoc> {
  const suffix = lang === 'en' ? '' : '.zh-TW';
  const filename = `../../../../docs/${page}${suffix}.md`;
  const fileUrl = new URL(filename, import.meta.url);
  const markdown = withoutRepositoryHeader(await readFile(fileUrl, 'utf8'));
  const processor = await createSatteriMarkdownProcessor({
    shikiConfig: { theme: 'github-dark' },
  });
  const rendered = await processor.render(markdown, { fileURL: fileUrl });

  return {
    html: postProcessHtml(rendered.code),
    headings: rendered.metadata.headings
      .filter((heading) => heading.depth === 2)
      .map(({ depth, slug, text }) => ({ depth, slug, text })),
    sourceUrl: docsSourceUrl(lang, page),
  };
}
