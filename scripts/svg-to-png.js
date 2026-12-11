// Usage: node scripts/svg-to-png.js in.svg out.png size
// Rasterises an SVG to a transparent PNG with the pre-installed Playwright
// Chromium (stand-in for rsvg-convert; see scripts/gen-app-icon.sh).
const { chromium } = require('playwright');
const fs = require('fs');
(async () => {
  const [inp, out, size] = process.argv.slice(2);
  const n = Number(size);
  const b = await chromium.launch();
  const p = await b.newPage({ viewport: { width: n, height: n }, deviceScaleFactor: 1 });
  const svg = fs.readFileSync(inp, 'utf8').replace(/width="\d+" height="\d+"/, `width="${n}" height="${n}"`);
  await p.setContent(`<body style="margin:0;background:transparent">${svg}</body>`);
  await p.screenshot({ path: out, omitBackground: true, clip: { x: 0, y: 0, width: n, height: n } });
  await b.close();
})();
