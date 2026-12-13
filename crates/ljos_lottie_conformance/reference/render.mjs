#!/usr/bin/env node
// Draws Lottie frames with lottie-web, in headless Chromium, for the
// conformance gate's reference pictures.
//
// It reads the same plan the ThorVG oracle reads, one picture per line:
//
//     <lottie.json>\t<frame>\t<width>\t<height>\t<out.png>
//
// `frame` is the composition's own frame number (the one `ip` and `op` use).
// Each picture is the SVG renderer's drawing on a transparent background,
// `width` by `height` pixels. A line lottie-web cannot draw (the file does
// not load, or the page reports an error while it draws) prints
// `error\t<out.png>\t<why>` and the run goes on, so the task can draw that
// picture with ThorVG instead and say why.
//
// lottie-web and playwright-core are pinned in package.json beside this file;
// `LJOS_LOTTIE_REFERENCE_MODULES` names the directory they are installed in
// (the task installs them outside the checkout), else this one. Nothing is
// fetched while drawing: every request the page makes is served from disk or
// refused, so a file that asks for a web font draws with the fallback font,
// the same on every machine.

import { createRequire } from 'node:module';
import { existsSync, readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { basename, dirname, join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const modules = process.env.LJOS_LOTTIE_REFERENCE_MODULES ?? here;
const require = createRequire(join(modules, 'package.json'));
const { chromium } = require('playwright-core');
const player = require.resolve('lottie-web/build/player/lottie.min.js');

// Files are served under this origin by their absolute path, so lottie-web
// loads a file's images and footage from disk (see `placeImages`).
const origin = 'http://lottie.local';

const contentType = (path) =>
  ({
    json: 'application/json',
    png: 'image/png',
    jpg: 'image/jpeg',
    jpeg: 'image/jpeg',
    svg: 'image/svg+xml',
    ttf: 'font/ttf',
    otf: 'font/otf',
  })[path.split('.').pop().toLowerCase()] ?? 'application/octet-stream';

// A picture of nothing, for an image the file names but does not carry.
const nothing =
  'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgYGBgAAAABQABpfZFQAAAAABJRU5ErkJggg==';

// Where each image the file names is, as a URL the page can load. In a
// dotLottie archive (the file sits in its `a/` or `animations/` directory)
// an image is found by name in the archive's `i/` or `images/`, as dotLottie
// players find it; elsewhere it is `u` + `p` from the file's own directory.
// An image that is not on disk, or is on the web, draws nothing: Chromium
// would draw its broken-image icon instead, which is no picture of the file.
// Assets without a size (audio) are left as they are.
function placeImages(data, file) {
  const own = dirname(file);
  const archive = ['a', 'animations'].includes(basename(own)) ? dirname(own) : null;
  for (const asset of data.assets ?? []) {
    if (typeof asset.p !== 'string' || asset.layers || asset.p.startsWith('data:')) continue;
    const image = typeof asset.w === 'number' && typeof asset.h === 'number';
    if (!image && asset.t !== 3) continue;
    const u = asset.u ?? '';
    const web = /^[a-z]+:/i.test(u) || /^[a-z]+:/i.test(asset.p);
    const places = web
      ? []
      : archive
        ? [join(archive, 'i', asset.p), join(archive, 'images', asset.p), join(archive, u, asset.p)]
        : [join(own, u, asset.p)];
    const path = places.find((place) => existsSync(place));
    if (path) {
      asset.u = `${origin}${encodeURI(dirname(path))}/`;
      asset.p = basename(path);
    } else if (image) {
      asset.u = '';
      asset.p = nothing;
      asset.e = 1;
    }
  }
  return data;
}

const page_html = `<!DOCTYPE html><html><head><style>
html, body { margin: 0; padding: 0; background: transparent; }
#stage { position: absolute; left: 0; top: 0; overflow: hidden; }
</style></head><body><div id="stage"></div></body></html>`;

// One line, without the wrapping Playwright puts round an error thrown in
// the page.
const why = (e) =>
  String(e?.message ?? e)
    .split('\n')[0]
    .replace(/^page\.evaluate: (Error: )?/, '');

async function main() {
  const browser = await chromium.launch({ headless: true });
  const context = await browser.newContext({ deviceScaleFactor: 1, viewport: { width: 1024, height: 1024 } });
  await context.route('**/*', async (route) => {
    const url = new URL(route.request().url());
    if (url.origin !== origin) return route.abort();
    if (url.pathname === '/__page') return route.fulfill({ body: page_html, contentType: 'text/html' });
    try {
      const path = decodeURIComponent(url.pathname);
      return route.fulfill({ body: readFileSync(path), contentType: contentType(path) });
    } catch {
      return route.fulfill({ status: 404, body: '' });
    }
  });
  const page = await context.newPage();
  let errors = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await page.goto(`${origin}/__page`);
  await page.addScriptTag({ path: player });
  // lottie-web catches what goes wrong while it builds or draws a file and
  // tells only listeners attached before it happens; record it here, on
  // the animation's prototype, so a file it cannot draw says why at once.
  await page.evaluate(() => {
    window.lottieErrors = [];
    const probe = window.lottie.loadAnimation({
      container: document.createElement('div'),
      renderer: 'svg',
      autoplay: false,
      animationData: { v: '5.7.0', fr: 30, ip: 0, op: 1, w: 1, h: 1, layers: [] },
    });
    const proto = Object.getPrototypeOf(probe);
    probe.destroy();
    for (const hook of ['triggerConfigError', 'triggerRenderFrameError']) {
      const own = proto[hook];
      proto[hook] = function (error) {
        window.lottieErrors.push(String(error?.message ?? error));
        return own.call(this, error);
      };
    }
  });

  let drawn = 0;
  let failed = 0;
  let loaded = null; // the file the page holds an animation of
  const refused = new Map(); // why each file that did not load did not
  const lines = createInterface({ input: process.stdin, crlfDelay: Infinity });
  for await (const line of lines) {
    if (!line.trim() || line.startsWith('#')) continue;
    const fields = line.split('\t');
    const out = fields[fields.length - 1];
    try {
      if (fields.length !== 5) throw new Error(`expected 5 tab-separated fields, got ${fields.length}`);
      const [file, frame, width, height] = fields;
      const key = `${resolve(file)}\t${width}\t${height}`;
      if (refused.has(key)) throw new Error(refused.get(key));
      if (loaded !== key) {
        errors = [];
        try {
          await load(page, resolve(file), Number(width), Number(height));
        } catch (e) {
          // The page's own error says more than a timeout does.
          const reason = errors.length ? `lottie-web: ${errors[0]}` : why(e);
          refused.set(key, reason);
          throw new Error(reason);
        }
        loaded = key;
      }
      errors = [];
      await page.evaluate(async (frame) => {
        const anim = window.anim;
        window.lottieErrors = [];
        // lottie-web draws no frame until the file is loaded (its fonts and
        // footage), and the SVG renderer does not wait for images either:
        // wait for all of them first, or the picture misses them.
        const until = Date.now() + 10000;
        while (!(anim.isLoaded && anim.imagePreloader.loadedImages() && anim.imagePreloader.loadedFootages())) {
          if (Date.now() > until) throw new Error('the file did not finish loading in 10 s');
          await new Promise((r) => setTimeout(r, 20));
        }
        anim.goToAndStop(frame - anim.animationData.ip, true);
        await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
        if (window.lottieErrors.length) throw new Error(`lottie-web: ${window.lottieErrors[0]}`);
      }, Number(frame));
      if (errors.length) throw new Error(`lottie-web: ${errors[0]}`);
      const png = await page.locator('#stage').screenshot({ omitBackground: true, animations: 'disabled' });
      mkdirSync(dirname(out), { recursive: true });
      writeFileSync(out, png);
      drawn += 1;
      process.stdout.write(`ok\t${out}\n`);
    } catch (e) {
      failed += 1;
      loaded = null;
      process.stdout.write(`error\t${out}\t${why(e)}\n`);
    }
  }
  process.stdout.write(`drawn ${drawn}, failed ${failed}\n`);
  await browser.close();
}

async function load(page, file, width, height) {
  const data = placeImages(JSON.parse(readFileSync(file, 'utf8')), file);
  await page.evaluate(
    ({ data, width, height }) =>
      new Promise((resolve, reject) => {
        if (window.anim) window.anim.destroy();
        window.lottieErrors = [];
        const stage = document.getElementById('stage');
        stage.innerHTML = '';
        stage.style.width = `${width}px`;
        stage.style.height = `${height}px`;
        const anim = window.lottie.loadAnimation({
          container: stage,
          renderer: 'svg',
          loop: false,
          autoplay: false,
          animationData: data,
          // Audio layers play into this, which plays nothing: lottie-web's
          // own stand-in, used when the page has no audio library, lacks
          // `volume` and `pause`, and the file then draws nothing at all.
          audioFactory: () => {
            let at = 0;
            return {
              play() {},
              pause() {},
              playing: () => false,
              seek(time) {
                if (time === undefined) return at;
                at = time;
                return this;
              },
              rate() {},
              volume() {},
              setVolume() {},
            };
          },
          rendererSettings: { preserveAspectRatio: 'xMidYMid meet' },
        });
        window.anim = anim;
        const until = Date.now() + 20000;
        const timer = setInterval(() => {
          if (window.lottieErrors.length) {
            clearInterval(timer);
            reject(new Error(`lottie-web: ${window.lottieErrors[0]}`));
          } else if (Date.now() > until) {
            clearInterval(timer);
            reject(new Error('did not load in 20 s'));
          }
        }, 20);
        anim.addEventListener('DOMLoaded', () => {
          clearInterval(timer);
          resolve();
        });
        anim.addEventListener('data_failed', () => {
          clearInterval(timer);
          reject(new Error('lottie-web could not read the file'));
        });
      }),
    { data, width, height },
  );
}

main().catch((e) => {
  process.stderr.write(`render.mjs: ${e.stack ?? e}\n`);
  process.exit(2);
});
