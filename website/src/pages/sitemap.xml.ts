import type { APIRoute } from 'astro';
import { SITE, ALL_ROUTES } from '../data/i18n';

export const GET: APIRoute = () => {
  const urls = ALL_ROUTES.map(
    ({ path, lang }) => `  <url>
    <loc>${SITE}${path}</loc>
    <xhtml:link rel="alternate" hreflang="en" href="${SITE}${lang === 'en' ? path : path.replace(/^\/zh-tw/, '') || '/'}" />
    <xhtml:link rel="alternate" hreflang="zh-TW" href="${SITE}${lang === 'zh-tw' ? path : `/zh-tw${path === '/' ? '/' : path}`}" />
    <xhtml:link rel="alternate" hreflang="x-default" href="${SITE}${path.replace(/^\/zh-tw/, '') || '/'}" />
  </url>`,
  ).join('\n');

  const xml = `<?xml version="1.0" encoding="UTF-8"?>
<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">
${urls}
</urlset>
`;

  return new Response(xml, {
    headers: { 'Content-Type': 'application/xml; charset=utf-8' },
  });
};
