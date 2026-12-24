// Starts the game with each part arriving late: node tests/loading.cjs [dist]. Needs `trunk build` first, and Playwright.
const { chromium } = require("playwright");
const http = require("http"), fs = require("fs"), path = require("path"), assert = require("assert");
const dist = process.argv[2] ?? path.join(__dirname, "../dist");
const TYPES = { js: "text/javascript", html: "text/html", wasm: "application/wasm", css: "text/css", svg: "image/svg+xml" };
const LATE = { "the game": /\.wasm$/, "the page's script": /web\/main\.js$/, "the bindings": /titan-\w+\.js$/, "nothing": /^$/ };
let late = LATE.nothing;
const server = http.createServer((q, s) => {
  const f = q.url.split("?")[0];
  setTimeout(() => fs.readFile(path.join(dist, f === "/" ? "index.html" : f), (e, b) => {
    s.writeHead(e ? 404 : 200, { "content-type": TYPES[f.split(".").pop()] ?? "text/html" });
    s.end(b);
  }), late.test(f) ? 3000 : 0);
}).listen(0);
(async () => {
  const b = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--ignore-gpu-blocklist"] });
  for (const [what, file] of Object.entries(LATE)) {
    late = file;
    const p = await b.newPage({ viewport: { width: 240, height: 420 } });
    const errors = [];
    p.on("pageerror", (e) => errors.push(e.message));
    await p.goto(`http://localhost:${server.address().port}/?quality=0`);
    await p.waitForFunction(() => window.titan && document.getElementById("loading").hidden, null, { timeout: 15_000 }).catch(() => {});
    assert(await p.evaluate(() => document.getElementById("loading").hidden), `never started with ${what} late: ${errors}`);
    assert.deepEqual(errors, [], `with ${what} late`);
    console.log(`starts with ${what} late`);
    await p.close();
  }
  process.exit(0);
})().catch((e) => (console.error(e.message), process.exit(1)));
