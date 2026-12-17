#!/usr/bin/env python3
# Copyright (c) 2026 The Ycash developers
# Distributed under the MIT software license, see the accompanying
# file LICENSE or https://www.opensource.org/licenses/mit-license.php .
"""Assemble the offline page: embed the module in the script, the script in the template, and
name the script by its SHA-256 in the page's Content-Security-Policy.

usage: assemble-page.py <module.wasm> <template.html> <page.js> <out.html>
"""
import base64
import hashlib
import re
import sys


def main() -> None:
    wasm_path, template_path, js_path, out_path = sys.argv[1:5]
    wasm = open(wasm_path, "rb").read()
    if wasm[:4] != b"\0asm":
        sys.exit(f"{wasm_path} is not a WebAssembly module")
    version = re.search(r'^version = "([^"]+)"', open("Cargo.toml").read(), re.M).group(1)
    script = open(js_path, encoding="utf-8").read().replace(
        "{{WASM_BASE64}}", base64.b64encode(wasm).decode("ascii")
    )
    if "</script" in script.lower():
        sys.exit("the script would end its own element")
    digest = base64.b64encode(hashlib.sha256(script.encode("utf-8")).digest()).decode("ascii")
    page = open(template_path, encoding="utf-8").read()
    for key, value in (
        ("{{SCRIPT_HASH}}", f"sha256-{digest}"),
        ("{{VERSION}}", version),
        ("{{SCRIPT}}", script),
    ):
        if page.count(key) != 1:
            sys.exit(f"the template must contain {key} exactly once")
        page = page.replace(key, value)
    with open(out_path, "w", encoding="utf-8", newline="\n") as f:
        f.write(page)
    print(
        f"{out_path}: {len(page.encode('utf-8'))} bytes, module {len(wasm)} bytes, "
        f"sha256 {hashlib.sha256(page.encode('utf-8')).hexdigest()}"
    )


if __name__ == "__main__":
    main()
