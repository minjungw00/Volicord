'use strict';
const assert = require('node:assert/strict');
const fs = require('node:fs');

async function main(config) {
  const browser = await require(config.playwright).chromium.launch({
    executablePath: config.chromium, args: ['--no-sandbox', '--disable-background-networking']
  });
  const results = [];
  try {
    for (const language of ['ko', 'en']) {
      for (const width of [390, 1440]) {
        const context = await browser.newContext({viewport: {width, height: 1000}});
        const page = await context.newPage();
        const errors = [];
        page.on('pageerror', error => errors.push(error.message));
        const mutations = [];
        page.on('request', req => { if (req.method() !== 'GET') mutations.push(req.method()); });
        const url = (base, view, work) => {
          const search = new URLSearchParams({view, language, locale: language});
          if (work) search.set('work', work);
          return base + '?' + search;
        };
        const load = async target => {
          assert.equal((await page.goto(target)).status(), 200);
          await page.waitForFunction(() => document.body.dataset.readerEnhanced === 'true'
            && document.body.dataset.initialRead !== 'pending');
        };
        try {
          const failedWork = url(config.volicord, 'work', config.receipt);
          await load(failedWork);
          const warning = page.locator('[data-failure-notice-work]');
          const count = page.locator('.doc-head [data-visible-failure-count]');
          assert.equal(await count.textContent(), '2');
          await warning.locator('summary').click();
          const controls = warning.locator('button[data-failure-review]');
          assert.equal(await controls.count(), 2);
          assert.equal(await warning.locator('.notice-report-options a[href^="#"]').count(), 2);
          await controls.first().click();
          assert.equal(await count.textContent(), '1');
          await controls.last().click();
          assert.equal(await count.textContent(), '0');
          assert.equal(await page.locator('[data-warning="failure"]').count(), 0);
          assert.equal(await page.locator('[data-warning="failure-reviewed"]').count(), 1);
          assert.equal(await page.locator('[data-unresolved-failed-reports]').first().getAttribute('data-unresolved-failed-reports'), '2');
          const originals = await warning.locator('.notice-report-options a[href^="#"]').evaluateAll(links =>
            links.every(link => !!document.getElementById(link.hash.slice(1))));
          assert.ok(originals, 'exact original reports stay in the document');
          await load(url(config.volicord, 'work'));
          assert.equal(await page.locator(`.work-row[data-work-id="${config.receipt}"] .verification-status-badge:visible`).count(), 0);
          assert.equal(await page.locator(`.work-row[data-work-id="${config.checksum}"] .verification-status-badge:visible`).count(), 1);
          await load(url(config.volicord, 'overview'));
          const featured = page.locator('.continue-card [data-work-link]');
          const identity = await featured.getAttribute('data-work-link');
          const row = page.locator(`.work-list.recent .work-row[data-work-id="${identity}"]`);
          const summary = await page.locator('.continue-card > p[lang]').textContent();
          assert.equal(await row.count(), 1, 'featured Work remains in Recent Work');
          assert.equal(await row.locator('.work-main p').count(), 0, 'featured synopsis appears once');
          await load(url(config.volicord, 'work'));
          assert.equal(await page.locator(`.work-row[data-work-id="${identity}"] .work-main p`).textContent(), summary);
          await load(failedWork);
          assert.equal(await count.textContent(), '0');
          await warning.locator('summary').click();
          await controls.first().click();
          assert.equal(await count.textContent(), '1');
          assert.equal(await page.locator('[data-warning="failure"]').count(), 1);
          await load(url(config.pipx, 'work', config.pipxWork));
          for (const question of ['Verification', 'Limits']) {
            assert.equal(await page.locator(`[data-reading-group="work"] [data-question="${question}"]`).count(), 0);
            assert.ok(await page.locator(`[data-reading-group="checks"] [data-question="${question}"]:visible`).count() > 0);
          }
          const tables = await page.locator('.authored-table[data-table-fit="compact"]').evaluateAll(nodes =>
            nodes.map(table => ({headers: table.querySelectorAll('thead th').length,
              fits: table.parentElement.scrollWidth <= table.parentElement.clientWidth + 1})));
          assert.ok(tables.some(table => table.headers === 3), 'actual comparison table');
          if (width === 390) assert.ok(tables.every(table => table.fits), 'all comparison columns visible at narrow width');
          assert.deepEqual(errors, []);
          assert.deepEqual(mutations, []);
          results.push({width, language, originalReportsRetained: originals, tables});
        } finally {
          await context.close();
        }
      }
    }
  } finally {
    await browser.close();
  }
  console.log(JSON.stringify(results));
}

main(JSON.parse(fs.readFileSync(process.argv[2], 'utf8'))).catch(error => {
  console.error(error);
  process.exitCode = 1;
});
