// Run from the project root after pnpm build, workbench_chart.py and export_graphs.
// Requires Node 22.18+ and Playwright on NODE_PATH. The page uses the built app.
// Only the desktop IPC is substituted. Both WebGL programs and draws are real.
import { createRequire } from "node:module";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { EFFECT_META, createStep, computeStepOutput } from "../src/types/sumi.ts";

const { chromium } = createRequire(import.meta.url)("playwright");
const root = process.argv[2] || "src-tauri/target/verification";
const out = root + "/workbench";
mkdirSync(out, { recursive: true });
const graphs = JSON.parse(readFileSync(root + "/graphs.json"));
const chart = readFileSync(root + "/chart.png");
const input = { width: chart.readUInt32BE(16), height: chart.readUInt32BE(20) };
const target = { width: Number(process.argv[3] || 800), height: Number(process.argv[4] || 450) };
const cases = EFFECT_META.map(({ kind, label }) => {
  const step = createStep(kind);
  if (kind === 33) Object.assign(step, { scalingType: 2, x: 214, y: 121 });
  if (!graphs[kind]?.length || graphs[kind].some(p => p.id === "browser_passthrough"))
    throw Error("Missing graph for " + label);
  return { name: String(kind).padStart(2, "0") + " " + label, steps: [step] };
});
if (cases.length !== Object.keys(graphs).length) throw Error("Catalogue mismatch");
cases.push(
  { name: "RGB gain", steps: [{ ...createStep(9), params: { r: 0.5 } }] },
  { name: "ArtCNN + CAS", steps: [createStep(14), createStep(4)] },
  { name: "FSR EASU + RCAS", steps: [createStep(28), createStep(29)] }
);
writeFileSync(root + "/profiles.json", JSON.stringify(cases));

function install({ graphs, cases, input, target, url }) {
  const config = { profiles: cases, selected: 0, amount: 100, fps_index: 7, min_fps: 10,
    screenshots_dir: "", screenshot_template: "%PN:20%", full: true, virtual_size: "1920x1080",
    virtual_gpu: false, wine_prefix: "", proton_path: "", steam_id: "", auto_skip_launcher: true,
    launcher_size_ratio: 80, show_fps_overlay: true, fps_overlay_position: "top-right" };
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
    transformCallback: () => 1, unregisterCallback: () => {},
    async invoke(cmd, args) {
      switch (cmd) {
        case "get_config": return config;
        case "get_system_capabilities": return { has_x11: true };
        case "list_monitors": return [{ index: 0, name: "Display", scale_factor: 1, ...target }];
        case "list_windows": case "list_proton_runners": return [];
        case "plugin:dialog|open": return "chart.png";
        case "read_image_preview": return window.testImage ?? { path: "chart.png", data_url: url, ...input };
        case "update_config": return args.config;
        case "get_effect_graph": return graphs[args.kind];
        case "plugin:event|listen": return 1;
        case "plugin:event|unlisten": case "plugin:window|is_maximized": return false;
        default: throw Error("Unhandled IPC " + cmd);
      }
    },
  };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener() {} };
  // Read the last off-screen texture before the default framebuffer is discarded.
  // The texture already has row zero at the top. Only the screen needs a Y flip.
  function png(gl, w, h, flip) {
    const bytes = new Uint8Array(w * h * 4);
    gl.readPixels(0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, bytes);
    const canvas = document.createElement("canvas");
    canvas.width = w;
    canvas.height = h;
    const ctx = canvas.getContext("2d");
    const data = ctx.createImageData(w, h);
    for (let y = 0; y < h; y++) {
      const row = (flip ? h - y - 1 : y) * w * 4;
      data.data.set(bytes.subarray(row, row + w * 4), y * w * 4);
    }
    ctx.putImageData(data, 0, 0);
    return canvas.toDataURL().split(",")[1];
  }
  const proto = WebGL2RenderingContext.prototype;
  const draw = proto.drawArrays;
  let last, count = 0;
  proto.drawArrays = function (...args) {
    draw.apply(this, args);
    const fbo = this.getParameter(this.FRAMEBUFFER_BINDING);
    if (fbo) {
      last = { fbo, viewport: this.getParameter(this.VIEWPORT) };
      count++;
    } else {
      const prog = this.getParameter(this.CURRENT_PROGRAM);
      const uniform = key => this.getUniform(prog, this.getUniformLocation(prog, key));
      window.view = { zoom: uniform("zoom"), split: uniform("split"), pan: [...uniform("pan")],
        width: this.drawingBufferWidth, fit: [...uniform("fit")] };
      if (!last) return;
      const [, , w, h] = last.viewport;
      const screen = png(this, this.drawingBufferWidth, this.drawingBufferHeight, true);
      this.bindFramebuffer(this.READ_FRAMEBUFFER, last.fbo);
      const output = png(this, w, h, false);
      this.bindFramebuffer(this.READ_FRAMEBUFFER, null);
      window.sample = { w, h, count, output, screen, error: this.getError() };
      last = null;
      count = 0;
    }
  };
}

const browser = await chromium.launch({
  executablePath: process.env.CHROMIUM || "/usr/bin/chromium",
  args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader", "--disable-dev-shm-usage"],
});
try {
  const page = await browser.newPage({ viewport: { width: 1220, height: 860 }, reducedMotion: "reduce" });
  const errors = [];
  page.on("pageerror", e => errors.push(e.message));
  page.on("console", m => {
    if (m.type() === "error" || /GL_INVALID|CONTEXT_LOST/.test(m.text())) errors.push(m.text());
  });
  await page.route("**/*", route => {
    const path = new URL(route.request().url()).pathname;
    if (path === "/") return route.fulfill({ path: "dist/index.html" });
    if (path.startsWith("/assets/")) return route.fulfill({ path: "dist" + path });
    return route.fulfill({ status: 204, body: "" });
  });
  await page.addInitScript(install, { graphs, cases, input, target, url: "data:image/png;base64," + chart.toString("base64") });
  await page.goto("http://localhost/", { waitUntil: "networkidle" });
  console.log("UI", (await page.locator("body").innerText()).slice(0, 80), errors);
  await page.getByRole("button", { name: "截图预览" }).click({ timeout: 3500 });
  await page.getByText("浏览本地图片").click({ timeout: 3500 });
  const rows = [];
  for (const [index, profile] of cases.entries()) {
    if (index > 0) {
      await page.evaluate(() => { window.sample = null; });
      await page.locator("aside").getByText(profile.name, { exact: true }).click();
    }
    await page.waitForFunction(() => window.sample || document.querySelector("canvas + [role=alert]"), null, { timeout: 45000 });
    const { output, screen, ...row } = await page.evaluate(() => window.sample || { error: document.querySelector("canvas + [role=alert]").innerText });
    const expected = profile.steps.reduce((size, step) => computeStepOutput(step, size, target), input);
    const passes = profile.steps.reduce((n, step) => n + graphs[step.kind].length, 0);
    row.ok = row.error === 0 && row.count === passes && row.w === expected.width && row.h === expected.height;
    console.log(profile.name, row.ok ? "OK" : "FAIL", row.w, row.h, row.count, row.error || "");
    rows.push({ index, name: profile.name, ...row });
    if (output) {
      writeFileSync(out + "/" + index + ".png", Buffer.from(output, "base64"));
      writeFileSync(out + "/split-" + index + ".png", Buffer.from(screen, "base64"));
    }
    if (index === 14) await page.screenshot({ path: out + "/ui.png" });
  }
  // Exercise the controls through the same component, including a ResizeObserver redraw.
  const canvas = page.locator("canvas");
  const bounds = await canvas.boundingBox();
  const drag = async (from, to, dy) => {
    await page.mouse.move(bounds.x + from * bounds.width, bounds.y + bounds.height / 2);
    await page.mouse.down();
    await page.mouse.move(bounds.x + to * bounds.width, bounds.y + bounds.height / 2 + dy, { steps: 5 });
    await page.mouse.up();
  };
  await drag(0.5, 0.38, 0);
  await page.waitForFunction(() => Math.abs(window.view.split - 0.38) < 0.01);
  await page.getByRole("button", { name: "1×", exact: true }).click();
  await page.waitForFunction(() => window.view.zoom === 2);
  await drag(0.65, 0.65, 32);
  await page.waitForFunction(() => window.view.pan[1] < -0.05);
  await page.setViewportSize({ width: 1050, height: 820 });
  await page.waitForFunction(w => window.view.width < w && window.view.zoom === 2 &&
    window.view.pan[1] < -0.05 && Math.abs(window.view.split - 0.38) < 0.01, bounds.width);
  await page.getByRole("button", { name: "2×", exact: true }).click();
  await page.waitForFunction(() => window.view.zoom === 3);
  await page.getByRole("button", { name: "3×", exact: true }).click();
  await page.waitForFunction(() => window.view.zoom === 1 && window.view.pan[1] === 0);
  console.log("Split, zoom, pan, resize and reset OK");

  // Make a 2x result wider than the old 4096 cutoff. Check both ends.
  await page.evaluate(() => {
    const canvas = document.createElement("canvas");
    canvas.width = 2051;
    canvas.height = 33;
    const ctx = canvas.getContext("2d");
    ctx.fillStyle = "#d02030";
    ctx.fillRect(0, 0, 1024, 33);
    ctx.fillStyle = "#3070e0";
    ctx.fillRect(1024, 0, 1027, 33);
    window.testImage = { path: "wide.png", width: 2051, height: 33, data_url: canvas.toDataURL() };
    window.sample = null;
  });
  await page.getByText("更换图片", { exact: true }).click();
  await page.waitForFunction(() => window.sample);
  for (const i of [14, 15, 16]) {
    await page.evaluate(() => { window.sample = null; });
    await page.locator("aside").getByText(cases[i].name, { exact: true }).click();
    await page.waitForFunction(() => window.sample);
    const wide = await page.evaluate(() => window.sample);
    if (wide.w !== 4102 || wide.h !== 66 || wide.error || wide.count !== 8)
      throw Error("Wide ArtCNN failed " + i);
    writeFileSync(out + "/wide-" + i + ".png", Buffer.from(wide.output, "base64"));
  }
  console.log("ArtCNN wide images OK");
  writeFileSync(out + "/draws.json", JSON.stringify({ input, target, rows, errors }, null, 2));
  if (errors.length) console.error(errors);
  if (errors.length || rows.some(row => !row.ok)) process.exitCode = 1;
} finally {
  await browser.close();
}
