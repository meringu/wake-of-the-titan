// Checks the thumb controls: node tests/touch.cjs. Needs `trunk build` first, and Playwright.
const { chromium } = require("playwright");
const http = require("http"), fs = require("fs"), path = require("path"), assert = require("assert");
const dist = process.argv[2] ?? path.join(__dirname, "../dist");
const TYPES = { js: "text/javascript", html: "text/html", wasm: "application/wasm", css: "text/css", svg: "image/svg+xml" };
const server = http.createServer((q, s) => {
  const f = q.url.split("?")[0];
  fs.readFile(path.join(dist, f === "/" ? "index.html" : f), (e, b) => {
    s.writeHead(e ? 404 : 200, { "content-type": TYPES[f.split(".").pop()] ?? "text/html" });
    s.end(b);
  });
}).listen(0);
(async () => {
  const b = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
  const c = await b.newContext({ viewport: { width: 360, height: 640 }, hasTouch: true, isMobile: true });
  const p = await c.newPage();
  p.on("pageerror", (e) => console.log("page error:", e.message));
  await p.goto(`http://localhost:${server.address().port}/?quality=0`);
  await p.waitForFunction(() => window.miniMoba && document.getElementById("loading").hidden);
  await p.tap("#solo");
  await p.waitForFunction(() => window.miniMoba.tick > 62);
  const cdp = await c.newCDPSession(p);
  const touch = (type, x, y) => cdp.send("Input.dispatchTouchEvent", { type, touchPoints: type === "touchEnd" ? [] : [{ x, y }] });
  const hud = () => p.evaluate(() => window.miniMoba);
  const sleep = (ms) => p.waitForTimeout(ms);

  const from = (await hud()).at;
  await touch("touchStart", 120, 420);
  await sleep(100);
  for (let i = 1; i <= 8; i++) await touch("touchMove", 120, 420 - i * 6), await sleep(20);
  await sleep(1200);
  assert(await p.evaluate(() => document.getElementById("stick").classList.contains("on")), "the stick shows");
  await touch("touchEnd");
  await sleep(400);
  const to = (await hud()).at;
  assert(to[1] - from[1] > 2500 && Math.abs(to[0] - from[0]) < 900, `dragging up walks up: ${from} to ${to}`);
  assert((await hud()).skill_seconds === 0, "dragging doesn't cast");
  await sleep(300);
  assert.deepEqual((await hud()).at, to, "letting go stops");

  // All at once, so a busy computer doesn't turn the flick into a drag.
  await Promise.all([touch("touchStart", 120, 420), touch("touchMove", 150, 420), touch("touchMove", 190, 420), touch("touchEnd")]);
  await sleep(300);
  let h = await hud();
  assert(h.skill_seconds > 0, "a flick casts");
  await p.waitForFunction(() => window.miniMoba.skill_seconds === 0 && !window.miniMoba.heroes[0].respawn);
  await p.touchscreen.tap(120, 420);
  await sleep(300);
  h = await hud();
  assert(h.skill_seconds > 0, "a tap casts");
  // Standing still for long gets a hero taken down, so wait until it is on its feet.
  await p.waitForFunction(() => window.miniMoba.skill_seconds === 0 && !window.miniMoba.heroes[0].respawn);
  await p.tap("#skill");
  await sleep(300);
  h = await hud();
  assert(h.skill_seconds > 0, `the button casts (down for ${h.heroes[0].respawn} s)`);
  console.log("touch controls work");
  process.exit(0);
})().catch((e) => (console.error(e.message), process.exit(1)));
