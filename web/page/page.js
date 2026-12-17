"use strict";
// The page's only script. The generator is the WebAssembly module in WASM_BASE64; it is
// instantiated with no imports, so it can reach nothing: not the network, not this page.
const WASM_BASE64 = "{{WASM_BASE64}}";
const $ = (id) => document.getElementById(id);
const enc = new TextEncoder(), dec = new TextDecoder();
let wasm = null;
let moves = [];

function status(id, text, cls) { const e = $(id); e.textContent = text; e.className = "status " + (cls || ""); }

function call(request) {
  const x = wasm.exports;
  const bytes = enc.encode(JSON.stringify(request));
  const p = x.ypw_alloc(bytes.length);
  new Uint8Array(x.memory.buffer, p, bytes.length).set(bytes);
  const r = x.ypw_generate(p, bytes.length);
  x.ypw_free(p, bytes.length);
  const len = new DataView(x.memory.buffer).getUint32(r, true);
  const out = dec.decode(new Uint8Array(x.memory.buffer, r + 4, len));
  x.ypw_free(r, 4 + len);
  return JSON.parse(out);
}

function hex(bytes) { return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join(""); }

function generate() {
  $("error").textContent = "";
  if (!(window.crypto && crypto.getRandomValues)) { $("error").textContent = "This browser has no secure random number generator."; return; }
  const system = crypto.getRandomValues(new Uint8Array(64));
  const n = (id) => Math.max(0, Math.min(1000, parseInt($(id).value, 10) || 0));
  const request = {
    network: $("network").value, hd: $("mode").value === "hd",
    falcon: n("falcon"), slh: n("slh"), sapling: n("sapling"), transparent: n("transparent"),
    system_entropy: hex(system), user_entropy: $("entropy").value + "|" + moves.join(","),
    phrase: $("phrase").value,
  };
  let res;
  try { res = call(request); } catch (e) { res = { ok: false, error: "The generator stopped: " + e }; }
  system.fill(0);
  request.system_entropy = ""; request.phrase = "";
  if (!res.ok) { $("error").textContent = res.error; return; }
  $("papercss").textContent = res.css;
  $("out").innerHTML = res.html;   // cards and inline SVG only; the policy above runs no script in it
  $("json").value = res.json; $("json").hidden = true;
  for (const id of ["print", "showjson", "reset"]) $(id).disabled = false;
}

function clearAll() {
  $("out").innerHTML = ""; $("json").value = ""; $("json").hidden = true;
  $("entropy").value = ""; $("phrase").value = ""; moves = []; $("meter").style.width = "0";
  for (const id of ["print", "showjson", "reset"]) $(id).disabled = true;
}

function online() {
  if (navigator.onLine) status("st-online", "This computer appears to be online. Disconnect before making a wallet for real funds.", "warn");
  else status("st-online", "This computer appears to be offline.", "ok");
}

function gather(ev) {
  if (moves.length >= 512) return;
  moves.push(((ev.clientX | 0) ^ ((ev.clientY | 0) << 11) ^ (ev.keyCode | 0)) + ":" + Math.round(performance.now() * 1000));
  $("meter").style.width = Math.min(100, moves.length / 2.56) + "%";
}

async function start() {
  online();
  window.addEventListener("online", online); window.addEventListener("offline", online);
  window.addEventListener("mousemove", gather); window.addEventListener("keydown", gather);
  window.addEventListener("touchmove", (e) => gather(e.touches[0] || e));
  $("go").addEventListener("click", generate);
  $("print").addEventListener("click", () => window.print());
  $("showjson").addEventListener("click", () => { $("json").hidden = !$("json").hidden; $("json").style.minHeight = "240px"; });
  $("reset").addEventListener("click", clearAll);
  try {
    const bytes = Uint8Array.from(atob(WASM_BASE64), (c) => c.charCodeAt(0));
    const module = await WebAssembly.compile(bytes);
    const imports = WebAssembly.Module.imports(module);
    if (imports.length !== 0) throw new Error("the generator module asks for " + imports.length + " import(s); it must ask for none");
    wasm = await WebAssembly.instantiate(module, {});
    status("st-module", "The generator is loaded. It runs inside this page and has no access to the network.", "ok");
    $("go").disabled = false;
  } catch (e) {
    status("st-module", "The generator could not be loaded: " + e, "warn");
  }
}
start();
