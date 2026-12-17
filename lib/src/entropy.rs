// Copyright (c) 2026 The Ycash developers
// Distributed under the MIT software license, see the accompanying
// file LICENSE or https://www.opensource.org/licenses/mit-license.php .

//! Randomness: the operating system's generator, mixed with whatever the user typed.
//!
//! The mix is HKDF-SHA256 (RFC 5869, YEW's `pq::hkdf_sha256`): the OS bytes are the input key
//! material and the user's text is the salt. The result is as unpredictable as the better of the
//! two: user text cannot weaken good OS randomness, and adds to it if the OS generator is weak.
//! Every key then takes its bytes from that root under its own label and counter, so no two
//! keys share bytes and a longer run never re-uses a shorter run's stream.

use yew_core::keys::{sha256, wipe};
use yew_core::pq::hkdf_sha256;

/// The least OS randomness [`Entropy::mix`] accepts.
pub const MIN_SYSTEM_BYTES: usize = 32;

const ROOT_INFO: &[u8] = b"ycash-pq-paperwallet v1 root";
const SALT_TAG: &[u8] = b"ycash-pq-paperwallet v1 user entropy";

/// A root of mixed randomness and the count of draws made from it. Wiped on drop.
pub struct Entropy {
    root: [u8; 32],
    draws: u64,
}

impl Drop for Entropy {
    fn drop(&mut self) {
        wipe(&mut self.root);
    }
}

impl std::fmt::Debug for Entropy {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Entropy(..)")
    }
}

impl Entropy {
    /// 64 bytes from the operating system's generator, mixed with `user` (may be empty).
    /// Fails, and generates nothing, when the OS generator does.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_os(user: &[u8]) -> Result<Entropy, String> {
        let mut system = [0u8; 64];
        getrandom::getrandom(&mut system)
            .map_err(|e| format!("the operating system's random number generator failed: {e}"))?;
        let e = Entropy::mix(&system, user);
        wipe(&mut system);
        e
    }

    /// Mix `system` (at least [`MIN_SYSTEM_BYTES`] from a cryptographic generator: the OS's, or
    /// the browser's `crypto.getRandomValues` in the web build) with `user`.
    pub fn mix(system: &[u8], user: &[u8]) -> Result<Entropy, String> {
        if system.len() < MIN_SYSTEM_BYTES {
            return Err(format!(
                "{} bytes of system randomness, need at least {MIN_SYSTEM_BYTES}",
                system.len()
            ));
        }
        if system.iter().all(|b| *b == system[0]) {
            return Err("the system randomness is constant: refusing to make keys from it".into());
        }
        let mut tagged = SALT_TAG.to_vec();
        tagged.extend_from_slice(user);
        let mut salt = sha256(&tagged);
        wipe(&mut tagged);
        let mut root = [0u8; 32];
        hkdf_sha256(&salt, system, ROOT_INFO, &mut root);
        wipe(&mut salt);
        Ok(Entropy { root, draws: 0 })
    }

    /// Fill `out` with fresh bytes for `label`. Each call is its own HKDF expansion (info =
    /// label ‖ 0x00 ‖ draw counter), so calls never overlap.
    pub fn fill(&mut self, label: &str, out: &mut [u8]) {
        let mut info = label.as_bytes().to_vec();
        info.push(0);
        info.extend_from_slice(&self.draws.to_be_bytes());
        self.draws += 1;
        hkdf_sha256(&[], &self.root, &info, out);
    }

    /// An independent child generator (one per worker thread of the vanity search).
    pub fn fork(&mut self, label: &str) -> Entropy {
        let mut root = [0u8; 32];
        self.fill(label, &mut root);
        Entropy { root, draws: 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixing_is_deterministic_and_both_inputs_matter() {
        let draw = |sys: &[u8], user: &[u8]| {
            let mut out = [0u8; 48];
            Entropy::mix(sys, user).unwrap().fill("k", &mut out);
            out
        };
        let a: Vec<u8> = (0u8..64).collect();
        let b: Vec<u8> = (1u8..65).collect();
        assert_eq!(draw(&a, b"x"), draw(&a, b"x"));
        assert_ne!(draw(&a, b"x"), draw(&a, b"y"));
        assert_ne!(draw(&a, b"x"), draw(&b, b"x"));
        assert_ne!(draw(&a, b""), draw(&a, b"x"));
    }

    #[test]
    fn draws_and_labels_never_repeat() {
        let sys: Vec<u8> = (0u8..64).collect();
        let mut e = Entropy::mix(&sys, b"").unwrap();
        let mut seen = std::collections::HashSet::new();
        for label in ["a", "b"] {
            for _ in 0..50 {
                let mut out = [0u8; 32];
                e.fill(label, &mut out);
                assert!(seen.insert(out));
            }
        }
        let mut child = e.fork("worker");
        let mut out = [0u8; 32];
        child.fill("a", &mut out);
        assert!(seen.insert(out));
    }

    #[test]
    fn weak_system_input_is_refused() {
        assert!(Entropy::mix(&[1u8; 16], b"plenty of user text").is_err());
        assert!(Entropy::mix(&[0u8; 64], b"plenty of user text").is_err());
        assert!(Entropy::mix(&[7u8; 64], b"").is_err());
    }

    #[test]
    fn the_os_generator_gives_different_roots() {
        let mut a = [0u8; 32];
        let mut b = [0u8; 32];
        Entropy::from_os(b"").unwrap().fill("k", &mut a);
        Entropy::from_os(b"").unwrap().fill("k", &mut b);
        assert_ne!(a, b);
    }
}
