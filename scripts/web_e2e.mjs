#!/usr/bin/env node
/**
 * Real headless Chrome (WebGPU + DOM) E2E test for `lumina-ui`'s browser stack.
 *
 * Zero npm dependencies (Node 22+ built-in `http`, `crypto`, `WebSocket`).
 * Verifies end-to-end against a real `trunk build --features devtools` bundle:
 *   1. WebGPU `<canvas>` mounts with non-zero dimensions and zero JS/WASM panics.
 *   2. `WasmDevToolsClient` reverse-connects over WebSocket and delivers a live `WidgetSnapshot`.
 *   3. `WebAccessibilityBridge` publishes semantic ARIA controls into the live DOM.
 *   4. Clicking a text field hands focus + `ImeFieldIdentity` to `WebIme`'s `<input>`/`<textarea>`,
 *      hides the shadow twin (`aria-hidden="true"`), and delivers real browser text + IME commits
 *      into the live WASM `TextFieldState`.
 *   5. `InspectorCommand::InjectInput` over WebSocket returns a clean `InputAck`.
 *   6. `InspectorCommand::CaptureScreenshot` completes async WebGPU swapchain readback and returns
 *      a valid, non-empty PNG.
 *
 * Usage:
 *   node scripts/web_e2e.mjs [path/to/dist]
 */

import crypto from "node:crypto";
import fs from "node:fs";
import http from "node:http";
import os from "node:os";
import path from "node:path";
import { spawn } from "node:child_process";

const DIST_DIR = path.resolve(process.argv[2] || "examples/form_demo_web/dist");
const TIMEOUT_MS = Number(process.env.LUMINA_E2E_TIMEOUT_MS || 60_000);
const WS_GUID = "258EAFA5-E914-47DA-95CA-C5AB0DC85B11";

const MIME_TYPES = {
  ".html": "text/html; charset=utf-8",
  ".js": "application/javascript; charset=utf-8",
  ".mjs": "application/javascript; charset=utf-8",
  ".wasm": "application/wasm",
  ".css": "text/css; charset=utf-8",
  ".svg": "image/svg+xml",
  ".png": "image/png",
  ".json": "application/json; charset=utf-8",
  ".otf": "font/otf",
  ".ttf": "font/ttf",
  ".woff2": "font/woff2",
};

function assert(cond, msg) {
  if (!cond) throw new Error(`Assertion failed: ${msg}`);
}

function sleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

function findChrome() {
  if (process.env.LUMINA_CHROME && fs.existsSync(process.env.LUMINA_CHROME)) {
    return process.env.LUMINA_CHROME;
  }
  const candidates = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "/usr/bin/google-chrome",
    "/usr/bin/google-chrome-stable",
    "/usr/bin/chromium",
    "/usr/bin/chromium-browser",
    "/snap/bin/chromium",
  ];
  for (const p of candidates) {
    if (fs.existsSync(p)) return p;
  }
  const pathDirs = (process.env.PATH || "").split(path.delimiter);
  for (const name of ["google-chrome", "google-chrome-stable", "chromium", "chromium-browser"]) {
    for (const dir of pathDirs) {
      const full = path.join(dir, name);
      if (fs.existsSync(full)) return full;
    }
  }
  throw new Error("Could not find Chrome/Chromium binary (set LUMINA_CHROME to override)");
}

// ---------------------------------------------------------------------------
// Static loopback HTTP server for trunk `dist/`
// ---------------------------------------------------------------------------
function startStaticServer(rootDir) {
  return new Promise((resolve, reject) => {
    const server = http.createServer((req, res) => {
      const urlPath = (req.url || "/").split("?")[0];
      const rel = urlPath === "/" ? "index.html" : urlPath.replace(/^\/+/, "");
      const filePath = path.resolve(rootDir, rel);
      if (!filePath.startsWith(rootDir)) {
        res.writeHead(403);
        res.end("Forbidden");
        return;
      }
      fs.readFile(filePath, (err, data) => {
        if (err) {
          res.writeHead(404);
          res.end("Not Found");
          return;
        }
        const ext = path.extname(filePath).toLowerCase();
        res.writeHead(200, {
          "Content-Type": MIME_TYPES[ext] || "application/octet-stream",
          "Cache-Control": "no-store",
        });
        res.end(data);
      });
    });
    server.on("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      resolve({ server, port });
    });
  });
}

// ---------------------------------------------------------------------------
// Minimal RFC 6455 loopback WebSocket listener for `WasmDevToolsClient`
// ---------------------------------------------------------------------------
function encodeWsTextFrame(text) {
  const payload = Buffer.from(text, "utf8");
  const len = payload.length;
  let header;
  if (len < 126) {
    header = Buffer.from([0x81, len]);
  } else if (len < 65536) {
    header = Buffer.alloc(4);
    header[0] = 0x81;
    header[1] = 126;
    header.writeUInt16BE(len, 2);
  } else {
    header = Buffer.alloc(10);
    header[0] = 0x81;
    header[1] = 127;
    header.writeBigUInt64BE(BigInt(len), 2);
  }
  return Buffer.concat([header, payload]);
}

function encodeWsPongFrame(payload) {
  const len = payload.length;
  const header = Buffer.from([0x8a, len]);
  return Buffer.concat([header, payload]);
}

function startDevToolsWsServer() {
  return new Promise((resolve, reject) => {
    let activeSocket = null;
    let wsClosed = false;
    let totalReceived = 0;
    const recentTypes = [];
    const messages = [];
    const waiters = [];
    let connectWaiters = [];

    function pushMessage(msg) {
      totalReceived++;
      if (msg && msg.type) {
        recentTypes.push(msg.type);
        if (recentTypes.length > 20) recentTypes.shift();
      }
      for (let i = 0; i < waiters.length; i++) {
        if (waiters[i].pred(msg)) {
          const w = waiters.splice(i, 1)[0];
          clearTimeout(w.timer);
          w.resolve(msg);
          return;
        }
      }
      messages.push(msg);
    }

    const server = http.createServer((_req, res) => {
      res.writeHead(426);
      res.end("Upgrade Required");
    });

    server.on("upgrade", (req, socket) => {
      const key = req.headers["sec-websocket-key"];
      if (!key) {
        socket.destroy();
        return;
      }
      const accept = crypto
        .createHash("sha1")
        .update(key + WS_GUID)
        .digest("base64");
      socket.write(
        "HTTP/1.1 101 Switching Protocols\r\n" +
          "Upgrade: websocket\r\n" +
          "Connection: Upgrade\r\n" +
          `Sec-WebSocket-Accept: ${accept}\r\n\r\n`,
      );
      activeSocket = socket;
      wsClosed = false;
      socket.on("close", () => {
        wsClosed = true;
      });
      for (const fn of connectWaiters.splice(0)) fn();

      let buf = Buffer.alloc(0);
      let fragChunks = [];

      socket.on("data", (chunk) => {
        buf = Buffer.concat([buf, chunk]);
        while (buf.length >= 2) {
          const b0 = buf[0];
          const b1 = buf[1];
          const fin = (b0 & 0x80) !== 0;
          const opcode = b0 & 0x0f;
          const masked = (b1 & 0x80) !== 0;
          let payloadLen = b1 & 0x7f;
          let offset = 2;

          if (payloadLen === 126) {
            if (buf.length < 4) return;
            payloadLen = buf.readUInt16BE(2);
            offset = 4;
          } else if (payloadLen === 127) {
            if (buf.length < 10) return;
            payloadLen = Number(buf.readBigUInt64BE(2));
            offset = 10;
          }

          const maskBytes = masked ? 4 : 0;
          if (buf.length < offset + maskBytes + payloadLen) return;

          const mask = masked ? buf.subarray(offset, offset + 4) : null;
          offset += maskBytes;
          const raw = Buffer.from(buf.subarray(offset, offset + payloadLen));
          buf = buf.subarray(offset + payloadLen);

          if (mask) {
            for (let i = 0; i < raw.length; i++) {
              raw[i] ^= mask[i & 3];
            }
          }

          if (opcode === 0x8) {
            socket.end();
            return;
          }
          if (opcode === 0x9) {
            socket.write(encodeWsPongFrame(raw));
            continue;
          }
          if (opcode === 0xa) {
            continue;
          }
          if (opcode === 0x1 || opcode === 0x0) {
            fragChunks.push(raw);
            if (fin) {
              const full = Buffer.concat(fragChunks).toString("utf8");
              fragChunks = [];
              try {
                pushMessage(JSON.parse(full));
              } catch (err) {
                console.error("Failed to parse DevTools WS JSON:", err);
              }
            }
          }
        }
      });
    });

    server.on("error", reject);
    server.listen(0, "127.0.0.1", () => {
      const { port } = server.address();
      resolve({
        server,
        port,
        waitForConnect(timeoutMs = TIMEOUT_MS) {
          if (activeSocket) return Promise.resolve();
          return new Promise((res, rej) => {
            const onConnect = () => {
              clearTimeout(t);
              res();
            };
            const t = setTimeout(() => {
              const i = connectWaiters.indexOf(onConnect);
              if (i >= 0) connectWaiters.splice(i, 1);
              rej(new Error(`WasmDevToolsClient did not connect within ${timeoutMs}ms`));
            }, timeoutMs);
            connectWaiters.push(onConnect);
          });
        },
        send(obj) {
          assert(activeSocket, "DevTools WebSocket not connected");
          activeSocket.write(encodeWsTextFrame(JSON.stringify(obj)));
        },
        drainMatching(pred) {
          for (let i = messages.length - 1; i >= 0; i--) {
            if (pred(messages[i])) messages.splice(i, 1);
          }
        },
        waitForMessage(pred, label, timeoutMs = TIMEOUT_MS) {
          const idx = messages.findIndex(pred);
          if (idx >= 0) {
            return Promise.resolve(messages.splice(idx, 1)[0]);
          }
          return new Promise((res, rej) => {
            const waiter = { pred, resolve: res, timer: null };
            waiter.timer = setTimeout(() => {
              const i = waiters.indexOf(waiter);
              if (i >= 0) waiters.splice(i, 1);
              rej(new Error(`Timed out waiting for DevTools message: ${label}`));
            }, timeoutMs);
            waiters.push(waiter);
          });
        },
        stats() {
          return { connected: Boolean(activeSocket) && !wsClosed, wsClosed, totalReceived, recentTypes };
        },
        close() {
          if (activeSocket) activeSocket.destroy();
          server.close();
        },
      });
    });
  });
}

// ---------------------------------------------------------------------------
// Minimal CDP client over Node 22 built-in WebSocket
// ---------------------------------------------------------------------------
async function connectCdp(wsUrl) {
  const ws = new WebSocket(wsUrl);
  await new Promise((resolve, reject) => {
    ws.addEventListener("open", resolve, { once: true });
    ws.addEventListener("error", (e) => reject(new Error(`CDP WS error: ${e.message || e}`)), {
      once: true,
    });
  });

  let nextId = 1;
  const pending = new Map();
  const listeners = new Map();

  ws.addEventListener("message", (ev) => {
    const msg = JSON.parse(String(ev.data));
    if (msg.id !== undefined && pending.has(msg.id)) {
      const { resolve, reject } = pending.get(msg.id);
      pending.delete(msg.id);
      if (msg.error) {
        reject(new Error(`CDP ${msg.error.code}: ${msg.error.message}`));
      } else {
        resolve(msg.result);
      }
    } else if (msg.method) {
      const fns = listeners.get(msg.method);
      if (fns) for (const fn of fns) fn(msg.params);
    }
  });

  return {
    send(method, params = {}) {
      const id = nextId++;
      return new Promise((resolve, reject) => {
        pending.set(id, { resolve, reject });
        ws.send(JSON.stringify({ id, method, params }));
      });
    },
    on(method, fn) {
      if (!listeners.has(method)) listeners.set(method, []);
      listeners.get(method).push(fn);
    },
    async evaluate(expression) {
      const res = await this.send("Runtime.evaluate", {
        expression,
        awaitPromise: true,
        returnByValue: true,
      });
      if (res.exceptionDetails) {
        throw new Error(
          `JS eval exception: ${res.exceptionDetails.exception?.description || res.exceptionDetails.text}`,
        );
      }
      return res.result?.value;
    },
    close() {
      ws.close();
    },
  };
}

function launchChrome(chromePath, profileDir) {
  const args = [
    "--headless=new",
    "--remote-debugging-port=0",
    "--no-first-run",
    "--no-default-browser-check",
    "--disable-extensions",
    "--disable-background-networking",
    "--disable-background-timer-throttling",
    "--disable-renderer-backgrounding",
    "--disable-backgrounding-occluded-windows",
    "--disable-dev-shm-usage",
    "--window-size=900,900",
    `--user-data-dir=${profileDir}`,
    "about:blank",
  ];
  if (process.platform === "linux") {
    args.splice(
      4,
      0,
      "--no-sandbox",
      "--disable-gpu-sandbox",
      "--use-angle=swiftshader",
      "--enable-unsafe-swiftshader",
      "--use-vulkan=swiftshader",
      "--enable-features=Vulkan",
      "--enable-unsafe-webgpu",
    );
  }
  return spawn(chromePath, args, { stdio: ["ignore", "pipe", "pipe"] });
}

async function waitForDevToolsPort(child, timeoutMs = 20_000) {
  let stderrBuf = "";
  return new Promise((resolve, reject) => {
    const timer = setTimeout(
      () => reject(new Error(`Chrome did not print DevTools listening port.\nStderr:\n${stderrBuf}`)),
      timeoutMs,
    );
    child.stderr.on("data", (chunk) => {
      stderrBuf += chunk.toString("utf8");
      const m = stderrBuf.match(/DevTools listening on (ws:\/\/[^\s]+)/);
      if (m) {
        clearTimeout(timer);
        resolve(m[1]);
      }
    });
    child.on("exit", (code) => {
      clearTimeout(timer);
      reject(new Error(`Chrome exited early (${code}).\nStderr:\n${stderrBuf}`));
    });
  });
}

// Recursively collect nodes from a `WidgetSnapshot` tree.
function flattenSnapshot(node, out = []) {
  if (!node) return out;
  out.push(node);
  if (Array.isArray(node.children)) {
    for (const child of node.children) flattenSnapshot(child, out);
  }
  return out;
}

function hasTextInTree(nodes, needle) {
  return nodes.some(
    (n) =>
      (typeof n.text === "string" && n.text.includes(needle)) ||
      (typeof n.label === "string" && n.label.includes(needle)) ||
      (typeof n.value === "string" && n.value.includes(needle)),
  );
}

async function main() {
  assert(
    fs.existsSync(path.join(DIST_DIR, "index.html")),
    `Missing ${path.join(DIST_DIR, "index.html")} — run \`trunk build --features devtools\` first`,
  );

  const chromePath = findChrome();
  const profileDir = fs.mkdtempSync(path.join(os.tmpdir(), "lumina-web-e2e-"));
  const { server: httpServer, port: httpPort } = await startStaticServer(DIST_DIR);
  const wsServer = await startDevToolsWsServer();
  const chrome = launchChrome(chromePath, profileDir);

  let cdp = null;
  const pageErrors = [];
  const consoleErrors = [];
  const consoleAll = [];
  const chromeStderr = [];
  chrome.stderr.on("data", (chunk) => {
    for (const line of chunk.toString("utf8").split("\n")) {
      if (line.trim()) {
        chromeStderr.push(line.trim());
        if (chromeStderr.length > 40) chromeStderr.shift();
      }
    }
  });

  try {
    const browserWsUrl = await waitForDevToolsPort(chrome);
    const cdpPort = new URL(browserWsUrl).port;
    const targetsResp = await fetch(`http://127.0.0.1:${cdpPort}/json/list`);
    const targets = await targetsResp.json();
    const pageTarget = targets.find((t) => t.type === "page");
    assert(pageTarget && pageTarget.webSocketDebuggerUrl, "No CDP page target found");

    cdp = await connectCdp(pageTarget.webSocketDebuggerUrl);
    await cdp.send("Page.enable");
    await cdp.send("Runtime.enable");
    await cdp.send("Log.enable");

    cdp.on("Runtime.exceptionThrown", (params) => {
      const desc =
        params.exceptionDetails?.exception?.description ||
        params.exceptionDetails?.text ||
        JSON.stringify(params);
      // winit intentionally throws this sentinel exception once when handing
      // control from `run_app()` to the browser's `requestAnimationFrame` loop.
      if (desc.includes("Using exceptions for control flow, don't mind me")) {
        return;
      }
      pageErrors.push(desc);
    });
    cdp.on("Runtime.consoleAPICalled", (params) => {
      const text = (params.args || []).map((a) => a.value ?? a.description ?? "").join(" ");
      consoleAll.push(`[${params.type}] ${text}`);
      if (consoleAll.length > 40) consoleAll.shift();
      if (params.type === "error" || text.includes("panicked at")) {
        consoleErrors.push(`[${params.type}] ${text}`);
      }
    });
    cdp.on("Log.entryAdded", (params) => {
      const e = params.entry || {};
      consoleAll.push(`[log:${e.level}] ${e.text || ""}`);
      if (consoleAll.length > 40) consoleAll.shift();
    });

    const appUrl = `http://127.0.0.1:${httpPort}/?devtools=${wsServer.port}`;
    console.log(`[e2e] Navigating headless Chrome to ${appUrl}`);
    await cdp.send("Page.navigate", { url: appUrl });

    // 1. Wait for `<canvas>` with configured non-default size (not HTML's initial 300x150)
    const deadline = Date.now() + TIMEOUT_MS;
    let canvasInfo = null;
    while (Date.now() < deadline) {
      if (pageErrors.length > 0) break;
      canvasInfo = await cdp.evaluate(`(() => {
        const c = document.querySelector("canvas");
        if (!c) return null;
        const r = c.getBoundingClientRect();
        return { width: c.width, height: c.height, cssW: r.width, cssH: r.height };
      })()`);
      if (canvasInfo && canvasInfo.width >= 400 && canvasInfo.height >= 400 && canvasInfo.cssW > 0) {
        break;
      }
      await sleep(150);
    }
    assert(pageErrors.length === 0, `Page threw uncaught exceptions:\n${pageErrors.join("\n")}`);
    assert(
      canvasInfo && canvasInfo.width > 0 && canvasInfo.height > 0,
      `Canvas failed to mount with non-zero dimensions: ${JSON.stringify(canvasInfo)}`,
    );
    console.log(
      `[e2e] PASS 1/6: WebGPU canvas mounted (${canvasInfo.width}x${canvasInfo.height} phys, ${Math.round(canvasInfo.cssW)}x${Math.round(canvasInfo.cssH)} CSS)`,
    );

    // 2. Wait for `WasmDevToolsClient` reverse-connect & live `WidgetSnapshot`
    await wsServer.waitForConnect(TIMEOUT_MS);
    wsServer.drainMatching((m) => m.type === "Snapshot");
    wsServer.send({ type: "Command", method: "RequestSnapshot" });
    const snapMsg = await wsServer.waitForMessage((m) => m.type === "Snapshot", "initial Snapshot");
    const nodes = flattenSnapshot(snapMsg.root);
    assert(nodes.length >= 10, `Expected rich form_demo snapshot, got only ${nodes.length} nodes`);
    assert(
      hasTextInTree(nodes, "Ada Lovelace"),
      "Initial form_demo snapshot missing expected text field value 'Ada Lovelace'",
    );
    console.log(`[e2e] PASS 2/6: WasmDevToolsClient connected & delivered WidgetSnapshot (${nodes.length} nodes)`);

    // 3. Verify `WebAccessibilityBridge` published semantic ARIA DOM nodes
    const a11yInfo = await cdp.evaluate(`(() => {
      const textboxes = document.querySelectorAll('[role="textbox"]').length;
      const buttons = document.querySelectorAll('[role="button"]').length;
      const ariaNodes = document.querySelectorAll('[role]').length;
      return { textboxes, buttons, ariaNodes };
    })()`);
    assert(
      a11yInfo.textboxes >= 1 && a11yInfo.buttons >= 1,
      `WebAccessibilityBridge missing semantic ARIA nodes: ${JSON.stringify(a11yInfo)}`,
    );
    console.log(
      `[e2e] PASS 3/6: WebAccessibilityBridge published ARIA DOM (${a11yInfo.ariaNodes} role nodes: ${a11yInfo.textboxes} textboxes, ${a11yInfo.buttons} buttons)`,
    );

    // 4. Click the "Ada Lovelace" text field via real browser mouse events, verify `WebIme` +
    //    `ImeFieldIdentity` handoff and real typing + IME commit.
    const nameNode = nodes.find(
      (n) =>
        typeof n.text === "string" &&
        n.text.includes("Ada Lovelace") &&
        Array.isArray(n.bounds) &&
        n.bounds[2] > 20 &&
        n.bounds[3] > 10,
    );
    assert(nameNode, "Could not locate laid-out 'Ada Lovelace' text node in snapshot");
    const clickX = nameNode.bounds[0] + Math.min(nameNode.bounds[2] * 0.5, 80);
    const clickY = nameNode.bounds[1] + nameNode.bounds[3] * 0.5;

    await cdp.send("Input.dispatchMouseEvent", {
      type: "mouseMoved",
      x: clickX,
      y: clickY,
    });
    await cdp.send("Input.dispatchMouseEvent", {
      type: "mousePressed",
      x: clickX,
      y: clickY,
      button: "left",
      clickCount: 1,
    });
    await cdp.send("Input.dispatchMouseEvent", {
      type: "mouseReleased",
      x: clickX,
      y: clickY,
      button: "left",
      clickCount: 1,
    });
    // Poll until both WebIme has focused `<input>`/`<textarea>` AND the next
    // frame's WebAccessibilityBridge publish has hidden the shadow twin (SwiftShader
    // CPU frames can take >250 ms on CI runners).
    let imeFocusInfo = null;
    const focusDeadline = Date.now() + 15_000;
    while (Date.now() < focusDeadline) {
      imeFocusInfo = await cdp.evaluate(`(() => {
        const active = document.activeElement;
        const hiddenTwins = document.querySelectorAll('[role="textbox"][aria-hidden="true"]').length;
        return {
          tag: active ? active.tagName.toLowerCase() : null,
          ariaLabel: active ? active.getAttribute("aria-label") : null,
          placeholder: active ? active.getAttribute("placeholder") : null,
          hiddenTwins,
        };
      })()`);
      if (
        (imeFocusInfo.tag === "input" || imeFocusInfo.tag === "textarea") &&
        imeFocusInfo.hiddenTwins >= 1
      ) {
        break;
      }
      await sleep(150);
    }
    assert(
      imeFocusInfo.tag === "input" || imeFocusInfo.tag === "textarea",
      `Expected WebIme to focus an <input>/<textarea> after clicking text field, got: ${JSON.stringify(imeFocusInfo)}`,
    );
    assert(
      imeFocusInfo.hiddenTwins >= 1,
      `Expected WebAccessibilityBridge to hide focused field's shadow twin (aria-hidden="true"), got: ${JSON.stringify(imeFocusInfo)}`,
    );

    // Drain old snapshots BEFORE typing so we capture the frame produced by typing itself.
    wsServer.drainMatching((m) => m.type === "Snapshot");

    // Type plain text + IME composition through Chrome's real input pipeline
    await cdp.send("Input.dispatchKeyEvent", {
      type: "keyDown",
      key: "!",
      text: "!",
      unmodifiedText: "!",
      code: "Digit1",
      windowsVirtualKeyCode: 49,
    });
    await cdp.send("Input.dispatchKeyEvent", {
      type: "keyUp",
      key: "!",
      code: "Digit1",
      windowsVirtualKeyCode: 49,
    });
    await cdp.send("Input.imeSetComposition", {
      text: "日本",
      selectionStart: 2,
      selectionEnd: 2,
    });
    await cdp.send("Input.insertText", { text: "日本" });

    // Wait for a post-typing snapshot containing both ASCII and IME committed text,
    // nudging RequestSnapshot periodically in case the app already settled on an earlier frame.
    let matchedAfterType = false;
    let lastAdaAfter = [];
    const typeDeadline = Date.now() + 25_000;
    while (Date.now() < typeDeadline) {
      wsServer.send({ type: "Command", method: "RequestSnapshot" });
      try {
        const snap = await wsServer.waitForMessage((m) => m.type === "Snapshot", "post-typing Snapshot", 2500);
        const afterTypeNodes = flattenSnapshot(snap.root);
        lastAdaAfter = afterTypeNodes
          .filter((n) => typeof n.text === "string" && n.text.includes("Ada"))
          .map((n) => n.text);
        if (hasTextInTree(afterTypeNodes, "!") && hasTextInTree(afterTypeNodes, "日本")) {
          matchedAfterType = true;
          break;
        }
      } catch {
        // Retry until deadline.
      }
    }
    assert(
      matchedAfterType,
      `Typed ASCII + IME committed text did not appear in live WASM WidgetSnapshot (adaAfter=${JSON.stringify(lastAdaAfter)}, imeFocus=${JSON.stringify(imeFocusInfo)})`,
    );
    console.log(
      `[e2e] PASS 4/6: WebIme focused <${imeFocusInfo.tag}> (label=${JSON.stringify(imeFocusInfo.ariaLabel)}, hiddenTwins=${imeFocusInfo.hiddenTwins}) and committed ASCII + IME text into WASM state`,
    );

    // 5. Synthetic `InjectInput` over WebSocket (`WasmDevToolsClient` -> `drain_input`)
    wsServer.send({
      type: "Command",
      method: "InjectInput",
      seq: 42,
      input: { input: "KeyPress", key: "tab" },
    });
    const ackMsg = await wsServer.waitForMessage(
      (m) => m.type === "InputAck" && m.seq === 42,
      "InputAck(42)",
    );
    assert(!ackMsg.error, `InjectInput returned error: ${ackMsg.error}`);
    console.log("[e2e] PASS 5/6: InjectInput over WasmDevToolsClient acknowledged cleanly (seq=42)");

    // 6. Async WebGPU swapchain screenshot readback (`CaptureScreenshot`)
    wsServer.send({ type: "Command", method: "CaptureScreenshot" });
    const shotMsg = await wsServer.waitForMessage(
      (m) => m.type === "Screenshot" || m.type === "ScreenshotFailed",
      "Screenshot",
    );
    assert(
      shotMsg.type === "Screenshot",
      `CaptureScreenshot failed: ${shotMsg.reason || JSON.stringify(shotMsg)}`,
    );
    const pngBytes = Buffer.from(shotMsg.png_base64, "base64");
    const pngMagic = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
    assert(
      pngBytes.length > 512 && pngBytes.subarray(0, 8).equals(pngMagic),
      `Invalid PNG returned from WebGPU swapchain readback (${pngBytes.length} bytes)`,
    );
    assert(
      shotMsg.width > 0 && shotMsg.height > 0,
      `Invalid screenshot dimensions: ${shotMsg.width}x${shotMsg.height}`,
    );
    console.log(
      `[e2e] PASS 6/6: Async WebGPU CaptureScreenshot returned valid PNG (${shotMsg.width}x${shotMsg.height}, ${pngBytes.length} bytes)`,
    );

    assert(pageErrors.length === 0, `Uncaught JS exceptions:\n${pageErrors.join("\n")}`);
    assert(consoleErrors.length === 0, `Console/WASM errors:\n${consoleErrors.join("\n")}`);
    console.log("[e2e] ALL 6 BROWSER E2E CHECKS PASSED WITH ZERO ERRORS.");
  } catch (err) {
    console.error("[e2e] Diagnostics on failure:");
    console.error("  wsStats:", JSON.stringify(wsServer.stats()));
    if (pageErrors.length) console.error("  pageErrors:\n    " + pageErrors.join("\n    "));
    if (consoleErrors.length) console.error("  consoleErrors:\n    " + consoleErrors.join("\n    "));
    if (consoleAll.length) console.error("  recentConsole:\n    " + consoleAll.slice(-15).join("\n    "));
    if (chromeStderr.length) console.error("  chromeStderr:\n    " + chromeStderr.slice(-15).join("\n    "));
    throw err;
  } finally {
    if (cdp) cdp.close();
    wsServer.close();
    httpServer.close();
    chrome.kill("SIGKILL");
    await new Promise((r) => {
      if (chrome.exitCode !== null || chrome.killed) {
        chrome.once("exit", r);
        setTimeout(r, 1000);
      } else {
        r();
      }
    });
    try {
      fs.rmSync(profileDir, { recursive: true, force: true, maxRetries: 5, retryDelay: 100 });
    } catch {
      // Best-effort temp profile cleanup.
    }
  }
}

main().catch((err) => {
  console.error("[e2e] FAILED:", err);
  process.exit(1);
});
