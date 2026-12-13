import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { createServer } from "node:http";
import { extname, join } from "node:path";
import { chromium } from "playwright";

const sdk = process.argv[2];
const standalone = "/local/sunskip-tennis/";
const hosted = "/play/gizlet.io/idy/sunskip-tennis/test/";
const types = {
  ".html": "text/html; charset=utf-8", ".css": "text/css", ".js": "text/javascript",
  ".wasm": "application/wasm", ".data": "application/octet-stream",
};
const host = `<!doctype html><meta charset="utf-8"><title>Sunskip Tennis player</title>
<link rel="icon" href="data:,">
<style>html,body,iframe{width:100%;height:100%;border:0;margin:0;display:block}</style>
<body tabindex="0">
<iframe name="game" sandbox="allow-scripts allow-pointer-lock" tabindex="-1"></iframe>
<script type="module">
  import { connectFrame } from "/sdk/input/1.js";
  const frame = document.querySelector("iframe");
  window.saved = {};
  window.player = connectFrame(frame, { storage: {
    load: () => saved,
    save(key, value) {
      if (value === null) delete saved[key];
      else saved[key] = value;
    },
  }});
  frame.src = "${hosted}";
</script>`;

const server = createServer(async (request, response) => {
  const origin = `http://127.0.0.1:${server.address().port}`;
  const path = new URL(request.url, origin).pathname;
  if (path === "/player") return response.writeHead(200, { "Content-Type": types[".html"] }).end(host);
  const sdkFile = /^\/sdk\/input\/([\w.-]+\.js)$/.exec(path)?.[1];
  const prefix = [standalone, hosted].find(base => path.startsWith(base));
  const name = sdkFile ?? (prefix && (path.slice(prefix.length) || "index.html"));
  if (!name || !/^[\w.-]+$/.test(name) || !types[extname(name)]) return response.writeHead(404).end();
  const file = sdkFile ? join(sdk, name === "1.js" ? "index.js" : name) : join("dist/web", name);
  try {
    const bytes = await readFile(file);
    const headers = { "Content-Type": types[extname(name)], "Access-Control-Allow-Origin": "*" };
    if (prefix === hosted && name === "index.html") {
      headers["Content-Security-Policy"] = `sandbox allow-scripts allow-pointer-lock; default-src ${origin} data: blob:; script-src ${origin} blob: 'unsafe-inline' 'unsafe-eval' 'wasm-unsafe-eval'; style-src ${origin} 'unsafe-inline'; base-uri 'none'; form-action 'none'`;
    }
    response.writeHead(200, headers).end(bytes);
  } catch {
    response.writeHead(404).end();
  }
});
await new Promise(resolve => server.listen(0, "127.0.0.1", resolve));
const origin = `http://127.0.0.1:${server.address().port}`;

const highlights = {
  menu: [60, 206, 195, 31],
  player: [135, 246, 99, 12],
  setup: [51, 163, 212, 31],
  points: [51, 341, 212, 31],
  paused: [207, 200, 205, 30],
  serve: [254, 297, 132, 25],
};

function installProbes() {
  const connect = AudioNode.prototype.connect;
  window.audioPeak = 0;
  AudioNode.prototype.connect = function (...args) {
    const result = connect.apply(this, args);
    if (args[0] === this.context.destination) {
      const analyzer = this.context.createAnalyser();
      connect.call(this, analyzer);
      const samples = new Float32Array(analyzer.fftSize);
      const timer = setInterval(() => {
        analyzer.getFloatTimeDomainData(samples);
        window.audioPeak = Math.max(window.audioPeak, ...samples);
        if (window.audioPeak > 0.01) clearInterval(timer);
      }, 60);
    }
    return result;
  };
  window.addEventListener("gizlet:resize", event => { window.lastResize = event.detail; });
  const sample = document.createElement("canvas");
  sample.width = 32;
  sample.height = 12;
  const context = sample.getContext("2d", { willReadFrequently: true });
  context.globalCompositeOperation = "copy";
  window.hasHighlight = ([left, top, width, height]) => {
    const canvas = document.querySelector("#canvas");
    if (!canvas || !document.querySelector("#status").hidden) return false;
    const scale = Math.min(canvas.width / 640, canvas.height / 480);
    const originX = (canvas.width - 640 * scale) / 2;
    const originY = (canvas.height - 480 * scale) / 2;
    context.drawImage(canvas, originX + left * scale, originY + top * scale,
      width * scale, height * scale, 0, 0, sample.width, sample.height);
    const { data } = context.getImageData(0, 0, sample.width, sample.height);
    let yellow = 0;
    for (let offset = 0; offset < data.length; offset += 4) {
      if (data[offset] > 238 && data[offset + 1] > 200 && data[offset + 2] < 115) yellow++;
    }
    return yellow > sample.width * sample.height * 0.45;
  };
}

async function serveWithController(page, game) {
  await page.evaluate(() => {
    const pad = {
      id: "Sunskip test pad", index: 0, timestamp: performance.now(),
      connected: true, mapping: "standard", axes: [0, 0, 0, 0],
      buttons: Array.from({ length: 17 }, () => ({ pressed: false, value: 0 })),
      vibrationActuator: {
        playEffect(type, options) { window.lastRumble = { type, ...options }; },
      },
    };
    Object.defineProperty(navigator, "getGamepads", { configurable: true, value: () => [pad] });
  });
  await game.waitForFunction(() => gizletInput.capabilities().rumble);
  await page.evaluate(() => { navigator.getGamepads()[0].buttons[1] = { pressed: true, value: 1 }; });
  await page.waitForFunction(() => window.lastRumble?.type === "dual-rumble"
    && lastRumble.duration > 0 && lastRumble.strongMagnitude > 0);
  await page.evaluate(() => { delete navigator.getGamepads; });
  await game.waitForFunction(() => !gizletInput.capabilities().rumble);
}

async function checkResize(page, game, inPlayer, width, height) {
  await page.setViewportSize({ width, height });
  await game.waitForFunction(({ inPlayer, width, height }) => {
    if (innerWidth !== width || innerHeight !== height) return false;
    const canvas = document.querySelector("canvas");
    const box = canvas.getBoundingClientRect();
    const scale = Math.min(width / 560, height / 700);
    const viewport = window.gizletViewport;
    const near = (actual, expected) => Math.abs(actual - expected) < 1;
    return near(box.width, inPlayer ? width : 512 * scale)
      && near(box.height, inPlayer ? height : 288 * scale)
      && near(box.left, (width - box.width) / 2)
      && near(box.top, inPlayer ? 0 : (height - 700 * scale) / 2 + 30 * scale)
      && viewport === window.lastResize && viewport.width === box.width && viewport.height === box.height
      && viewport.pixelRatio === devicePixelRatio
      && viewport.pixelWidth === Math.round(box.width * devicePixelRatio)
      && viewport.pixelHeight === Math.round(box.height * devicePixelRatio)
      && canvas.width === viewport.pixelWidth && canvas.height === viewport.pixelHeight;
  }, { inPlayer, width, height }, { timeout: 15_000 });
}

async function checkHandheldShader(browser) {
  const page = await browser.newPage();
  try {
    const vertex = await readFile("src/project.vert", "utf8");
    const pixel = await page.evaluate(source => {
      const canvas = document.createElement("canvas");
      canvas.width = canvas.height = 4;
      const gl = canvas.getContext("webgl2", { depth: true, antialias: false });
      const program = gl.createProgram();
      function attach(kind, code) {
        const shader = gl.createShader(kind);
        gl.shaderSource(shader, "#version 300 es\n" + code);
        gl.compileShader(shader);
        if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) throw new Error(gl.getShaderInfoLog(shader));
        gl.attachShader(program, shader);
      }
      attach(gl.VERTEX_SHADER, source);
      attach(gl.FRAGMENT_SHADER, `
        precision mediump float;
        in vec2 fragTexCoord;
        in vec4 fragColor;
        uniform sampler2D texture0;
        uniform vec4 colDiffuse;
        out vec4 finalColor;
        void main() { finalColor = texture(texture0, fragTexCoord) * colDiffuse * fragColor; }`);
      gl.linkProgram(program);
      if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw new Error(gl.getProgramInfoLog(program));
      gl.useProgram(program);
      gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, 1, 1, 0, gl.RGBA, gl.UNSIGNED_BYTE, new Uint8Array(4).fill(255));
      gl.uniform4f(gl.getUniformLocation(program, "colDiffuse"), 1, 1, 1, 1);
      gl.uniformMatrix4fv(gl.getUniformLocation(program, "mvp"), false,
        [1,0,0,0, 0,1,0,0, 0,0,-1.000025,-1, 0,0,-0.10000125,0]);
      gl.enable(gl.DEPTH_TEST);
      gl.depthFunc(gl.LEQUAL);
      gl.clear(gl.COLOR_BUFFER_BIT | gl.DEPTH_BUFFER_BIT);
      const position = gl.getAttribLocation(program, "vertexPosition");
      const color = gl.getAttribLocation(program, "vertexColor");
      gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
      gl.enableVertexAttribArray(position);
      gl.vertexAttribPointer(position, 3, gl.FLOAT, false, 0, 0);
      for (const [depth, brightness] of [[-5.4, 1], [-5.5, 0]]) {
        gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-8,-8,depth, 18,-8,depth, -8,18,depth]), gl.STATIC_DRAW);
        gl.vertexAttrib4f(color, brightness, brightness, 1, 1);
        gl.drawArrays(gl.TRIANGLES, 0, 3);
      }
      const data = new Uint8Array(4);
      gl.readPixels(2, 2, 1, 1, gl.RGBA, gl.UNSIGNED_BYTE, data);
      return Array.from(data);
    }, vertex);
    assert.deepEqual(pixel, [255, 255, 255, 255], "The front fabric should occlude the darker inner layer");
    console.log("GLSL ES 3.00 shader passed the depth overlap check");
  } finally {
    await page.close();
  }
}

async function play(browser, inPlayer) {
  const mode = inPlayer ? "Player" : "Standalone";
  const page = await browser.newPage({
    viewport: { width: 560, height: 700 }, deviceScaleFactor: inPlayer ? 1 : 2, hasTouch: true, locale: "en-US",
  });
  const errors = [];
  page.on("pageerror", error => errors.push(error.stack ?? error.message));
  page.on("console", message => {
    if (message.type() === "error" || /WARNING: FILEIO:.*Failed|Using fallback projection shader/.test(message.text())) errors.push(message.text());
  });
  page.on("response", response => {
    if (!response.ok()) errors.push(`${response.url()} returned ${response.status()}`);
  });
  await page.addInitScript(installProbes);
  await page.goto(origin + (inPlayer ? "/player" : standalone));
  const game = inPlayer ? page.frame({ name: "game" }) : page.mainFrame();
  const screen = async name => {
    await game.locator("#status[hidden]").waitFor({ state: "attached" });
    try {
      await game.waitForFunction(region => window.hasHighlight(region), highlights[name], { timeout: 10_000 });
    } catch (error) {
      throw new Error(`Expected the ${name} highlight in ${mode}`, { cause: error });
    }
  };
  const release = () => game.evaluate(() => new Promise(resolve =>
    requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
  const press = async (key, next) => {
    await page.keyboard.press(key);
    if (next) await screen(next);
    await release();
  };
  try {
    await screen("menu");
    if (process.env.SUNSKIP_WEB_CAPTURE) {
      await page.screenshot({ path: `${process.env.SUNSKIP_WEB_CAPTURE}/${mode}-menu.png` });
    }
    assert.equal(await game.locator("#status").isHidden(), true);
    assert.equal(await game.evaluate(() => gizletInput.hosted), inPlayer);
    assert.equal(await game.evaluate(() => gizletInput.active()), true);
    assert.equal(await game.locator(".grip:visible").count(), inPlayer ? 0 : 2);
    if (inPlayer) {
      assert.equal(await game.evaluate(() => globalThis.origin), "null");
      assert.equal(await page.evaluate(() => document.activeElement.tagName), "BODY");
    }
    const sizes = inPlayer ? [[640, 480], [1024, 768], [1280, 540], [640, 480]]
      : [[560, 700], [1200, 450], [784, 980], [390, 720]];
    for (const [width, height] of sizes) await checkResize(page, game, inPlayer, width, height);
    if (!inPlayer) {
      await page.locator("#key-labels").click();
      assert.equal(await page.locator("[data-button] kbd:visible").count(), 12);
      assert.match(await page.locator('[data-button="a"] kbd').textContent(), /K/);
      await page.locator('[data-button="a"]').tap();
    } else {
      await page.evaluate(() => player.press("pointer", "a"));
    }
    await screen("player");
    if (inPlayer) await page.evaluate(() => player.release("pointer"));
    await release();
    await press("Escape");
    await press("Tab");
    await screen("player");
    await page.locator(inPlayer ? "body" : "canvas").focus();
    await game.waitForFunction(() => gizletInput.active());
    await press("Backspace", "menu");
    await press("KeyK", "player");
    if (inPlayer) {
      await page.evaluate(() => player.setConfig({
        version: 1, keyboard: { a: ["Space", "Enter"], b: ["KeyK", "Backspace", "KeyJ"] },
      }));
      await press("KeyK", "menu");
      await page.evaluate(() => player.setConfig(null));
    } else {
      await press("KeyJ", "menu");
    }
    const saves = () => page.evaluate(() => (window.saved ?? localStorage)["sunskip.v1"]);
    const toggle = async () => {
      const previous = await saves();
      await press("KeyO");
      await page.waitForFunction(before => (window.saved ?? localStorage)["sunskip.v1"] !== before, previous);
      return saves();
    };
    const first = await toggle();
    assert.equal(Number(first) & (1 << 27), 1 << 27);
    if (inPlayer) {
      const navigation = page.waitForEvent("framenavigated", frame => frame === game);
      await page.evaluate(() => { document.querySelector("iframe").src = document.querySelector("iframe").src; });
      await navigation;
    } else {
      await page.reload();
    }
    await screen("menu");
    assert.equal(await game.evaluate(() => gizletInput.storage.getItem("sunskip.v1")), first);
    const initialRecord = await toggle();
    assert.equal(Number(initialRecord) & (1 << 27), 0);
    console.log(`${mode} passed resize, touch, keyboard and save/reload checks`);
    await press("Enter", "player");
    await press("Space", "setup");
    await press("ArrowDown");
    await press("ArrowDown", "points");
    await press("ArrowLeft");
    await press("Enter", "serve");
    await press("KeyP", "paused");
    await press("KeyP", "serve");
    await page.evaluate(() => {
      Object.defineProperty(document, "hidden", { configurable: true, value: true });
      document.dispatchEvent(new Event("visibilitychange"));
    });
    await game.waitForFunction(() => !gizletInput.active());
    await screen("paused");
    await page.evaluate(() => {
      delete document.hidden;
      document.dispatchEvent(new Event("visibilitychange"));
    });
    await game.waitForFunction(() => gizletInput.active());
    await press("KeyP", "serve");
    await serveWithController(page, game);
    if (process.env.SUNSKIP_WEB_CAPTURE) {
      await page.screenshot({ path: `${process.env.SUNSKIP_WEB_CAPTURE}/${mode}-match.png` });
    }
    await game.waitForFunction(() => audioPeak > 0.01, null, { timeout: 6_000 });
    console.log(`${mode} verified non-silent Web Audio output`);
    const deadline = Date.now() + 180_000;
    while (Date.now() < deadline) {
      await game.waitForFunction(({ record, region }) =>
        gizletInput.storage.getItem("sunskip.v1") !== record || window.hasHighlight(region),
      { record: initialRecord, region: highlights.serve }, { timeout: 60_000 });
      if (await game.evaluate(() => gizletInput.storage.getItem("sunskip.v1")) !== initialRecord) break;
      await press("Enter");
    }
    await page.waitForFunction(record => (window.saved ?? localStorage)["sunskip.v1"] !== record, initialRecord);
    assert.ok((Number(await saves()) & 4095) > 0, "A completed match should save a best rally");
    await press("KeyJ", "menu");
    assert.deepEqual(errors, []);
    console.log(`${mode} passed pause/resume, controller and rumble checks and finished a quick match`);
  } catch (error) {
    const state = await game.evaluate(() => ({
      active: globalThis.gizletInput?.active(), save: globalThis.gizletInput?.storage.getItem("sunskip.v1"),
      status: document.querySelector("#status")?.innerText, viewport: globalThis.gizletViewport,
    })).catch(() => null);
    console.error(mode, state, errors);
    throw error;
  } finally {
    await page.close();
  }
}

if (process.argv[3] === "--serve") {
  console.log(`${origin}${standalone}\n${origin}/player`);
} else {
  let browser;
  try {
    browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
    await checkHandheldShader(browser);
    await play(browser, false);
    await play(browser, true);
  } finally {
    await browser?.close();
    server.close();
  }
}
