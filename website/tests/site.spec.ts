import { test, expect, type Page } from '@playwright/test';
import { readFileSync } from 'node:fs';

const EN_ROUTES = [
  '/',
  '/start/',
  '/docs/',
  '/docs/reference/',
  '/docs/optional-features/',
  '/benchmarks/',
  '/benchmarks/paired/',
  '/benchmarks/models/',
  '/guides/reduce-claude-code-token-usage/',
];
const ZH_ROUTES = [
  '/zh-tw/',
  '/zh-tw/start/',
  '/zh-tw/docs/',
  '/zh-tw/docs/reference/',
  '/zh-tw/docs/optional-features/',
  '/zh-tw/benchmarks/',
  '/zh-tw/benchmarks/paired/',
  '/zh-tw/benchmarks/models/',
  '/zh-tw/guides/reduce-claude-code-token-usage/',
];
const ALL_ROUTES = [...EN_ROUTES, ...ZH_ROUTES];

const VIEWPORTS = [
  { width: 320, height: 700 },
  { width: 390, height: 844 },
  { width: 768, height: 1024 },
  { width: 1440, height: 900 },
];

async function expectNoOverflow(page: Page) {
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  expect(overflow, 'page must not overflow horizontally').toBeLessThanOrEqual(1);
}

test.describe('routes', () => {
  for (const path of ALL_ROUTES) {
    test(`${path} responds 200`, async ({ page }) => {
      const response = await page.goto(path);
      expect(response?.status()).toBe(200);
      await expect(page.locator('h1').first()).toBeVisible();
    });
  }

  test('unknown route renders the friendly 404', async ({ page }) => {
    const response = await page.goto('/does-not-exist/');
    expect(response?.status()).toBe(404);
    await expect(page.locator('h1')).toContainText(/not found|找不到/i);
  });
});

test.describe('metadata', () => {
  const expected: Record<string, { lang: string; title: RegExp; description: RegExp }> = {
    '/': {
      lang: 'en',
      title: /handdown/i,
      description: /mcp server/i,
    },
    '/start/': {
      lang: 'en',
      title: /install handdown/i,
      description: /windows or linux/i,
    },
    '/zh-tw/': {
      lang: 'zh-TW',
      title: /handdown.*MCP/i,
      description: /MCP/,
    },
    '/zh-tw/start/': {
      lang: 'zh-TW',
      title: /handdown/,
      description: /Windows/,
    },
    '/benchmarks/models/': {
      lang: 'en',
      title: /local model comparisons/i,
      description: /no cloud agent/i,
    },
    '/zh-tw/benchmarks/models/': {
      lang: 'zh-TW',
      title: /地端模型比較/,
      description: /沒有雲端 agent/,
    },
  };

  for (const [path, { lang, title, description }] of Object.entries(expected)) {
    test(`${path} metadata`, async ({ page }) => {
      await page.goto(path);
      await expect(page.locator('html')).toHaveAttribute('lang', lang);
      await expect(page).toHaveTitle(title);
      await expect(page.locator('meta[name="description"]')).toHaveAttribute('content', description);
    });
  }

  test('titles are unique across locales', async ({ page }) => {
    const titles = new Set<string>();
    for (const path of Object.keys(expected)) {
      await page.goto(path);
      titles.add(await page.title());
    }
    expect(titles.size).toBe(Object.keys(expected).length);
  });

  for (const path of ALL_ROUTES) {
    test(`${path} SEO tags`, async ({ page }) => {
      await page.goto(path);
      const url = `https://handdown.dev${path}`;
      await expect(page.locator('link[rel="canonical"]')).toHaveAttribute('href', url);
      const enPath = path.replace(/^\/zh-tw/, '');
      const hrefs = { en: enPath, 'zh-TW': '/zh-tw' + enPath, 'x-default': enPath };
      for (const [lang, href] of Object.entries(hrefs)) {
        await expect(page.locator('link[hreflang="' + lang + '"]')).toHaveAttribute('href', 'https://handdown.dev' + href);
      }
      await expect(page.locator('meta[property="og:image"]')).toHaveAttribute(
        'content',
        'https://handdown.dev/social-preview.png',
      );
      await expect(page.locator('meta[name="twitter:card"]')).toHaveAttribute(
        'content',
        'summary_large_image',
      );
      await expect(page.locator('link[rel="icon"]')).toHaveAttribute('href', '/mark.svg');
      const charset = await page.evaluate(() => document.characterSet);
      expect(charset.toLowerCase()).toBe('utf-8');
    });
  }

  test('homepage JSON-LD includes WebSite and SoftwareSourceCode', async ({ page }) => {
    await page.goto('/');
    const ld = await page.locator('script[type="application/ld+json"]').innerHTML();
    const data = JSON.parse(ld);
    const types = data['@graph'].map((n: { '@type': string }) => n['@type']);
    expect(types).toContain('WebSite');
    const software = data['@graph'].find((n: { '@type': string }) => n['@type'] === 'SoftwareSourceCode');
    expect(software.codeRepository).toBe('https://github.com/WayneWu1017/handdown');
    expect(software.programmingLanguage).toBe('Rust');
  });

  test('robots.txt allows indexing and points at the sitemap', async ({ page }) => {
    const response = await page.goto('/robots.txt');
    expect(response?.status()).toBe(200);
    const text = await response?.text();
    expect(text).toContain('User-agent: *');
    expect(text).toContain('Allow: /');
    expect(text).toContain('Sitemap: https://handdown.dev/sitemap.xml');
  });

  test('sitemap lists exactly the 18 public routes', async ({ page }) => {
    const response = await page.goto('/sitemap.xml');
    expect(response?.status()).toBe(200);
    const xml = await response?.text();
    const locs = [...xml!.matchAll(/<loc>([^<]+)<\/loc>/g)].map((m) => m[1]);
    expect(locs.sort()).toEqual(
      [
        'https://handdown.dev/',
        'https://handdown.dev/start/',
        'https://handdown.dev/docs/',
        'https://handdown.dev/docs/reference/',
        'https://handdown.dev/docs/optional-features/',
        'https://handdown.dev/benchmarks/',
        'https://handdown.dev/benchmarks/paired/',
        'https://handdown.dev/benchmarks/models/',
        'https://handdown.dev/guides/reduce-claude-code-token-usage/',
        'https://handdown.dev/zh-tw/',
        'https://handdown.dev/zh-tw/start/',
        'https://handdown.dev/zh-tw/docs/',
        'https://handdown.dev/zh-tw/docs/reference/',
        'https://handdown.dev/zh-tw/docs/optional-features/',
        'https://handdown.dev/zh-tw/benchmarks/',
        'https://handdown.dev/zh-tw/benchmarks/paired/',
        'https://handdown.dev/zh-tw/benchmarks/models/',
        'https://handdown.dev/zh-tw/guides/reduce-claude-code-token-usage/',
      ].sort(),
    );
  });
});

test.describe('navigation', () => {
  test('home header links (EN)', async ({ page }) => {
    await page.goto('/');
    const header = page.locator('header');
    if (await page.locator('#nav-toggle').isVisible()) await page.locator('#nav-toggle').click();
    await expect(header.getByRole('link', { name: 'handdown', exact: true })).toHaveAttribute('href', '/');
    await expect(header.getByRole('link', { name: 'How it works' })).toHaveAttribute('href', '/#how');
    await expect(header.getByRole('link', { name: 'Benchmarks' })).toHaveAttribute('href', '/benchmarks/');
    await expect(header.getByRole('link', { name: 'Quick start' })).toHaveAttribute('href', '/start/');
    const docs = header.getByRole('link', { name: /Docs/ });
    await expect(docs).toHaveAttribute('href', '/docs/');
    await expect(docs).not.toHaveAttribute('target');
    await expect(header.getByRole('link', { name: '繁中', exact: true })).toHaveAttribute('href', /\/zh-tw\/(\?.*)?$/);
    await expect(header.getByRole('link', { name: /GitHub/ })).toHaveAttribute(
      'href',
      'https://github.com/WayneWu1017/handdown',
    );
  });

  test('home header links (繁中)', async ({ page }) => {
    await page.goto('/zh-tw/');
    const header = page.locator('header');
    if (await page.locator('#nav-toggle').isVisible()) await page.locator('#nav-toggle').click();
    await expect(header.getByRole('link', { name: 'handdown', exact: true })).toHaveAttribute('href', '/zh-tw/');
    await expect(header.getByRole('link', { name: '運作方式' })).toHaveAttribute('href', '/zh-tw/#how');
    await expect(header.getByRole('link', { name: '實測結果' })).toHaveAttribute('href', '/zh-tw/benchmarks/');
    await expect(header.getByRole('link', { name: '快速安裝' })).toHaveAttribute('href', '/zh-tw/start/');
    const docs = header.getByRole('link', { name: /使用文件/ });
    await expect(docs).toHaveAttribute('href', '/zh-tw/docs/');
    await expect(docs).not.toHaveAttribute('target');
    await expect(header.getByRole('link', { name: 'EN', exact: true })).toHaveAttribute('href', '/');
  });

  test('language switch preserves the equivalent route', async ({ page }) => {
    await page.goto('/start/');
    await page.locator('header').getByRole('link', { name: '繁中', exact: true }).click();
    await expect(page).toHaveURL(/\/zh-tw\/start\/(\?.*)?$/);
    await page.locator('header').getByRole('link', { name: 'EN', exact: true }).click();
    await expect(page).toHaveURL(/\/start\/(\?.*)?$/);
  });

  test('language switch on a doc sub-page keeps the doc page', async ({ page }) => {
    await page.goto('/docs/optional-features/');
    await page.locator('header').getByRole('link', { name: '繁中', exact: true }).click();
    await expect(page).toHaveURL(/\/zh-tw\/docs\/optional-features\/$/);
    await expect(page.locator('h1')).toHaveText('選配功能');
    await page.locator('header').getByRole('link', { name: 'EN', exact: true }).click();
    await expect(page).toHaveURL(/\/docs\/optional-features\/$/);
  });

  test('footer links', async ({ page }) => {
    await page.goto('/');
    const footer = page.locator('footer');
    await expect(footer).toContainText('MIT');
    await expect(footer).toContainText('Apache-2.0');
    const docs = footer.getByRole('link', { name: /Documentation/ });
    await expect(docs).toHaveAttribute('href', '/docs/');
    await expect(docs).not.toHaveAttribute('target');
    await expect(footer.getByRole('link', { name: /GitHub/ })).toHaveAttribute(
      'href',
      'https://github.com/WayneWu1017/handdown',
    );
  });

  test('hero links to start and #how', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByRole('link', { name: /Get started/ })).toHaveAttribute('href', '/start/');
    await expect(page.locator('main').getByRole('link', { name: 'How it works' })).toHaveAttribute(
      'href',
      '/#how',
    );
    await expect(page.locator('#how')).toBeAttached();
  });

  test('home benchmark summary links to the localized benchmark routes', async ({ page }) => {
    await page.goto('/');
    await expect(page.getByRole('link', { name: /Explore the benchmarks/ })).toBeVisible();
    await expect(page.locator('a[href*="#field"]')).toHaveAttribute('href', /\/benchmarks\/#field$/);
    await expect(page.locator('a[href*="#cloud"]')).toHaveAttribute('href', /\/benchmarks\/#cloud$/);
    await page.goto('/zh-tw/');
    await expect(page.getByRole('link', { name: /探索所有實測/ })).toBeVisible();
    await expect(page.locator('a[href*="#field"]')).toHaveAttribute('href', /\/zh-tw\/benchmarks\/#field$/);
    await expect(page.locator('a[href*="#cloud"]')).toHaveAttribute('href', /\/zh-tw\/benchmarks\/#cloud$/);
  });

  test('benchmark summary counts derive from public data', async ({ page }) => {
    await page.goto('/');
    // field-tests.json: 35 batches, 188 tasks; the three figures come from the plan-flow report
    await expect(page.locator('main')).toContainText('188');
    await expect(page.locator('.bench__stat-value')).toHaveText(['75%', '25–28%', '2–3×']);
    await expect(page.locator('main')).toContainText('186 of 188');
    await expect(page.locator('main')).toContainText('the cloud agent helped with 78 of the 92 delivered tasks');
    await page.goto('/zh-tw/');
    await expect(page.locator('main')).toContainText('188 項任務');
    await expect(page.locator('main')).toContainText('186 項');
    await expect(page.locator('.bench__stat-value')).toHaveText(['75%', '25–28%', '2–3×']);
    await expect(page.locator('main')).toContainText('92 項交付中，有 78 項經過雲端助理');
  });

  test('slogan stays English in both locales and h1 describes the product', async ({ page }) => {
    await page.goto('/');
    await expect(page.locator('.hero__slogan')).toContainText('Think in the cloud.');
    await expect(page.locator('.hero__slogan')).toContainText('Hand the coding down.');
    await expect(page.locator('h1')).toHaveCount(1);
    await expect(page.locator('h1')).toContainText(/local LLM/i);
    await expect(page.locator('h1')).toContainText(/MCP/i);
    await expect(page.locator('.hero__lead')).toContainText(/reduce cloud usage/i);

    await page.goto('/zh-tw/');
    await expect(page.locator('.hero__slogan')).toContainText('Think in the cloud.');
    await expect(page.locator('.hero__slogan')).toContainText('Hand the coding down.');
    await expect(page.locator('h1')).toHaveCount(1);
    await expect(page.locator('h1')).toContainText(/地端 LLM/);
    await expect(page.locator('h1')).toContainText(/MCP/);
    await expect(page.locator('.hero__lead')).toContainText(/減少雲端用量/);
  });

  test('mobile menu opens, is accessible and closes on Escape', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto('/');
    const toggle = page.locator('#nav-toggle');
    const nav = page.locator('#site-nav');
    await expect(toggle).toBeVisible();
    await expect(toggle).toHaveAttribute('aria-expanded', 'false');
    await expect(nav).toBeHidden();
    await toggle.click();
    await expect(toggle).toHaveAttribute('aria-expanded', 'true');
    await expect(nav).toBeVisible();
    await expect(nav.getByRole('link', { name: 'Quick start' })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(toggle).toHaveAttribute('aria-expanded', 'false');
    await expect(nav).toBeHidden();
    // Reopens and closes on link navigation too
    await toggle.click();
    await expect(nav).toBeVisible();
  });
});

test.describe('install pages', () => {
  test('default state shows Windows instructions in both locales', async ({ page }) => {
    await page.goto('/start/');
    await expect(page.locator('html')).toHaveAttribute('lang', 'en');
    await expect(page.getByRole('heading', { name: 'Your first handoff' })).toBeVisible();
    await expect(page.locator('body')).toContainText('Windows x86_64');
    await expect(page.locator('body')).toContainText('PowerShell');
    await expect(page.locator('body')).toContainText(
      'irm https://github.com/WayneWu1017/handdown/releases/latest/download/handdown-installer.ps1 | iex',
    );

    await page.goto('/zh-tw/start/');
    await expect(page.getByRole('heading', { name: '第一次委派' })).toBeVisible();
    await expect(page.locator('body')).toContainText('PowerShell');
  });

  test('commands are exact one-liners without "$"', async ({ page }) => {
    await page.goto('/start/');
    await expect(page.locator('body')).toContainText(
      'irm https://github.com/WayneWu1017/handdown/releases/latest/download/handdown-installer.ps1 | iex',
    );
    await expect(page.locator('body')).toContainText('handdown config');
    await expect(page.locator('body')).toContainText('handdown init --local');
    const allCode = await page.locator('code').allTextContents();
    for (const text of allCode) {
      expect(text.startsWith('$')).toBe(false);
    }
  });

  test('OS switch updates instructions, requirements and URL, keeping language', async ({ page }) => {
    await page.goto('/start/');
    await page.getByRole('button', {name: 'Linux'}).click();
    await expect(page.locator('[data-os-variant="linux"]')).toBeVisible();
    await expect(page.locator('[data-os-variant="windows"]')).toBeHidden();
    await expect(page.locator('.req__list li:visible').first()).toHaveText('Linux x86_64');
    await expect(page).toHaveURL(/\/start\/\?os=linux/);
    await expect(page.locator('body')).toContainText(
      'curl -fsSL https://github.com/WayneWu1017/handdown/releases/latest/download/handdown-installer.sh | sh',
    );
    await expect(page.locator('body')).toContainText('Linux x86_64');
    await expect(page.locator('body')).toContainText('curl + sh');

    // Language switch keeps ?os=linux
    await page.locator('header').getByRole('link', { name: '繁中', exact: true }).click();
    await expect(page).toHaveURL(/\/zh-tw\/start\/\?os=linux/);
    await expect(page.locator('body')).toContainText('curl -fsSL');

    // Deep link into the localized page
    await page.goto('/zh-tw/start/?os=linux');
    await expect(page.locator('body')).toContainText(
      'curl -fsSL https://github.com/WayneWu1017/handdown/releases/latest/download/handdown-installer.sh | sh',
    );
  });

  test('copy button copies the exact command via mocked clipboard', async ({ page, context }) => {
    await context.addInitScript(() => {
      let value = '';
      Object.defineProperty(navigator, 'clipboard', {value: {
        writeText: async (text: string) => { value = text; },
        readText: async () => value,
      }});
    });
    await page.goto('/start/');
    const copyButtons = page.getByRole('button', { name: /copy command/i });
    await copyButtons.first().click();
    await expect(page.locator('[aria-live]').first()).toContainText(/copied to clipboard/i);
    const installer = await page.evaluate(() => navigator.clipboard.readText());
    expect(installer).toBe('irm https://github.com/WayneWu1017/handdown/releases/latest/download/handdown-installer.ps1 | iex');
    await page.getByRole('button', {name: 'Linux'}).click();
    await copyButtons.first().click();
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(
      'curl -fsSL https://github.com/WayneWu1017/handdown/releases/latest/download/handdown-installer.sh | sh',
    );
    expect(installer).not.toContain('$');

    // Every copy button produces a non-empty exact command
    const count = await copyButtons.count();
    for (let i = 0; i < count; i++) {
      await copyButtons.nth(i).click();
      const text = await page.evaluate(() => navigator.clipboard.readText());
      expect(text.length).toBeGreaterThan(0);
      expect(text.startsWith('$')).toBe(false);
    }

    // Localized success message
    await page.goto('/zh-tw/start/');
    await page.getByRole('button', { name: /複製指令/ }).first().click();
    await expect(page.locator('[aria-live]').first()).toContainText('已複製到剪貼簿');
  });

  const AGENT_SENTENCES = {
    en: 'Set up handdown with me by following https://raw.githubusercontent.com/WayneWu1017/handdown/main/docs/setup-with-agent.md',
    'zh-tw': '照 https://raw.githubusercontent.com/WayneWu1017/handdown/main/docs/setup-with-agent.zh-TW.md 幫我設定 handdown',
  };

  test('the agent setup box shows the exact sentence, guides and copy button in both locales', async ({
    page,
    context,
  }) => {
    await context.addInitScript(() => {
      let value = '';
      Object.defineProperty(navigator, 'clipboard', {
        value: {
          writeText: async (text: string) => { value = text; },
          readText: async () => value,
        },
      });
    });
    await page.goto('/start/');
    const box = page.locator('.agent-box');
    await expect(box.locator('.cmd__code')).toHaveText(AGENT_SENTENCES.en);
    const guide = box.getByRole('link', { name: /Read the agent setup guide/ });
    await expect(guide).toHaveAttribute(
      'href',
      'https://github.com/WayneWu1017/handdown/blob/main/docs/setup-with-agent.md',
    );
    await expect(guide).toHaveAttribute('target', '_blank');
    await expect(guide).toHaveAttribute('rel', 'noopener');
    // The manual steps have their own lead-in below the box.
    await expect(page.getByText('Or do it yourself:', { exact: true })).toBeVisible();
    await expect(box.locator('.cmd__copy')).toBeVisible();
    await box.locator('.cmd__copy').click();
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(AGENT_SENTENCES.en);

    await page.goto('/zh-tw/start/');
    const zhBox = page.locator('.agent-box');
    await expect(zhBox.locator('.cmd__code')).toHaveText(AGENT_SENTENCES['zh-tw']);
    const zhGuide = zhBox.getByRole('link', { name: /agent 設定指引/ });
    await expect(zhGuide).toHaveAttribute(
      'href',
      'https://github.com/WayneWu1017/handdown/blob/main/docs/setup-with-agent.zh-TW.md',
    );
    await expect(zhGuide).toHaveAttribute('target', '_blank');
    await expect(zhGuide).toHaveAttribute('rel', 'noopener');
    await expect(page.getByText('或自己做：', { exact: true })).toBeVisible();
    await zhBox.locator('.cmd__copy').click();
    expect(await page.evaluate(() => navigator.clipboard.readText())).toBe(AGENT_SENTENCES['zh-tw']);

    // The prompt button must not collide with the command copy buttons the
    // installer tests pick up as "copy command" / "複製指令".
    await page.goto('/start/');
    await expect(page.getByRole('button', { name: /copy command/i })).toHaveCount(4);
    await page.goto('/zh-tw/start/');
    await expect(page.getByRole('button', { name: /複製指令/ })).toHaveCount(4);
  });

  test('the agent sentence matches the README install sentence', () => {
    const readme = readFileSync(new URL('../../README.md', import.meta.url), 'utf8');
    const readmeZh = readFileSync(new URL('../../README.zh-TW.md', import.meta.url), 'utf8');
    expect(readme).toContain(AGENT_SENTENCES.en);
    expect(readmeZh).toContain(AGENT_SENTENCES['zh-tw']);
  });

  test('the agent prompt stays readable without JavaScript', async ({ browser, baseURL }) => {
    const page = await browser.newPage({ javaScriptEnabled: false, baseURL });
    for (const [path, sentence] of [
      ['/start/', AGENT_SENTENCES.en],
      ['/zh-tw/start/', AGENT_SENTENCES['zh-tw']],
    ] as const) {
      await page.goto(path);
      await expect(page.locator('.agent-box .cmd__code')).toHaveText(sentence);
    }
    await page.close();
  });

  test('copy reports failure in an aria-live region when the clipboard is unavailable', async ({
    page,
  }) => {
    await page.addInitScript(() => {
      Object.defineProperty(navigator, 'clipboard', {
        value: undefined,
        configurable: true,
      });
    });
    await page.goto('/start/');
    await page.getByRole('button', { name: /copy command/i }).first().click();
    const status = page.locator('[aria-live]').first();
    await expect(status).toHaveAttribute('aria-live', 'polite');
    await expect(status).toContainText(/could not copy/i);
  });

  test('commands remain readable without JavaScript', async ({ browser, baseURL }) => {
    const page = await browser.newPage({javaScriptEnabled: false, baseURL});
    for (const path of ['/start/', '/zh-tw/start/']) {
      await page.goto(path);
      for (const os of ['windows','linux']) {
        await expect(page.locator('[data-os-variant="' + os + '"]')).toBeVisible();
      }
      await expect(page.getByText('handdown config', {exact: true})).toBeVisible();
      await expect(page.getByText('handdown init --local', {exact: true})).toBeVisible();
    }
    await page.close();
  });

  test('requirements aside and config guide link', async ({ page }) => {
    await page.goto('/start/');
    const aside = page.locator('.req');
    await expect(aside).toContainText(/REQUIREMENTS|環境需求/);
    await expect(aside).toContainText('Claude Code, Codex or Antigravity');
    const otherServers = aside.getByRole('link', { name: /Other model servers/ });
    await expect(otherServers).toHaveAttribute('href', '/docs/#connecting-other-servers');
    await expect(otherServers).not.toHaveAttribute('target');
    const guide = page.getByRole('link', { name: /Read the configuration guide/ });
    await expect(guide).toHaveAttribute('href', '/docs/');
    await expect(guide).not.toHaveAttribute('target');

    await page.goto('/zh-tw/start/');
    await expect(
      page.locator('.req').getByRole('link', { name: /其他模型伺服器/ }),
    ).toHaveAttribute('href', '/zh-tw/docs/#接其他-server');
    await expect(page.getByRole('link', { name: /閱讀完整設定指南/ })).toHaveAttribute(
      'href',
      '/zh-tw/docs/',
    );
  });
});

test.describe('docs pages', () => {
  const cases = [
    {
      path: '/docs/',
      anchor: 'connecting-other-servers',
      page: 'Usage guide',
      source: 'https://github.com/WayneWu1017/handdown/blob/main/docs/usage.md',
      sourceLabel: 'View source on GitHub',
    },
    {
      path: '/docs/reference/',
      anchor: 'tools-offered-to-the-cloud-agent',
      page: 'Reference',
      source: 'https://github.com/WayneWu1017/handdown/blob/main/docs/reference.md',
      sourceLabel: 'View source on GitHub',
    },
    {
      path: '/docs/optional-features/',
      anchor: 'web-search-optional',
      page: 'Optional features',
      source: 'https://github.com/WayneWu1017/handdown/blob/main/docs/optional-features.md',
      sourceLabel: 'View source on GitHub',
    },
    {
      path: '/zh-tw/docs/',
      anchor: '接其他-server',
      page: '使用說明',
      source: 'https://github.com/WayneWu1017/handdown/blob/main/docs/usage.zh-TW.md',
      sourceLabel: '在 GitHub 查看原始檔',
    },
    {
      path: '/zh-tw/docs/reference/',
      anchor: '提供給雲端-agent-的工具',
      page: '參考資料',
      source: 'https://github.com/WayneWu1017/handdown/blob/main/docs/reference.zh-TW.md',
      sourceLabel: '在 GitHub 查看原始檔',
    },
    {
      path: '/zh-tw/docs/optional-features/',
      anchor: '上網搜尋選配',
      page: '選配功能',
      source: 'https://github.com/WayneWu1017/handdown/blob/main/docs/optional-features.zh-TW.md',
      sourceLabel: '在 GitHub 查看原始檔',
    },
  ];

  for (const { path, anchor, page, source, sourceLabel } of cases) {
    const zh = path.startsWith('/zh-tw');
    test(`${path} renders the hosted doc page`, async ({ page: p }) => {
      const response = await p.goto(path);
      expect(response?.status()).toBe(200);
      await expect(p.locator('h1')).toHaveCount(1);
      await expect(p.locator('h1')).toHaveText(page);
      await expect(p.locator(`h2#${anchor}`)).toBeVisible();
      const sourceLink = p.getByRole('link', { name: new RegExp(sourceLabel) });
      await expect(sourceLink).toHaveAttribute('href', source);
      await expect(sourceLink).toHaveAttribute('target', '_blank');
      await expect(sourceLink).toHaveAttribute('rel', 'noopener');

      const hrefs = await p.locator('article a').evaluateAll((links) =>
        links.map((link) => link.getAttribute('href') ?? ''),
      );
      for (const href of hrefs) {
        expect(href.startsWith('../'), `unrewritten parent link: ${href}`).toBe(false);
        expect(href.startsWith('reports/'), `unrewritten report link: ${href}`).toBe(false);
        // Every sibling doc markdown link becomes a site path, keeping its anchor.
        const docLink = href.match(/^(usage|reference|optional-features)(\.zh-TW)?\.md(#.*)?$/);
        expect(docLink, `unrewritten doc link: ${href}`).toBeNull();
        // Internal links keep the page's own language (GitHub links may mention either).
        expect(
          href.startsWith('/zh-tw/') && !zh,
          `wrong-language doc link on ${path}: ${href}`,
        ).toBe(false);
      }
      // The language switcher line never reaches the page.
      await expect(p.locator('article').getByText(zh ? 'English' : '繁體中文', { exact: true })).toHaveCount(0);
    });
  }

  const navCases = [
    { path: '/docs/', current: 'Usage', currentHref: '/docs/', other: 'Reference', otherHref: '/docs/reference/' },
    {
      path: '/docs/reference/',
      current: 'Reference',
      currentHref: '/docs/reference/',
      other: 'Usage',
      otherHref: '/docs/',
    },
    {
      path: '/docs/optional-features/',
      current: 'Optional features',
      currentHref: '/docs/optional-features/',
      other: 'Usage',
      otherHref: '/docs/',
    },
    {
      path: '/zh-tw/docs/',
      current: '使用說明',
      currentHref: '/zh-tw/docs/',
      other: '參考資料',
      otherHref: '/zh-tw/docs/reference/',
    },
    {
      path: '/zh-tw/docs/reference/',
      current: '參考資料',
      currentHref: '/zh-tw/docs/reference/',
      other: '使用說明',
      otherHref: '/zh-tw/docs/',
    },
    {
      path: '/zh-tw/docs/optional-features/',
      current: '選配功能',
      currentHref: '/zh-tw/docs/optional-features/',
      other: '使用說明',
      otherHref: '/zh-tw/docs/',
    },
  ];

  for (const { path, current, currentHref, other, otherHref } of navCases) {
    test(`${path} shows the doc navigation with the current page marked`, async ({ page }) => {
      await page.setViewportSize({ width: 320, height: 700 });
      await page.goto(path);
      const nav = page.locator('.docs-tabs');
      await expect(nav).toBeVisible();
      await expect(nav.getByRole('link')).toHaveCount(3);
      const currentLink = nav.getByRole('link', { name: current, exact: true });
      await expect(currentLink).toHaveAttribute('aria-current', 'page');
      await expect(currentLink).toHaveAttribute('href', currentHref);
      // Navigating with the tabs keeps the language.
      await nav.getByRole('link', { name: other, exact: true }).click();
      await expect(page).toHaveURL(new RegExp(otherHref.replace(/[.*+?^${}()|[\]\\]/g, '\\$&') + '$'));
      // Phone width: no horizontal overflow from the tab row.
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
      );
      expect(overflow, 'page must not overflow horizontally').toBeLessThanOrEqual(1);
    });
  }

  test('every internal anchor on the six doc pages exists on the target page', async ({ page }) => {
    const docPaths = [
      '/docs/',
      '/docs/reference/',
      '/docs/optional-features/',
      '/zh-tw/docs/',
      '/zh-tw/docs/reference/',
      '/zh-tw/docs/optional-features/',
    ];
    let checked = 0;
    let checkedChineseCrossPage = false;
    for (const path of docPaths) {
      await page.goto(path);
      const hrefs = await page.locator('article a').evaluateAll((links) =>
        links.map((link) => link.getAttribute('href') ?? ''),
      );
      // Same-page anchors first: checking a cross-page link navigates away.
      for (const href of hrefs) {
        if (!href.startsWith('#')) continue;
        const id = decodeURIComponent(href.slice(1));
        expect(
          await page.locator(`[id="${id.replace(/"/g, '\\"')}"]`).count(),
          `missing same-page anchor ${id} on ${path}`,
        ).toBeGreaterThan(0);
        checked += 1;
      }
      for (const href of hrefs) {
        // Only internal links (site path) can be checked here;
        // absolute URLs point outside the site.
        if (!href.startsWith('/')) continue;
        const hashAt = href.indexOf('#');
        const target = hashAt === -1 ? href : href.slice(0, hashAt);
        const id = hashAt === -1 ? '' : decodeURIComponent(href.slice(hashAt + 1));
        expect(docPaths, `internal link target is not a doc page on ${path}: ${href}`).toContain(target);
        if (id) {
          await page.goto(target);
          expect(
            await page.locator(`[id="${id.replace(/"/g, '\\"')}"]`).count(),
            `missing anchor ${id} at ${target} (link from ${path})`,
          ).toBeGreaterThan(0);
          if (path.startsWith('/zh-tw') && target !== path) checkedChineseCrossPage = true;
          checked += 1;
        }
      }
    }
    // The usage zh-TW page links 設定細節 on the reference page and 上網搜尋選配
    // on the optional-features page, percent-encoded; both are checked above.
    expect(checkedChineseCrossPage).toBe(true);
    expect(checked).toBeGreaterThanOrEqual(6);
  });
});

test.describe('token savings guide', () => {
  const cases = [
    {
      path: '/guides/reduce-claude-code-token-usage/',
      benchmarkPath: '/benchmarks/',
      h1: 'How to Reduce Claude Code Token Usage with a Local LLM',
      title: /reduce Claude Code token usage/i,
      description: /reduce Claude Code token usage/i,
      start: '/start/',
      docs: '/docs/',
      paired: '/benchmarks/paired/',
      models: '/benchmarks/models/',
      scaleTitle: 'Size changes the payoff',
      latestTableTitle: 'Latest experiment: per-task breakdown',
    },
    {
      path: '/zh-tw/guides/reduce-claude-code-token-usage/',
      benchmarkPath: '/zh-tw/benchmarks/',
      h1: '如何用本地端 LLM 減少 Claude Code Token 用量（實測數據分析）',
      title: /減少 Claude Code Token 用量/,
      description: /減少 Claude Code Token 用量/,
      start: '/zh-tw/start/',
      docs: '/zh-tw/docs/',
      paired: '/zh-tw/benchmarks/paired/',
      models: '/zh-tw/benchmarks/models/',
      scaleTitle: '任務規模決定省幅',
      latestTableTitle: '最新實驗：逐題拆解',
    },
  ];

  for (const { path, benchmarkPath, h1, title, description, start, docs, paired, models, scaleTitle, latestTableTitle } of cases) {
    test(`${path} renders measured guidance and structured data`, async ({ page }) => {
      const response = await page.goto(path);
      expect(response?.status()).toBe(200);
      await expect(page.locator('h1')).toHaveCount(1);
      await expect(page.locator('h1')).toHaveText(h1);
      await expect(page).toHaveTitle(title);
      await expect(page.locator('meta[name="description"]')).toHaveAttribute('content', description);

      const jsonLd = page.locator('script[type="application/ld+json"]');
      await expect(jsonLd).toHaveCount(1);
      const data = JSON.parse(await jsonLd.innerHTML());
      expect(data['@context']).toBe('https://schema.org');
      expect(data['@type']).toBe('TechArticle');
      expect(data.headline).toBe(h1);
      expect(data.url).toBe(`https://handdown.dev${path}`);
      expect(data.mainEntityOfPage).toBe(data.url);
      expect(data.about['@id']).toBe('https://handdown.dev/#software');

      const main = page.locator('main');
      for (const figure of ['27.2%', '50.1%', '38.0%', '65.0%', '66.5%', '81.0%', '80.4%', '27%–42%', '4,675', '5,689', '2,070']) {
        await expect(main).toContainText(figure);
      }
      await expect(main.getByRole('heading', { name: scaleTitle, exact: true })).toBeVisible();
      await expect(main.getByRole('heading', { name: latestTableTitle, exact: true })).toBeVisible();
      await expect(main.locator('[data-guide-section="latest"]')).toContainText('2026-12-23');
      await expect(main.locator('[data-guide-section="latest"]')).not.toContainText('Dec 18 paired batch');
      const experimentRows = main.locator('[data-guide-section="experiments"] tbody tr');
      await expect(experimentRows).toHaveCount(9);
      expect(await experimentRows.evaluateAll((rows) => rows.map((row) => row.getAttribute('data-experiment')))).toEqual([
        'private-projects-sonnet-5-5', 'private-projects-sonnet-5-6', 'mistral', 'two-models', 'two-models', 'paired', 'pilot', 'rerun', 'initial',
      ]);
      for (const id of ['initial', 'rerun', 'pilot', 'paired', 'two-models', 'mistral']) {
        await expect(main.locator(`[data-guide-section="experiments"] [data-experiment="${id}"]`)).toHaveCount(id === 'two-models' ? 2 : 1);
      }
      await expect(main.locator('[data-guide-section="experiments"] [data-experiment="two-models"][data-arm="Muse"]')).toContainText('65.0%');
      await expect(main.locator('[data-guide-section="experiments"] [data-experiment="two-models"][data-arm="Qwen4"]')).toContainText('66.5%');
      await expect(main.locator('[data-guide-section="experiments"] [data-experiment="mistral"]')).toContainText('66.0%');
      const latestRows = main.locator('[data-guide-section="latest"] tbody tr');
      await expect(latestRows).toHaveCount(13);
      expect(await latestRows.evaluateAll((rows) => rows.map((row) => row.getAttribute('data-task')))).toEqual([
        'T1', 'T3', 'T4', 'T5', 'T6', 'T7', 'T8', 'W1', 'W2', 'W3', 'W4', 'W5', 'W6',
      ]);
      await expect(latestRows.first().locator('th')).toContainText('T1');
      await expect(latestRows.first()).toContainText('178,917');
      await expect(latestRows.first()).toContainText('113,875');
      await expect(latestRows.first()).toContainText('−36.4%');
      await expect(latestRows.first()).toContainText('138,673');
      await expect(main.locator('[data-guide-section="latest"] [data-task="T4"]')).toContainText('+7.4%');
      await expect(main.locator('[data-guide-section="latest"] [data-task="T4"]')).toContainText('+13.9%');
      await expect(main.locator('[data-guide-section="latest"] [data-task="W2"]')).toContainText('−90.8%');
      await expect(main.locator('[data-guide-section="latest"] [data-task="W5"]')).toContainText('−90.1%');
      await expect(main.locator('[data-guide-section="latest"] tfoot')).toContainText('4,158,458');
      await expect(main.locator('[data-guide-section="latest"] tfoot')).toContainText('1,456,061');
      await expect(main.locator('[data-guide-section="latest"] tfoot')).toContainText('1,393,635');
      await expect(main.locator('[data-guide-section="latest"] tfoot')).toContainText('−65.0%');
      await expect(main.locator('[data-guide-section="latest"] tfoot')).toContainText('−66.5%');
      // The later Mistral run is a third column of the same experiment.
      await expect(main.locator('[data-guide-section="latest"] tfoot td[data-arm="A-MI"]')).toContainText('1,413,821');
      await expect(main.locator('[data-guide-section="latest"] tfoot td[data-arm="A-MI"]')).toContainText('−66.0%');
      const width = page.viewportSize()?.width ?? 1440;
      if (width >= 900) {
        const desktopBox = await main.locator('[data-guide-section="latest"] [data-scroll-wrap]').evaluate((el) => ({
          scrollWidth: el.scrollWidth,
          clientWidth: el.clientWidth,
        }));
        expect(desktopBox.scrollWidth).toBeLessThanOrEqual(desktopBox.clientWidth);
        const qwenHeader = main.locator('[data-guide-section="latest"] thead th[data-arm="A-Q"]');
        await qwenHeader.scrollIntoViewIfNeeded();
        await expect(qwenHeader).toBeInViewport();
      } else {
        await expect(main.locator('[data-guide-section="latest"] [data-scroll-hint]')).toBeVisible();
      }
      for (const href of [start, docs, paired, models]) {
        await expect(main.locator(`.guide__links a[href="${href}"]`)).toHaveCount(1);
      }

      await page.goto(benchmarkPath);
      await expect(page.locator(`main a[href="${path}"]`)).toHaveCount(1);
    });
  }
});

test.describe('layout', () => {
  for (const { width, height } of VIEWPORTS) {
    test(`no horizontal overflow at ${width}px`, async ({ page }) => {
      await page.setViewportSize({ width, height });
      for (const path of [...ALL_ROUTES, '/no-such-page/']) {
        await page.goto(path);
        await expectNoOverflow(page);
      }
    });

    test(`benchmark stat values do not overlap descriptions at ${width}px`, async ({ page }) => {
      await page.setViewportSize({ width, height });
      for (const path of ['/', '/zh-tw/']) {
        await page.goto(path);
        await page.evaluate(() => document.fonts.ready);
        const rows = await page.locator('.bench__stat').evaluateAll((els) =>
          els.map((row) => {
            const val = row.querySelector('.bench__stat-value') as HTMLElement;
            const body = row.querySelector('.bench__stat-body') as HTMLElement;
            const icon = row.querySelector('img') as HTMLElement;
            const vr = val.getBoundingClientRect();
            const br = body.getBoundingClientRect();
            const ir = icon.getBoundingClientRect();
            return {
              scrollWidth: val.scrollWidth,
              clientWidth: val.clientWidth,
              valToBodyGap: br.left - vr.right,
              bodyToIconGap: ir.left - br.right,
              bodyLeft: br.left,
            };
          }),
        );
        expect(rows).toHaveLength(3);
        for (const r of rows) {
          expect(r.scrollWidth).toBeLessThanOrEqual(r.clientWidth);
          expect(r.valToBodyGap).toBeGreaterThanOrEqual(8);
          expect(r.bodyToIconGap).toBeGreaterThanOrEqual(8);
          expect(Math.abs(r.bodyLeft - rows[0].bodyLeft)).toBeLessThanOrEqual(1);
        }
      }
    });
  }
});

test.describe('demo', () => {
  for (const [path, suffix] of [['/', ''], ['/zh-tw/', '.zh-TW']]) {
    test(`${path} shows the demo, and a still image for reduced motion`, async ({ page }) => {
      const demo = page.locator(`img[src="/demo/demo${suffix}.gif"]`);
      await page.goto(path);
      await expect(demo).toHaveAttribute('alt', /\S/);
      await demo.scrollIntoViewIfNeeded();
      const shown = () => demo.evaluate((img: HTMLImageElement) => new URL(img.currentSrc).pathname);
      await expect.poll(shown).toBe(`/demo/demo${suffix}.gif`);
      await page.emulateMedia({ reducedMotion: 'reduce' });
      await expect.poll(shown).toBe(`/demo/demo-poster${suffix}.png`);

      // Reduced motion: the visitor can still start it, and stop it again.
      const button = page.locator('.demo__toggle');
      await button.click();
      await expect.poll(shown).toBe(`/demo/demo${suffix}.gif`);
      await button.click();
      await expect.poll(shown).toBe(`/demo/demo-poster${suffix}.png`);

      await page.emulateMedia({ reducedMotion: 'no-preference' });
      await expect(button).toBeHidden();
    });
  }
});
