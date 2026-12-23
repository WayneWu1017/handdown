import { test, expect, type Page } from '@playwright/test';

const REPO = 'https://github.com/WayneWu1017/handdown';

const EN_INDEX = '/benchmarks/';
const ZH_INDEX = '/zh-tw/benchmarks/';
const EN_PAIRED = '/benchmarks/paired/';
const ZH_PAIRED = '/zh-tw/benchmarks/paired/';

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
    await expect(main).toContainText('33 FIELD REPORTS');
    await expect(main).toContainText('127 / 182');
    await expect(main).toContainText('180 / 182');
    await expect(main).toContainText('53 / 55');
    await expect(main).toContainText('25 of them are recorded as needing cloud help.');
    await expect(main).toContainText(
      'The other 28 come from earlier reports reviewed afterwards, which could not tell whether the cloud helped.',
    );
    await expect(main).toContainText(
      'These reports have no cloud-only control, so they cannot measure cloud savings.',
    );
    // Progress bars reflect the same ratios.
    await expect(main.locator('.bm-bar').first()).toContainText('127 / 182');
    await expect(main.locator('.bm-bar').nth(1)).toContainText('180 / 182');
  });

  test('field section shows the same counts in Chinese (繁中)', async ({ page }) => {
    await page.goto(ZH_INDEX);
    const main = page.locator('main');
    await expect(main).toContainText('33 批現場實測');
    await expect(main).toContainText('127 / 182');
    await expect(main).toContainText('180 / 182');
    await expect(main).toContainText('53 / 55');
    await expect(main).toContainText('其中 25 項有雲端協助的紀錄');
    await expect(main).toContainText('另 28 項出自早期批次，是事後補判，無法確認雲端是否幫過忙。');
    await expect(main).toContainText('無法估算節省率');
  });

  test('four experiment rows use published savings_pct, no combined average', async ({ page }) => {
    await page.goto(EN_INDEX);
    const rows = page.locator('.bm-row');
    await expect(rows).toHaveCount(4);
    const pcts = await rows.locator('.bm-row__pct').allTextContents();
    expect(pcts).toEqual(['−29.0%', '−33.6%', '−27.2%', '−50.1%']);
    // The count headline and the per-study percentages are the only figures.
    await expect(page.locator('main')).toContainText('4 CLOUD COMPARISONS');
  });

  test('every row shows elapsed time next to cloud usage', async ({ page }) => {
    await page.goto(EN_INDEX);
    const rows = page.locator('.bm-row');
    expect(await rows.locator('.bm-row__time').allTextContents()).toEqual(['4.5×', '2.5×', '2.7×', '2.3×']);
    for (const time of await rows.locator('.bm-row__time').all()) await expect(time).toBeVisible();
    await expect(page.locator('.bm-cloud__lede')).toContainText(
      'Delegation took longer in all 4: 2.3 to 4.5 times as long as cloud only.',
    );
    await page.goto(ZH_INDEX);
    expect(await rows.locator('.bm-row__time').allTextContents()).toEqual(['4.5 倍', '2.5 倍', '2.7 倍', '2.3 倍']);
    await expect(page.locator('.bm-cloud__lede')).toContainText('4 組的委派耗時都比純雲端長，是 2.3 到 4.5 倍。');
  });

  test('row sources link to GitHub, paired row links internally', async ({ page }) => {
    await page.goto(EN_INDEX);
    const rows = page.locator('.bm-row__link');
    await expect(rows.nth(0)).toHaveAttribute(
      'href',
      REPO + '/blob/main/docs/reports/en/ab-experiment/2026-12-15-delegation-vs-cloud-only.md',
    );
    await expect(rows.nth(1)).toHaveAttribute(
      'href',
      REPO + '/blob/main/docs/reports/en/ab-experiment/2026-12-15-rerun-v0.11.1.md',
    );
    await expect(rows.nth(2)).toHaveAttribute('href', EN_PAIRED);
    await expect(rows.nth(3)).toHaveAttribute(
      'href',
      REPO + '/blob/main/docs/reports/en/ab-experiment/2026-12-18-pilot-private-projects.md',
    );
    for (const i of [0, 1, 3]) {
      await expect(rows.nth(i)).toHaveAttribute('target', '_blank');
    }
    await expect(rows.nth(2)).not.toHaveAttribute('target');

    await page.goto(ZH_INDEX);
    await expect(rows.nth(2)).toHaveAttribute('href', ZH_PAIRED);
    for (const i of [0, 1, 3]) {
      await expect(rows.nth(i)).toHaveAttribute('href', /^https:\/\/github\.com\/WayneWu1017\/handdown\/blob\/main\/docs\/reports\/ab-experiment\//);
    }
  });

  test('localized source strip links point at the right docs', async ({ page }) => {
    await page.goto(EN_INDEX);
    await expect(
      page.getByRole('link', { name: /Read all 33 field reports/ }),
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
      page.getByRole('link', { name: /查看 33 批現場實測/ }),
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

  test('no model or GPU comparison content on the index pages', async ({ page }) => {
    await page.goto(EN_INDEX);
    await expect(page.locator('main')).not.toContainText('model-comparison');
    await expect(page.locator('main')).not.toContainText('hardware');
    await page.goto(ZH_INDEX);
    await expect(page.locator('main')).not.toContainText('模型比較');
    await expect(page.locator('main')).not.toContainText('硬體');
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

test.describe('benchmarks — layout and mobile', () => {
  for (const { width, height } of VIEWPORTS) {
    test(`no horizontal overflow at ${width}px`, async ({ page }) => {
      await page.setViewportSize({ width, height });
      for (const path of [EN_INDEX, EN_PAIRED, ZH_INDEX, ZH_PAIRED]) {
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
    await expect(rows.first().locator('.bm-row__pct')).toBeVisible();
    await expect(rows.first().locator('.bm-row__time')).toBeVisible();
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
