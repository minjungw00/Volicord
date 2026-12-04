'use strict';

const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const { spawnSync } = require('node:child_process');

const hangul = /[\u1100-\u11ff\u3130-\u318f\uac00-\ud7af]/gu;

function koreanFonts(env) {
  const fonts = spawnSync('fc-list', ['--format', '%{postscriptname}\n', ':lang=ko'], { env, encoding: 'utf8' });
  if (fonts.error) throw fonts.error;
  assert.equal(fonts.status, 0, fonts.stderr);
  const names = new Set(fonts.stdout.split('\n').map(value => value.trim()).filter(Boolean));
  assert(names.size > 0, 'Chromium needs a Korean-capable font in its Fontconfig environment');
  return names;
}

async function observeKorean(page, cdp, scope, knownFonts) {
  const samples = await page.locator(scope).evaluate((root, pattern) => {
    const korean = new RegExp(pattern, 'gu');
    const nodes = [...root.querySelectorAll('h1,h2,h3,p,summary,button,svg text')];
    const samples = [];
    for (const node of nodes) {
      if (!node.getClientRects().length || getComputedStyle(node).visibility !== 'visible') continue;
      const glyphs = (node.innerText ?? node.textContent).match(korean)?.join('');
      if (!glyphs || glyphs.length < 3) continue;
      const font = getComputedStyle(node).font;
      if (!samples.some(sample => sample.font === font) || samples.length < 3) {
        samples.push({font, glyphs: glyphs.slice(0, 48)});
      }
      if (samples.length === 12) break;
    }
    return samples;
  }, hangul.source);
  assert(samples.length > 0, 'Korean capture has no visible Korean text');
  const { root } = await cdp.send('DOM.getDocument');
  const verified = [];
  for (const sample of samples) {
    await page.evaluate(({font, glyphs}) => {
      const element = document.createElement('span');
      element.id = 'campaign-font-probe';
      element.style.cssText = 'position:fixed;top:0;left:-10000px;white-space:nowrap';
      element.style.font = font;
      element.textContent = glyphs;
      document.body.append(element);
    }, sample);
    try {
      await page.evaluate(() => document.fonts.ready);
      const { nodeId } = await cdp.send('DOM.querySelector', { nodeId: root.nodeId, selector: '#campaign-font-probe' });
      const { fonts } = await cdp.send('CSS.getPlatformFontsForNode', { nodeId });
      assert(fonts.length > 0 && fonts.every(font => knownFonts.has(font.postScriptName)),
        `Korean text renders with unverified platform fonts: ${JSON.stringify(fonts)}`);
      verified.push({glyphs: sample.glyphs.length, fonts});
    } finally {
      await page.locator('#campaign-font-probe').evaluate(node => node.remove());
    }
  }
  return verified;
}

async function capture(config, destination) {
  assert(config.rows.length > 0 && config.widths.length > 0);
  assert.equal(new Set(config.widths).size, config.widths.length);
  assert(config.widths.every(width => Number.isInteger(width) && width > 0));
  assert.equal(new Set(config.rows.map(row => row.key)).size, config.rows.length);
  for (const row of config.rows) {
    assert(/^[a-z0-9-]+$/.test(row.key) && ['en', 'ko'].includes(row.language));
    const url = new URL(row.url);
    assert(url.protocol === 'http:' && url.hostname === '127.0.0.1' && url.port && !url.username && !url.password);
    assert((row.decisions ?? []).every(identity => /^[a-f0-9]{32}$/.test(identity)));
  }
  const env = {...process.env};
  if (config.fontconfig) env.FONTCONFIG_FILE = path.resolve(config.fontconfig);
  const fonts = config.rows.some(row => row.language === 'ko') ? koreanFonts(env) : new Set();
  const { chromium } = require(path.resolve(config.playwright));
  const browser = await chromium.launch({executablePath:config.chromium, env, args:['--no-sandbox','--disable-background-networking']});
  const scratch = fs.mkdtempSync(path.resolve(path.dirname(destination), '.reader-screenshots-'));
  const results = [];
  try {
    for (const width of config.widths) {
      const context = await browser.newContext({viewport:{width,height:1024},deviceScaleFactor:1});
      const origins = new Set(config.rows.map(row => new URL(row.url).origin));
      await context.route('**/*', route => origins.has(new URL(route.request().url()).origin)
        || route.request().url().startsWith('data:') ? route.continue() : route.abort());
      for (const row of config.rows) {
        const page = await context.newPage();
        assert.equal((await page.goto(row.url, {waitUntil:'domcontentloaded', timeout:60000})).status(), 200, row.key);
        await page.waitForFunction(() => document.body.dataset.initialRead !== 'pending' && document.querySelector('#viewer-content'), {}, {timeout:60000});
        const info = await page.locator('#viewer-content').evaluate(element => ({
          language:document.documentElement.lang, view:document.body.dataset.view,
          textLength:element.innerText.length, failed:!!element.querySelector('.page-navigation-error'),
        }));
        assert(info.language === row.language && info.view === row.view && !info.failed && info.textLength > 80, row.key);
        const cdp = await context.newCDPSession(page);
        await cdp.send('DOM.enable');
        await cdp.send('CSS.enable');
        async function screenshot(scope, decision = null) {
          const glyphs = row.language === 'ko' ? await observeKorean(page, cdp, scope, fonts) : [];
          const file = `${row.key}${decision ? '-decision-' + decision : ''}-${width}px.png`;
          await page.screenshot({path:path.join(scratch,file),fullPage:true,timeout:60000});
          results.push({key:row.key,language:row.language,view:row.view,width,decision,file,glyphs});
        }
        await screenshot('#viewer-content');
        for (const decision of row.decisions ?? []) {
          const scope = `[data-related-decision="${decision}"]`;
          const article = page.locator(scope);
          assert.equal(await article.count(), 1, row.key);
          const detail = page.locator('details.related-decision').filter({has:article});
          await detail.locator(':scope > summary').click();
          assert(await article.isVisible(), decision);
          await screenshot(scope, decision);
          await detail.locator(':scope > summary').click();
        }
        await page.close();
      }
      await context.close();
    }
    fs.writeFileSync(path.join(scratch,'screenshots.json'), JSON.stringify({browser:browser.version(), results}, null, 2) + '\n');
    fs.mkdirSync(destination);
    try {
      for (const file of fs.readdirSync(scratch)) fs.renameSync(path.join(scratch,file),path.join(destination,file));
    } catch (error) {
      fs.rmSync(destination, {recursive:true});
      throw error;
    }
  } finally {
    await browser.close();
    fs.rmSync(scratch,{recursive:true,force:true});
  }
}

if (require.main === module) {
  const [input, output] = process.argv.slice(2);
  capture(JSON.parse(fs.readFileSync(input, 'utf8')), path.resolve(output)).catch(error => {
    console.error(error);
    process.exitCode = 1;
  });
}
