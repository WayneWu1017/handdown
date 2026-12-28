import { test, expect, type Page } from '@playwright/test';

const REPO = 'https://github.com/WayneWu1017/handdown';

const EN_INDEX = '/benchmarks/';
const ZH_INDEX = '/zh-tw/benchmarks/';
const EN_PAIRED = '/benchmarks/paired/';
const ZH_PAIRED = '/zh-tw/benchmarks/paired/';
const EN_MODELS = '/benchmarks/models/';
const ZH_MODELS = '/zh-tw/benchmarks/models/';
const EN_GUIDE = '/guides/reduce-claude-code-token-usage/';
const ZH_GUIDE = '/zh-tw/guides/reduce-claude-code-token-usage/';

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

test.describe('benchmarks index — data checks', () => {
  test('field section shows counts derived from field-tests.json (EN)', async ({ page }) => {
    await page.goto(EN_INDEX);
    const main = page.locator('main');
    await expect(main).toContainText('35 FIELD REPORTS');
    await expect(main).toContainText('131 / 188');
    await expect(main).toContainText('186 / 188');
    await expect(main).toContainText('55 / 57');
    await expect(main).toContainText('27 of them are recorded as needing cloud help.');
    await expect(main).toContainText(
      'The other 28 come from earlier reports reviewed afterwards, which could not tell whether the cloud helped.',
    );
    await expect(main).toContainText(
      'These reports have no cloud-only control, so they cannot measure cloud savings.',
    );
    // Progress bars reflect the same ratios.
    await expect(main.locator('.bm-bar').first()).toContainText('131 / 188');
    await expect(main.locator('.bm-bar').nth(1)).toContainText('186 / 188');
  });

  test('field section shows the same counts in Chinese (繁中)', async ({ page }) => {
    await page.goto(ZH_INDEX);
    const main = page.locator('main');
    await expect(main).toContainText('35 批現場實測');
    await expect(main).toContainText('131 / 188');
    await expect(main).toContainText('186 / 188');
    await expect(main).toContainText('55 / 57');
    await expect(main).toContainText('其中 27 項有雲端協助的紀錄');
    await expect(main).toContainText('另 28 項出自早期批次，是事後補判，無法確認雲端是否幫過忙。');
    await expect(main).toContainText('無法估算節省率');
  });

  test('eight cloud comparisons render JSON pair and multi-arm data', async ({ page }) => {
    await page.goto(EN_INDEX);
    const rows = page.locator('.bm-row');
    await expect(rows).toHaveCount(8);
    const pairRows = page.locator('.bm-row:not(.bm-row--multi)');
    expect(await rows.evaluateAll((items) => items.map((item) => item.getAttribute('data-experiment')))).toEqual([
      'private-projects-sonnet-5-5', 'private-projects-sonnet-5-6', 'mistral', 'two-models', 'paired', 'pilot', 'rerun', 'initial',
    ]);
    expect(await pairRows.locator('.bm-row__pct').allTextContents()).toEqual([
      '−45.5%', '−7.0%', '−27.2%', '−50.1%', '−33.6%', '−29.0%',
    ]);
    expect(await pairRows.locator('.bm-row__time').allTextContents()).toEqual([
      '2.7×', '3.0×', '2.7×', '2.3×', '2.5×', '4.5×',
    ]);
    await expect(page.locator('main')).toContainText('8 CLOUD COMPARISONS');

    const mistral = page.locator('[data-experiment="mistral"] [data-model="mistral-5-nano-preview-mxfp4"]');
    await expect(mistral).toContainText('Mistral');
    await expect(mistral.locator('.bm-row__pct')).toHaveText('−66.0%');
    await expect(mistral.locator('.bm-row__time')).toHaveText('3.7×');

    const multi = page.locator('[data-experiment="two-models"]');
    await expect(multi.locator('time')).toHaveText('Dec 23, 2026');
    await expect(multi.locator('.bm-row__name')).toHaveText('Three arms');
    await expect(multi.locator('.bm-row__summary')).toContainText('All arms passed acceptance');
    const muse = multi.locator('[data-model="muse-glimmer-nvfp4"]');
    await expect(muse).toContainText('Muse');
    await expect(muse.locator('.bm-row__pct')).toHaveText('−65.0%');
    await expect(muse.locator('.bm-row__time')).toHaveText('2.3×');
    const qwen = multi.locator('[data-model="qwen4-nvfp4"]');
    await expect(qwen).toContainText('Qwen4');
    await expect(qwen.locator('.bm-row__pct')).toHaveText('−66.5%');
    await expect(qwen.locator('.bm-row__time')).toHaveText('2.7×');
  });

  test('multi-arm metrics stay localized and pair lead uses pair-only ratios', async ({ page }) => {
    await page.goto(EN_INDEX);
    await expect(page.locator('.bm-cloud__lede')).toContainText(
      'Delegation took longer in all 6 pair comparisons: 2.3 to 4.5 times as long as cloud only.',
    );
    await page.goto(ZH_INDEX);
    const rows = page.locator('.bm-row');
    await expect(rows).toHaveCount(8);
    await expect(page.locator('[data-experiment="initial"] time')).toHaveText('2026-12-15');
    await expect(page.locator('[data-experiment="two-models"] time')).toHaveText('2026-12-23');
    await expect(page.locator('[data-experiment="two-models"] [data-model="muse-glimmer-nvfp4"] .bm-row__pct')).toHaveText('−65.0%');
    await expect(page.locator('[data-experiment="two-models"] [data-model="muse-glimmer-nvfp4"] .bm-row__time')).toHaveText('2.3 倍');
    await expect(page.locator('[data-experiment="two-models"] [data-model="qwen4-nvfp4"] .bm-row__pct')).toHaveText('−66.5%');
    await expect(page.locator('[data-experiment="two-models"] [data-model="qwen4-nvfp4"] .bm-row__time')).toHaveText('2.7 倍');
    await expect(page.locator('.bm-cloud__lede')).toContainText('6 組雙組對照的委派耗時都比純雲端長，是 2.3 到 4.5 倍。');
  });

  test('row sources link to GitHub, paired row links internally', async ({ page }) => {
    await page.goto(EN_INDEX);
    const rows = page.locator('.bm-row__link');
    await expect(rows.nth(0)).toHaveAttribute(
      'href',
      REPO + '/blob/main/docs/reports/en/ab-experiment/2026-12-28-private-projects-sonnet-5-5.md',
    );
    await expect(rows.nth(1)).toHaveAttribute(
      'href',
      REPO + '/blob/main/docs/reports/en/ab-experiment/2026-12-27-private-projects-sonnet-5-6.md',
    );
    await expect(rows.nth(2)).toHaveAttribute(
      'href',
      REPO + '/blob/main/docs/reports/en/ab-experiment/2026-12-23-mistral-5-nano.md',
    );
    await expect(rows.nth(3)).toHaveAttribute(
      'href',
      REPO + '/blob/main/docs/reports/en/ab-experiment/2026-12-23-cloud-vs-muse-vs-qwen4.md',
    );
    await expect(rows.nth(4)).toHaveAttribute('href', EN_PAIRED);
    await expect(rows.nth(5)).toHaveAttribute(
      'href',
      REPO + '/blob/main/docs/reports/en/ab-experiment/2026-12-18-pilot-private-projects.md',
    );
    await expect(rows.nth(6)).toHaveAttribute(
      'href',
      REPO + '/blob/main/docs/reports/en/ab-experiment/2026-12-15-rerun-v0.11.1.md',
    );
    await expect(rows.nth(7)).toHaveAttribute(
      'href',
      REPO + '/blob/main/docs/reports/en/ab-experiment/2026-12-15-delegation-vs-cloud-only.md',
    );
    for (const i of [0, 1, 2, 3, 5, 6, 7]) {
      await expect(rows.nth(i)).toHaveAttribute('target', '_blank');
    }
    await expect(rows.nth(4)).not.toHaveAttribute('target');

    await page.goto(ZH_INDEX);
    await expect(rows.nth(4)).toHaveAttribute('href', ZH_PAIRED);
    for (const i of [0, 1, 2, 3, 5, 6, 7]) {
      await expect(rows.nth(i)).toHaveAttribute('href', /^https:\/\/github\.com\/WayneWu1017\/handdown\/blob\/main\/docs\/reports\/ab-experiment\//);
    }
  });

  test('localized source strip links point at the right docs', async ({ page }) => {
    await page.goto(EN_INDEX);
    await expect(
      page.getByRole('link', { name: /Read all 35 field reports/ }),
    ).toHaveAttribute('href', REPO + '/blob/main/docs/reports/en/field/README.md');
    await expect(
      page.getByRole('link', { name: /Read the comparison reports/ }),
    ).toHaveAttribute('href', REPO + '/blob/main/docs/reports/en/ab-experiment/README.md');
    await expect(page.getByRole('link', { name: /Failure analysis/ })).toHaveAttribute(
      'href',
      REPO + '/blob/main/docs/benchmarks/failure-analysis.md',
    );
    await expect(page.getByRole('link', { name: /Methodology & data/ })).toHaveAttribute(
      'href',
      REPO + '/blob/main/docs/benchmarks/methodology.md',
    );

    await page.goto(ZH_INDEX);
    await expect(
      page.getByRole('link', { name: /查看 35 批現場實測/ }),
    ).toHaveAttribute('href', REPO + '/blob/main/docs/reports/field/README.md');
    await expect(
      page.getByRole('link', { name: /閱讀全部對照報告/ }),
    ).toHaveAttribute('href', REPO + '/blob/main/docs/reports/ab-experiment/README.md');
    await expect(page.getByRole('link', { name: /失敗案例分析/ })).toHaveAttribute(
      'href',
      REPO + '/blob/main/docs/benchmarks/failure-analysis.md',
    );
    await expect(page.getByRole('link', { name: /測量方法與原始資料/ })).toHaveAttribute(
      'href',
      REPO + '/blob/main/docs/benchmarks/methodology.md',
    );
  });

  test('intro links jump to the field and cloud sections', async ({ page }) => {
    await page.goto(EN_INDEX);
    await expect(page.locator('main .pill').first()).toHaveAttribute('href', '#field');
    await expect(page.locator('main .pill').nth(1)).toHaveAttribute('href', '#cloud');
    await expect(page.locator('#field')).toBeAttached();
    await expect(page.locator('#cloud')).toBeAttached();
    await page.locator('main .pill').first().click();
    await expect(page.locator('#field')).toBeInViewport();
  });

  test('home and index exclude model matrices and hardware content', async ({ page }) => {
    for (const path of ['/', EN_INDEX]) {
      await page.goto(path);
      const main = page.locator('main');
      for (const text of ['RTX 5060', 'RTX 5090', 'Flash-Next', 'Muse-Glimmer', 'hardware']) {
        await expect(main).not.toContainText(text);
      }
      await expect(main.locator('table')).toHaveCount(0);
    }
    for (const path of ['/zh-tw/', ZH_INDEX]) {
      await page.goto(path);
      const main = page.locator('main');
      for (const text of ['RTX 5060', 'RTX 5090', 'Flash-Next', 'Muse-Glimmer', '硬體']) {
        await expect(main).not.toContainText(text);
      }
      await expect(main.locator('table')).toHaveCount(0);
    }
  });

  test('further reading cards and documentation links stay localized', async ({ page }) => {
    const cases = [
      { path: EN_INDEX, models: EN_MODELS, guide: EN_GUIDE, failure: /Failure analysis/, method: /Methodology & data/ },
      { path: ZH_INDEX, models: ZH_MODELS, guide: ZH_GUIDE, failure: /失敗案例分析/, method: /測量方法與原始資料/ },
    ];
    for (const item of cases) {
      await page.goto(item.path);
      const cards = page.locator('.bm-strip__cards');
      await expect(cards.locator('a')).toHaveCount(2);
      await expect(cards.locator(`a[href="${item.models}"]`)).toHaveCount(1);
      await expect(cards.locator(`a[href="${item.guide}"]`)).toHaveCount(1);
      await expect(cards.locator('img[src="/next.svg"]')).toHaveCount(2);
      await expect(cards.locator('img[src="/info-link.svg"]')).toHaveCount(0);

      const docs = page.locator('.bm-strip__docs');
      const failure = docs.getByRole('link', { name: item.failure });
      const method = docs.getByRole('link', { name: item.method });
      await expect(failure).toHaveCount(1);
      await expect(failure).toHaveAttribute('href', REPO + '/blob/main/docs/benchmarks/failure-analysis.md');
      await expect(failure).toHaveAttribute('target', '_blank');
      await expect(failure.locator('img')).toHaveAttribute('src', '/info-link.svg');
      await expect(method).toHaveCount(1);
      await expect(method).toHaveAttribute('href', REPO + '/blob/main/docs/benchmarks/methodology.md');
      await expect(method).toHaveAttribute('target', '_blank');
      await expect(method.locator('img')).toHaveAttribute('src', '/info-link.svg');
    }
  });
});

test.describe('paired detail — data checks', () => {
  test('usage table sums both attempts per arm and matches the JSON totals', async ({ page }) => {
    await page.goto(EN_PAIRED);
    const table = page.locator('table[data-metric="tokens"]');
    const bodyRows = table.locator('tbody tr');
    await expect(bodyRows).toHaveCount(7);
    // Rows are in ascending task id order.
    const ids = await bodyRows.locator('.pd__task-id').allTextContents();
    expect(ids).toEqual(['T1', 'T3', 'T4', 'T5', 'T6', 'T7', 'T8']);
    expect(await bodyRows.locator('.pd__task-name').allTextContents()).toEqual([
      'Check route overrides', 'Migrate data and update caching', 'Build a frontend API client',
      'Add themes and localization', 'Build a metrics module', 'Supervise concurrent processes',
      'Add an API across files',
    ]);
    // Key per-task totals (both attempts summed), in ascending id order.
    const row = (task: string) => table.locator(`tbody tr[data-task="${task}"]`);
    await expect(row('T8')).toContainText('328,228');
    await expect(row('T8')).toContainText('107,079');
    await expect(row('T8')).toContainText('−67.4%');
    await expect(row('T5')).toContainText('220,753');
    await expect(row('T5')).toContainText('136,707');
    await expect(row('T5')).toContainText('−38.1%');
    await expect(row('T3')).toContainText('166,628');
    await expect(row('T3')).toContainText('122,304');
    await expect(row('T3')).toContainText('−26.6%');
    await expect(row('T6')).toContainText('172,300');
    await expect(row('T6')).toContainText('131,896');
    await expect(row('T6')).toContainText('−23.4%');
    await expect(row('T1')).toContainText('177,633');
    await expect(row('T1')).toContainText('159,235');
    await expect(row('T1')).toContainText('−10.4%');
    await expect(row('T7')).toContainText('203,658');
    await expect(row('T7')).toContainText('218,870');
    await expect(row('T7')).toContainText('+7.5%');
    await expect(row('T4')).toContainText('122,332');
    await expect(row('T4')).toContainText('136,967');
    await expect(row('T4')).toContainText('+12.0%');
    // Footer totals: 1,391,532 vs 1,013,058, −27.2%.
    const foot = table.locator('tfoot tr');
    await expect(foot).toContainText('1,391,532');
    await expect(foot).toContainText('1,013,058');
    await expect(foot).toContainText('−27.2%');
  });

  test('diverging bars follow the signed deltas with a centered zero axis', async ({ page }) => {
    await page.setViewportSize({width: 1440, height: 900});
    await page.goto(EN_PAIRED);
    const table = page.locator('table[data-metric="tokens"]');
    // T8 (largest negative delta) gets the widest bar, on the negative side.
    const t8 = table.locator('tbody tr[data-task="T8"] .pd__bar');
    await expect(t8).toHaveClass(/pd__bar--neg/);
    // T7 is positive (+7.5%) and must sit on the other side.
    const t7 = table.locator('tbody tr[data-task="T7"] .pd__bar');
    await expect(t7).toHaveClass(/pd__bar--pos/);
    // Bars are normalized to the max absolute delta (inline percentages, so
    // the check also holds on mobile where the bar column is display:none).
    const widthOf = (locator: ReturnType<typeof table.locator>) =>
      locator.evaluate((el) => parseFloat((el as HTMLElement).style.width));
    const t8Width = await widthOf(t8);
    const t7Width = await widthOf(t7);
    expect(t8Width).toBeGreaterThan(t7Width);
    expect(t8Width).toBeCloseTo(50, 1);
  });

  test('wall time table totals 1,658 vs 617 seconds with +1,041 s', async ({ page }) => {
    await page.goto(EN_PAIRED + '?metric=time');
    const table = page.locator('table[data-metric="time"]');
    await expect(table).toBeVisible();
    const foot = table.locator('tfoot tr');
    await expect(foot).toContainText('617 s');
    await expect(foot).toContainText('1,658 s');
    await expect(foot).toContainText('+1,041 s');
    // All seven tasks took longer with delegation.
    const changes = await table.locator('tbody .pd__td-pct').allTextContents();
    for (const change of changes) {
      expect(change.startsWith('+')).toBe(true);
    }
  });

  test('T8 share caveat is derived from the run data', async ({ page }) => {
    await page.goto(EN_PAIRED);
    const share = page.locator('.pd__share[data-metric-note="tokens"]');
    await expect(share).toContainText(
      'T8 accounted for 58.4% of the total savings. Excluding it brings the reduction from 27.2% to 14.8%.',
    );
    await page.goto(ZH_PAIRED);
    const shareZh = page.locator('.pd__share[data-metric-note="tokens"]');
    await expect(shareZh).toContainText('T8 占總節省量的 58.4%');
    await expect(shareZh).toContainText('從 27.2% 降為 14.8%');
  });

  test('methodology and raw data link to the original report', async ({ page }) => {
    await page.goto(EN_PAIRED);
    await expect(page.getByRole('link', { name: /Methodology and run data/ })).toHaveAttribute(
      'href',
      REPO + '/blob/main/docs/reports/en/ab-experiment/2026-12-18-rerun-adjacent-ab.md',
    );
    await page.goto(ZH_PAIRED);
    await expect(page.getByRole('link', { name: /計算方式與逐次紀錄/ })).toHaveAttribute(
      'href',
      REPO + '/blob/main/docs/reports/ab-experiment/2026-12-18-rerun-adjacent-ab.md',
    );
  });

  test('intro explains the paired scope and links back to the index', async ({ page }) => {
    await page.goto(EN_PAIRED);
    await expect(page.locator('h1')).toHaveText('Seven tasks, paired');
    await expect(page.locator('main')).toContainText(
      'It cannot isolate the effect of programming language.',
    );
    await expect(page.locator('main .pd__back')).toHaveAttribute('href', EN_INDEX);
    await page.goto(ZH_PAIRED);
    await expect(page.locator('h1')).toHaveText('七題相鄰重跑');
    await expect(page.locator('main')).toContainText('無法從這組結果判斷程式語言對用量或耗時的影響');
    await expect(page.locator('main .pd__back')).toHaveAttribute('href', ZH_INDEX);
  });
});

test.describe('paired detail — metric toggle', () => {
  test('toggle switches tables, updates the URL and stays keyboard accessible', async ({ page }) => {
    await page.goto(EN_PAIRED);
    const usage = page.getByRole('button', { name: 'Cloud usage' });
    const time = page.getByRole('button', { name: 'Wall time' });
    await expect(usage).toHaveAttribute('aria-pressed', 'true');
    await expect(time).toHaveAttribute('aria-pressed', 'false');
    await expect(page.locator('table[data-metric="tokens"]')).toBeVisible();
    await expect(page.locator('table[data-metric="time"]')).toBeHidden();

    await time.click();
    await expect(page).toHaveURL(/\?metric=time/);
    await expect(time).toHaveAttribute('aria-pressed', 'true');
    await expect(usage).toHaveAttribute('aria-pressed', 'false');
    await expect(page.locator('table[data-metric="time"]')).toBeVisible();
    await expect(page.locator('table[data-metric="tokens"]')).toBeHidden();
    const timeNote = page.locator('.pd__metric-note[data-metric-note="time"]');
    await expect(timeNote).toBeVisible();
    await expect(timeNote).toContainText(
      'All seven tasks took longer with delegation. Times include both runs for each workflow.',
    );

    // Back to usage clears the query parameter.
    await usage.click();
    await expect(page).toHaveURL(EN_PAIRED);
    await expect(page.locator('table[data-metric="tokens"]')).toBeVisible();
  });

  test('deep link ?metric=time selects the time table and the toggle state', async ({ page }) => {
    await page.goto(EN_PAIRED + '?metric=time');
    await expect(page.getByRole('button', { name: 'Wall time' })).toHaveAttribute(
      'aria-pressed',
      'true',
    );
    await expect(page.locator('table[data-metric="time"]')).toBeVisible();
    await expect(page.locator('table[data-metric="tokens"]')).toBeHidden();
    await page.goto(ZH_PAIRED + '?metric=time');
    await expect(page.getByRole('button', { name: '總耗時' })).toHaveAttribute('aria-pressed', 'true');
    await expect(page.locator('table[data-metric="time"]')).toBeVisible();
  });

  test('switching language preserves the selected metric', async ({ page }) => {
    await page.goto(EN_PAIRED + '?metric=time');
    await page
      .locator('header')
      .getByRole('link', { name: '繁中', exact: true })
      .click();
    await expect(page).toHaveURL(/\/zh-tw\/benchmarks\/paired\/\?metric=time/);
    await expect(page.locator('table[data-metric="time"]')).toBeVisible();
    await expect(page.getByRole('button', { name: '總耗時' })).toHaveAttribute('aria-pressed', 'true');

    await page
      .locator('header')
      .getByRole('link', { name: 'EN', exact: true })
      .click();
    await expect(page).toHaveURL(/\/benchmarks\/paired\/\?metric=time/);
    await expect(page.locator('table[data-metric="time"]')).toBeVisible();
  });

  test('both tables are present without JavaScript', async ({ browser, baseURL }) => {
    const page = await browser.newPage({ javaScriptEnabled: false, baseURL });
    for (const path of [EN_PAIRED, ZH_PAIRED]) {
      await page.goto(path);
      await expect(page.locator('table[data-metric="tokens"]')).toBeVisible();
      await expect(page.locator('table[data-metric="time"]')).toBeVisible();
      await expect(page.locator('.pd__legend')).toBeVisible();
      await expect(page.locator('table[data-metric="time"] tfoot')).toContainText('1,658 s');
    }
    await page.close();
  });
});

test.describe('model comparisons — bilingual studies and sources', () => {
  const cases = [
    {
      path: EN_MODELS,
      index: EN_INDEX,
      paired: EN_PAIRED,
      lang: 'en',
      h1: 'Which local model should I try?',
      starting: 'start with Qwen4-35B-A3B NVFP4 or UD-Q4_K_XL',
      suiteMeta: 'Dec 5–8, 2026',
      date: 'Dec 8, 2026',
      limitsMeta: 'Dec 22, 2026',
      separate: 'Do not merge these numbers with Section 02.',
      defaultMuseTime: '57.2 min',
      raised: '4/4 passed',
      calls: '171–317 calls',
      raisedTime: '45.6 min',
      raisedLimit: '600 tool calls',
      original: 'Original',
      noCloud: 'no cloud agent',
      defaultLimit: '120 tool calls',
      engineTakeaway: '29.6k Rust output tokens on Basalt versus 14.3k on Strata',
      report: REPO + '/blob/main/docs/reports/en/model-comparison/2026-12-22-muse-vs-qwen4-tool-limits.md',
      hardware: REPO + '/blob/main/docs/reports/en/hardware-profiles.md',
      reports: REPO + '/blob/main/docs/reports/en/model-comparison/README.md',
    },
    {
      path: ZH_MODELS,
      index: ZH_INDEX,
      paired: ZH_PAIRED,
      lang: 'zh-TW',
      h1: '哪個地端模型該先試？',
      starting: '先試 Qwen4-35B-A3B NVFP4 或 UD-Q4_K_XL',
      suiteMeta: '2026 年 12 月 5–8 日',
      date: '2026-12-08',
      limitsMeta: '2026 年 12 月 22 日',
      separate: '數字不要與 Section 02 合併。',
      defaultMuseTime: '57.2 分鐘',
      raised: '4/4 通過',
      calls: '171–317 次呼叫',
      raisedTime: '45.6 分鐘',
      raisedLimit: '600 次工具呼叫',
      original: '原本實作',
      noCloud: '沒有雲端 agent',
      defaultLimit: '120 次工具呼叫',
      engineTakeaway: '29.6k', 
      report: REPO + '/blob/main/docs/reports/model-comparison/2026-12-22-muse-vs-qwen4-tool-limits.md',
      hardware: REPO + '/blob/main/docs/reports/hardware-profiles.md',
      reports: REPO + '/blob/main/docs/reports/model-comparison/README.md',
    },
  ];

  for (const item of cases) {
    test(`${item.path} renders both controlled studies`, async ({ page }) => {
      await page.goto(item.path);
      await expect(page.locator('html')).toHaveAttribute('lang', item.lang);
      await expect(page.locator('h1')).toHaveText(item.h1);
      await expect(page.locator('main')).toContainText(item.starting);
      await expect(page.locator('main .mc__back')).toHaveAttribute('href', item.index);
      await expect(page.locator('main')).toContainText(item.noCloud);

      const limits = page.locator('[data-study="limits"]');
      const suite = page.locator('[data-study="suite"]');
      await expect(page.locator('main [data-study]').first()).toHaveAttribute('data-study', 'limits');
      await expect(limits.locator('.eyebrow')).toContainText(item.lang === 'en' ? '01' : '01');
      await expect(suite.locator('.eyebrow')).toContainText('02');
      await expect(limits).toContainText(item.limitsMeta);
      await expect(limits).toContainText('RTX 5090');
      await expect(limits).toContainText('ASP.NET Core / Vue 3');
      await expect(limits).toContainText('reasoning = high');
      await expect(limits).toContainText(item.separate);
      await expect(limits).toContainText(item.defaultLimit);
      await expect(limits).toContainText(item.defaultMuseTime);
      await expect(limits).toContainText('6/6');
      await expect(limits).toContainText('2/6');
      await expect(limits).toContainText(item.raised);
      await expect(limits).toContainText(item.calls);
      await expect(limits).toContainText(item.raisedTime);
      await expect(limits).toContainText(item.raisedLimit);

      const taskRows = limits.locator('[data-tool-matrix] tbody tr');
      await expect(taskRows).toHaveCount(6);
      expect(await taskRows.evaluateAll((rows) => rows.map((row) => row.getAttribute('data-task')))).toEqual(['T1', 'T2', 'T3', 'T4', 'T5', 'T6']);
      await expect(limits.locator('[data-task="T1"]')).toContainText('471 s');
      await expect(limits.locator('[data-task="T6"]')).toContainText('274 s');
      await expect(limits.locator('[data-task="T2"]')).toContainText('1,383 s · 317 calls · 60% checks');
      await expect(limits.locator('[data-task="T2"]')).toContainText('249.3k (185.7k)');
      await expect(limits.locator('[data-task="T3"]')).toContainText('607 s · 171 calls · 65% checks');
      await expect(limits.locator('[data-task="T4"]')).toContainText('391 s · 173 calls · 69% checks');
      await expect(limits.locator('[data-task="T5"]')).toContainText('119 s · 181 calls · 31% checks');
      await expect(limits).toContainText('60%–69%');
      await expect(limits).toContainText(item.lang === 'en' ? '23 min' : '23 分鐘');
      await expect(limits).toContainText(item.lang === 'en' ? '19.5 min' : '19.5 分鐘');

      const behaviorRows = limits.locator('[data-behavior-tests] tbody tr');
      await expect(behaviorRows).toHaveCount(6);
      await expect(limits.locator('[data-case="B1"]')).toContainText(item.lang === 'en' ? 'historical records block' : '歷史紀錄擋下');
      await expect(limits.locator('[data-case="B3"]')).toContainText(item.lang === 'en' ? 'out-of-scope data accepted' : '照收超出範圍');
      await expect(limits.locator('[data-case="B4"]')).toContainText(item.lang === 'en' ? 'missing version overwritten' : '直接覆蓋');
      await expect(limits.locator('[data-case="B6"]')).toContainText(item.lang === 'en' ? 'skipped-item exception' : '略過明細丟出例外');
      await expect(limits.locator('[data-behavior-tests] tfoot')).toContainText('6/6');
      await expect(limits.locator('[data-behavior-tests] tfoot')).toContainText('2/6');
      await expect(limits.locator('[data-behavior-tests] tfoot')).toContainText('3/6');
      await expect(limits).toContainText('174');
      await expect(limits).toContainText(item.lang === 'en' ? 'never browser-tested' : '從未在瀏覽器測試');
      await expect(limits).toContainText(item.lang === 'en' ? 'unique index' : '唯一索引');
      await expect(limits).toContainText('350');
      await expect(limits).toContainText('max_command_calls');
      await expect(limits).toContainText('max_check_calls');
      await expect(limits.getByRole('link', { name: item.lang === 'en' ? /2026-12-22 tool-limits report/ : /2026-12-22 工具上限報告/ })).toHaveAttribute('href', item.report);

      await expect(suite).toContainText(item.suiteMeta);
      await expect(suite).toContainText('RTX 5060 Ti');
      await expect(suite).toContainText('reasoning = low');
      const rows = suite.locator('[data-suite-matrix] tbody tr');
      await expect(rows).toHaveCount(8);
      expect(await rows.evaluateAll((items) => items.map((item) => item.getAttribute('data-model-id')))).toEqual([
        'qwen4-q4kxl', 'flash-next-iq3s', 'flash-next-iq3xxs', 'flash-next-gsq',
        'qwen4-nvfp4', 'flash-next-iq2xs', 'qwen4-q4kxl', 'flash-next-iq3s',
      ]);
      expect(await rows.locator('th').allTextContents()).toEqual([
        expect.stringContaining(item.date), expect.stringContaining(item.date),
        expect.stringContaining(item.date), expect.stringContaining(item.date),
        expect.stringContaining(item.lang === 'en' ? 'Dec 7, 2026' : '2026-12-07'),
        expect.stringContaining(item.lang === 'en' ? 'Dec 7, 2026' : '2026-12-07'),
        expect.stringContaining(item.lang === 'en' ? 'Dec 5, 2026' : '2026-12-05'),
        expect.stringContaining(item.lang === 'en' ? 'Dec 5, 2026' : '2026-12-05'),
      ]);
      await expect(rows.first()).toContainText('12/12');
      await expect(rows.first()).toContainText('78 / 29');
      await expect(rows.nth(3)).toContainText('10/12');
      await expect(rows.nth(3)).toContainText('29.6k / 6.8k');
      await expect(rows.nth(4)).toContainText('64 / 21');
      await expect(rows.nth(6)).toContainText('110 / 27');
      await expect(rows.nth(7)).toContainText('369 / 94');
      await expect(suite).toContainText('2,735');
      await expect(suite).toContainText('1,603');
      await expect(suite).toContainText('3,013');
      await expect(suite).toContainText('1,146');
      await expect(suite.locator('[data-effort-end]')).toContainText('4/4');
      await expect(suite.locator('[data-effort-end]')).toContainText('170 s');
      await expect(suite.locator('[data-effort-end]')).toContainText('364 s');
      await expect(suite.locator('[data-dep-budget]')).toContainText('dep:');
      await expect(suite).toContainText('E0603');
      await expect(suite).toContainText('14–21');
      await expect(suite).toContainText(item.engineTakeaway);

      const strip = page.locator('.mc-strip');
      await expect(strip.locator(`a[href="${item.index}"]`)).toHaveCount(1);
      await expect(strip.locator(`a[href="${item.paired}"]`)).toHaveCount(1);
      await expect(strip.getByRole('link', { name: item.lang === 'en' ? /Hardware profile docs/ : /Hardware profile 文件/ })).toHaveAttribute('href', item.hardware);
      await expect(strip.getByRole('link', { name: item.lang === 'en' ? /Model comparison reports README/ : /Model comparison reports README/ })).toHaveAttribute('href', item.reports);
    });
  }

  test('language switch keeps the equivalent model comparison route', async ({ page }) => {
    await page.goto(EN_MODELS);
    await page.locator('header').getByRole('link', { name: '繁中', exact: true }).click();
    await expect(page).toHaveURL(ZH_MODELS);
    await expect(page.locator('h1')).toHaveText('哪個地端模型該先試？');
    await page.locator('header').getByRole('link', { name: 'EN', exact: true }).click();
    await expect(page).toHaveURL(EN_MODELS);
  });
});

test.describe('benchmarks — layout and mobile', () => {
  for (const { width, height } of VIEWPORTS) {
    test(`no horizontal overflow at ${width}px`, async ({ page }) => {
      await page.setViewportSize({ width, height });
      for (const path of [EN_INDEX, EN_PAIRED, EN_MODELS, ZH_INDEX, ZH_PAIRED, ZH_MODELS]) {
        await page.goto(path);
        await expectNoOverflow(page);
        await page.goto(path + (path.includes('paired') ? '?metric=time' : ''));
        await expectNoOverflow(page);
      }
    });
  }

  test('index stacks into a single column on mobile', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(EN_INDEX);
    const grid = page.locator('.bm-field__grid');
    const columns = await grid.evaluate(
      (el) => getComputedStyle(el).gridTemplateColumns.split(' ').length,
    );
    expect(columns).toBe(1);
    // Comparison rows stay readable at 320px.
    await page.setViewportSize({ width: 320, height: 700 });
    await expectNoOverflow(page);
    const rows = page.locator('.bm-row__link');
    await expect(rows.first()).toBeVisible();
    await expect(rows.first().locator('.bm-row__pct').first()).toBeVisible();
    await expect(rows.first().locator('.bm-row__time').first()).toBeVisible();
  });

  test('multi-arm and model study tables fit a 320px viewport', async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 700 });
    for (const path of [EN_INDEX, ZH_INDEX]) {
      await page.goto(path);
      const multi = page.locator('[data-experiment="two-models"]');
      await expect(multi.locator('.bm-arm')).toHaveCount(2);
      await expect(multi.locator('[data-model="muse-glimmer-nvfp4"] .bm-row__pct')).toBeVisible();
      await expect(multi.locator('[data-model="qwen4-nvfp4"] .bm-row__time')).toBeVisible();
      await expectNoOverflow(page);
    }
    for (const path of [EN_MODELS, ZH_MODELS]) {
      await page.goto(path);
      await expect(page.locator('[data-suite-matrix] tbody tr')).toHaveCount(8);
      await expect(page.locator('[data-suite-matrix] tbody tr').first()).toBeVisible();
      await expect(page.locator('[data-study="limits"]')).toContainText('6/6');
      await expectNoOverflow(page);
    }
  });

  test('paired tables keep values and legend visible on mobile', async ({ page }) => {
    await page.setViewportSize({ width: 320, height: 700 });
    await page.goto(EN_PAIRED);
    await expect(page.locator('.pd__legend')).toBeVisible();
    const usage = page.locator('table[data-metric="tokens"]');
    // Numbers and the change column remain visible.
    await expect(usage.locator('tfoot')).toContainText('1,391,532');
    await expect(usage.locator('tfoot')).toContainText('1,013,058');
    await expect(usage.locator('tfoot')).toContainText('−27.2%');
    await expectNoOverflow(page);
    // The bar column folds away but the table itself stays on the page.
    const barVisible = await usage
      .locator('tbody tr[data-task="T8"] .pd__td-bar')
      .isVisible()
      .catch(() => false);
    expect(barVisible).toBe(false);
  });

  test('metric toggle is operable on a touch viewport', async ({ page }) => {
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(EN_PAIRED);
    await page.getByRole('button', { name: 'Wall time' }).click();
    await expect(page.locator('table[data-metric="time"]')).toBeVisible();
    await page.getByRole('button', { name: 'Cloud usage' }).click();
    await expect(page.locator('table[data-metric="tokens"]')).toBeVisible();
  });
});
