// Copyright (c) 2026 The Ycash developers
// Distributed under the MIT software license, see the accompanying
// file LICENSE or https://www.opensource.org/licenses/mit-license.php .

//! The generator behind the offline web page.
//!
//! One function, [`handle`]: a JSON request in, a JSON response out. The page draws 64 bytes
//! from the browser's `crypto.getRandomValues`, adds whatever the user typed or moved, and
//! passes both in; the module mixes them ([`Entropy::mix`]) and makes the sheet. The compiled
//! module has no imports at all: it cannot reach the network, the clock, storage or the page.
//! The page checks that before it runs it.
//!
//! Request: `{"network": "main"|"test"|"regtest", "hd": bool, "falcon": n, "slh": n,
//! "sapling": n, "transparent": n, "system_entropy": "<hex, at least 32 bytes>",
//! "user_entropy": "<text>", "phrase": "<optional recovery phrase to print>"}`. The random bytes
//! are required with a phrase too.
//! Response: `{"ok": true, "html": "<the cards>", "css": "<their stylesheet>", "json": "<the
//! sheet as JSON text>"}` or `{"ok": false, "error": "<why>"}`.

use serde_json::{json, Value};
use ycash_pq_paperlib::{
    from_phrase, generate, wallet_html_body, Entropy, Network, Request, PAPER_CSS,
};

fn count(v: &Value, name: &str) -> Result<u32, String> {
    match &v[name] {
        Value::Null => Ok(0),
        n => n
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .ok_or_else(|| format!("{name} is not a count")),
    }
}

fn run(request: &str) -> Result<Value, String> {
    let v: Value = serde_json::from_str(request).map_err(|e| format!("bad request: {e}"))?;
    let network = v["network"]
        .as_str()
        .and_then(Network::from_name)
        .ok_or("unknown network")?;
    let req = Request {
        network,
        hd: v["hd"].as_bool().unwrap_or(true),
        falcon: count(&v, "falcon")?,
        slh: count(&v, "slh")?,
        sapling: count(&v, "sapling")?,
        transparent: count(&v, "transparent")?,
    };
    // The page always sends its random bytes, also with a phrase to print: transparent key
    // derivation blinds its curve arithmetic with randomness (`abi::seed`).
    let mut system = yew_core::keys::unhex(v["system_entropy"].as_str().unwrap_or(""))
        .map_err(|e| format!("system_entropy: {e}"))?;
    let user = v["user_entropy"].as_str().unwrap_or("");
    let entropy = Entropy::mix(&system, user.as_bytes());
    #[cfg(target_arch = "wasm32")]
    abi::seed(&system, user);
    yew_core::keys::wipe(&mut system);
    let mut entropy = entropy?;
    let wallet = match v["phrase"].as_str().filter(|p| !p.trim().is_empty()) {
        Some(phrase) => from_phrase(&req, phrase),
        None => generate(&req, &mut entropy),
    }
    .map_err(|e| e.to_string())?;
    Ok(json!({
        "ok": true,
        "html": wallet_html_body(&wallet),
        "css": PAPER_CSS,
        "json": wallet.to_json_string(),
    }))
}

/// Answer one request (see the module documentation). Never panics on bad input.
pub fn handle(request: &str) -> String {
    run(request)
        .unwrap_or_else(|e| json!({"ok": false, "error": e}))
        .to_string()
}

/// The module's interface to the page: three exported functions over its own memory, and no
/// import. Strings cross as UTF-8 in buffers the module allocates.
#[cfg(target_arch = "wasm32")]
mod abi {
    use std::sync::Mutex;
    use ycash_pq_paperlib::Entropy;

    /// The module's own randomness: a stream derived from the request's random bytes, under
    /// its own salt, so it shares nothing with the stream the keys are drawn from.
    static POOL: Mutex<Option<Entropy>> = Mutex::new(None);

    /// Start the module's randomness for this request.
    pub(super) fn seed(system: &[u8], user: &str) {
        let salt = format!("module randomness|{user}");
        if let Ok(mut pool) = POOL.lock() {
            *pool = Entropy::mix(system, salt.as_bytes()).ok();
        }
    }

    /// `getrandom` 0.2 (`rand` 0.8: the mnemonic generator and the signer, neither of which
    /// this module calls). No code path draws from it; if one ever did, it would fail here
    /// rather than produce a weak key.
    fn refuse(_: &mut [u8]) -> Result<(), getrandom::Error> {
        Err(getrandom::Error::UNSUPPORTED)
    }
    getrandom::register_custom_getrandom!(refuse);

    /// `getrandom` 0.3 (`rand` 0.9 under secp256k1, which blinds its context with it when a
    /// transparent key is derived): served from [`POOL`], and refused before a request seeded
    /// it. The bytes never become key material.
    #[no_mangle]
    unsafe extern "Rust" fn __getrandom_v03_custom(
        dest: *mut u8,
        len: usize,
    ) -> Result<(), getrandom_03::Error> {
        let mut pool = POOL.lock().map_err(|_| getrandom_03::Error::UNSUPPORTED)?;
        let pool = pool.as_mut().ok_or(getrandom_03::Error::UNSUPPORTED)?;
        pool.fill("getrandom", std::slice::from_raw_parts_mut(dest, len));
        Ok(())
    }

    /// A buffer of `len` bytes for the page to write a request into.
    #[no_mangle]
    pub extern "C" fn ypw_alloc(len: usize) -> *mut u8 {
        let mut v = vec![0u8; len.max(1)];
        let p = v.as_mut_ptr();
        std::mem::forget(v);
        p
    }

    /// Wipe and free a buffer from [`ypw_alloc`] or [`ypw_generate`] (`len` as allocated; for a
    /// response, 4 plus its length).
    ///
    /// # Safety
    /// `ptr` and `len` must be exactly what the allocation returned and was asked for.
    #[no_mangle]
    pub unsafe extern "C" fn ypw_free(ptr: *mut u8, len: usize) {
        let mut v = Vec::from_raw_parts(ptr, len.max(1), len.max(1));
        yew_core::keys::wipe(&mut v);
    }

    /// Answer the request in `ptr[..len]` (UTF-8 JSON). Returns a buffer: the response's length
    /// as 4 little-endian bytes, then the response (UTF-8 JSON).
    ///
    /// # Safety
    /// `ptr[..len]` must be a live buffer from [`ypw_alloc`].
    #[no_mangle]
    pub unsafe extern "C" fn ypw_generate(ptr: *const u8, len: usize) -> *mut u8 {
        let request = String::from_utf8_lossy(std::slice::from_raw_parts(ptr, len));
        let response = super::handle(&request);
        let mut out = Vec::with_capacity(4 + response.len());
        out.extend_from_slice(&(response.len() as u32).to_le_bytes());
        out.extend_from_slice(response.as_bytes());
        let mut out = out.into_boxed_slice();
        let p = out.as_mut_ptr();
        std::mem::forget(out);
        p
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The request the page test (scripts/test-web.mjs) sends to the compiled module; the
    /// addresses must be the same there as here.
    const KAT: &str = include_str!("../tests/web_kat.json");

    #[test]
    fn the_known_answer_request_gives_the_known_addresses() {
        let kat: Value = serde_json::from_str(KAT).unwrap();
        let out: Value = serde_json::from_str(&handle(&kat["request"].to_string())).unwrap();
        assert_eq!(out["ok"], true, "{out}");
        let sheet: Value = serde_json::from_str(out["json"].as_str().unwrap()).unwrap();
        assert_eq!(sheet["recovery_phrase"], kat["recovery_phrase"]);
        let got: Vec<&str> = sheet["addresses"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a["address"].as_str().unwrap())
            .collect();
        let want: Vec<&str> = kat["addresses"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap())
            .collect();
        assert_eq!(got, want);
        assert!(out["html"].as_str().unwrap().contains(want[0]));
        assert!(!out["css"].as_str().unwrap().is_empty());
    }

    #[test]
    fn bad_requests_are_answered_not_panicked_on() {
        for bad in [
            "",
            "{}",
            r#"{"network":"main"}"#,
            r#"{"network":"main","falcon":1,"system_entropy":"00"}"#,
            r#"{"network":"main","falcon":1,"system_entropy":"zz"}"#,
            r#"{"network":"mars","falcon":1}"#,
            r#"{"network":"main","falcon":-1}"#,
            r#"{"network":"main","falcon":1,"phrase":"one two three"}"#,
            r#"{"network":"main","falcon":1,"phrase":"abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about"}"#,
        ] {
            let out: Value = serde_json::from_str(&handle(bad)).unwrap();
            assert_eq!(out["ok"], false, "{bad}");
            assert!(out["error"].is_string());
        }
    }
}
