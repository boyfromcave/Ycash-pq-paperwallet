// Copyright (c) 2026 The Ycash developers
// Distributed under the MIT software license, see the accompanying
// file LICENSE or https://www.opensource.org/licenses/mit-license.php .
//
// The built offline page, checked as a file (node scripts/test-web.mjs [page.html]):
//   - its one script is the one its Content-Security-Policy names by hash, and the policy
//     forbids every connection;
//   - the page references nothing outside itself;
//   - the embedded WebAssembly module imports nothing;
//   - the module answers the known-answer request with the known sheet (the same vector the
//     native tests check), in every output it returns.
import { readFileSync } from "node:fs";
import { createHash } from "node:crypto";
import assert from "node:assert/strict";

const pagePath = process.argv[2] || "dist/ycash-pq-paperwallet.html";
const page = readFileSync(pagePath, "utf8");
const kat = JSON.parse(readFileSync("web/tests/web_kat.json", "utf8"));

const scripts = [...page.matchAll(/<script>([\s\S]*?)<\/script>/g)].map((m) => m[1]);
assert.equal(scripts.length, 1, "exactly one script");
assert.ok(!/<script[^>]+src=/i.test(page), "no external script");
const csp = page.match(/http-equiv="Content-Security-Policy" content="([^"]+)"/)[1];
const hash = "sha256-" + createHash("sha256").update(scripts[0], "utf8").digest("base64");
assert.ok(csp.includes(`script-src '${hash}' 'wasm-unsafe-eval'`), "the policy names the script by its hash");
assert.ok(csp.startsWith("default-src 'none'") && csp.includes("connect-src 'none'"), "no connection allowed");
assert.ok(!csp.includes("unsafe-eval'") || !/'unsafe-eval'/.test(csp), "no eval");
const withoutModule = page.replace(/const WASM_BASE64 = "[^"]*"/, "");
for (const banned of [/https?:\/\//i, /\bsrc=/i, /\bhref=/i, /url\(/i, /@import/i, /\bfetch\(/, /XMLHttpRequest/, /WebSocket/, /sendBeacon/, /localStorage|sessionStorage|indexedDB|document\.cookie/]) {
  assert.ok(!banned.test(withoutModule), `the page must not contain ${banned}`);
}

const b64 = scripts[0].match(/const WASM_BASE64 = "([^"]+)"/)[1];
const module = new WebAssembly.Module(Buffer.from(b64, "base64"));
assert.deepEqual(WebAssembly.Module.imports(module), [], "the module imports nothing");
const exported = WebAssembly.Module.exports(module).map((e) => e.name);
for (const name of ["memory", "ypw_alloc", "ypw_free", "ypw_generate"]) assert.ok(exported.includes(name), name);

const x = new WebAssembly.Instance(module, {}).exports;
function call(request) {
  const bytes = new TextEncoder().encode(JSON.stringify(request));
  const p = x.ypw_alloc(bytes.length);
  new Uint8Array(x.memory.buffer, p, bytes.length).set(bytes);
  const r = x.ypw_generate(p, bytes.length);
  x.ypw_free(p, bytes.length);
  const len = new DataView(x.memory.buffer).getUint32(r, true);
  const out = new TextDecoder().decode(new Uint8Array(x.memory.buffer, r + 4, len));
  x.ypw_free(r, 4 + len);
  return JSON.parse(out);
}

const res = call(kat.request);
assert.equal(res.ok, true, res.error);
const sheet = JSON.parse(res.json);
assert.equal(sheet.recovery_phrase, kat.recovery_phrase);
assert.deepEqual(sheet.addresses.map((a) => a.address), kat.addresses);
assert.deepEqual(sheet.addresses.map((a) => a.private_key), kat.private_keys);
for (const a of kat.addresses) assert.ok(res.html.includes(a), a);
assert.ok(!/<script|javascript:|\son[a-z]+=/i.test(res.html), "the cards carry no script");

// Without a phrase and without system randomness the module makes nothing.
assert.equal(call({ network: "main", falcon: 1 }).ok, false);
assert.equal(call({ network: "main", falcon: 1, system_entropy: "00".repeat(64) }).ok, false);
assert.equal(call({ network: "main", falcon: 1, phrase: kat.recovery_phrase }).ok, false);
// The phrase alone (with fresh random bytes for the module) gives the recorded sheet again.
const again = call({ ...kat.request, system_entropy: Buffer.from(crypto.getRandomValues(new Uint8Array(64))).toString("hex"), phrase: kat.recovery_phrase });
assert.deepEqual(JSON.parse(again.json).addresses.map((a) => a.private_key), kat.private_keys);
// A sheet per network and mode, from random input, with the right prefixes.
const rnd = () => Buffer.from(crypto.getRandomValues(new Uint8Array(64))).toString("hex");
for (const [network, f, s] of [["main", "sqf", "sqs"], ["test", "tqf", "tqs"], ["regtest", "rqf", "rqs"]]) {
  for (const hd of [true, false]) {
    const r = call({ network, hd, falcon: 1, slh: 1, system_entropy: rnd(), user_entropy: "" });
    assert.equal(r.ok, true, r.error);
    const a = JSON.parse(r.json).addresses.map((e) => e.address);
    assert.ok(a[0].startsWith(f) && a[1].startsWith(s) && a[0].length === 53 && a[1].length === 53, a.join(" "));
    assert.equal(JSON.parse(r.json).recovery_phrase === null, !hd);
  }
}
console.log(`test-web: ok (${pagePath}, ${Buffer.byteLength(page)} bytes, sha256 ${createHash("sha256").update(page).digest("hex")})`);
