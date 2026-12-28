// Optional local Chromium check. Serve the built artifact at its Pages path
// through Playwright so a broken URL cannot silently use the live website.
const assert = require('node:assert/strict');
const path = require('node:path');
const { chromium, devices } = require('playwright');

const root = path.resolve(process.argv[2] || '_site');
const site = 'https://mak-alex.github.io/folioink/';
const layouts = [
  { width: 360, height: 640 },
  { width: 412, height: 839, autoDark: true },
  { width: 412, height: 839, blockImages: true },
  { width: 320, height: 600, blockImages: true, noScript: true },
];

async function checkDisplay(page, index, label) {
  assert.equal(await page.locator('.device img:visible').count(), 1, label);
  const screen = page.locator('.device img').nth(index);
  assert(await screen.isVisible(), label);
  await screen.evaluate(el => el.scrollIntoView({ block: 'center', behavior: 'instant' }));
  const box = await screen.boundingBox();
  assert(box && box.width > 120 && box.height > 200, label + ' display is too small');

  // Inspect the composited page. A decoded image can still paint as a blank
  // panel. Exclude the bezel and caption, which would otherwise add contrast.
  const png = await page.screenshot({ scale: 'css' });
  const [dark, light] = await page.evaluate(async ({ png, box }) => {
    const bytes = Uint8Array.from(atob(png), c => c.charCodeAt(0));
    const bitmap = await createImageBitmap(new Blob([bytes], { type: 'image/png' }));
    const canvas = document.createElement('canvas');
    const ctx = canvas.getContext('2d');
    const width = Math.round(box.width * 0.7), height = Math.round(box.height * 0.7);
    canvas.width = width;
    canvas.height = height;
    ctx.drawImage(bitmap, -Math.round(box.x + box.width * 0.15), -Math.round(box.y + box.height * 0.15));
    bitmap.close();
    const { data } = ctx.getImageData(0, 0, width, height);
    let dark = 0, light = 0;
    for (let i = 0; i < data.length; i += 4) {
      const luma = 0.2126 * data[i] + 0.7152 * data[i + 1] + 0.0722 * data[i + 2];
      if (luma < 150) dark++;
      if (luma > 210) light++;
    }
    return [dark, light].map(count => count / (width * height));
  }, { png: png.toString('base64'), box });
  assert(dark > 0.02 && light > 0.25, label + ' insufficient contrast (' + dark + ', ' + light + ')');
  assert(await screen.evaluate(el => el.complete && el.naturalWidth === 480 && el.naturalHeight === 800),
    label + ' PNG failed to decode');
}

async function checkPage(browser, locale, { width, height, blockImages, noScript, autoDark }) {
  const label = [locale, width + 'x' + height, autoDark ? 'Auto Dark' : 'light',
    blockImages ? 'images blocked' : 'local assets', noScript ? 'JS disabled' : 'touch controls'].join(' ');
  const page = await browser.newPage({
    ...devices['Pixel 7'], viewport: { width, height }, javaScriptEnabled: !noScript,
    colorScheme: autoDark ? 'dark' : 'light',
  });
  page.setDefaultTimeout(5000);
  try {
    if (autoDark) {
      const cdp = await page.context().newCDPSession(page);
      await cdp.send('Emulation.setAutoDarkModeOverride', { enabled: true });
    }
    await page.route('**/*', route => {
      const url = route.request().url();
      if (!url.startsWith(site) || (blockImages && route.request().resourceType() === 'image')) {
        return route.abort('blockedbyclient');
      }
      const relative = decodeURIComponent(new URL(url).pathname.slice('/folioink/'.length));
      const file = path.resolve(root, relative, relative.endsWith('/') || !relative ? 'index.html' : '');
      assert(file.startsWith(root + path.sep));
      return route.fulfill({ path: file });
    });
    await page.goto(site + (locale === 'en' ? '' : locale + '/'));
    await page.evaluate(() => document.fonts.ready);
    await checkDisplay(page, 0, label + ' home');
    await page.locator('footer').scrollIntoViewIfNeeded();
    await checkDisplay(page, 0, label + ' after scrolling back');
    if (!noScript) {
      await page.locator('.device').tap();
      await checkDisplay(page, 1, label + ' library');
      for (const [index, name] of [[2, 'game'], [3, 'translations'], [0, 'wrap']]) {
        await page.locator('.showcase [data-step="1"]').tap();
        await checkDisplay(page, index, label + ' ' + name);
      }
    }
    console.log(label);
  } finally {
    await page.close();
  }
}

(async () => {
  const browser = await chromium.launch({ executablePath: process.env.CHROMIUM_PATH });
  try {
    for (const layout of layouts) {
      for (const locale of ['en', 'ru', 'kk']) await checkPage(browser, locale, layout);
    }
  } finally {
    await browser.close();
  }
})().catch(error => { console.error(error); process.exitCode = 1; });
