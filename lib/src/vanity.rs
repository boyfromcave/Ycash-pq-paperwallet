// Copyright (c) 2026 The Ycash developers
// Distributed under the MIT software license, see the accompanying
// file LICENSE or https://www.opensource.org/licenses/mit-license.php .

//! Vanity addresses: a post-quantum address whose text continues with a chosen prefix after
//! its network and scheme characters (`sqf` + prefix). A search over fresh random key seeds, on
//! as many threads as asked for; the result has no recovery phrase.

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::Arc;

use yew_core::keys::{self, wipe};
use yew_core::params::Network;
use yew_core::pq::{PqKeyId, SEED_SIZE};

use crate::wallet::{pq_entry, Entry, Error, Kind, Wallet};
use crate::Entropy;

const BASE58: &str = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz";

/// The longest prefix searched for: each character multiplies the work by about 58.
pub const MAX_VANITY: usize = 6;

/// Check a vanity request and return the full start the address must have (`sqf` + `prefix`).
/// Refused: a kind that is not post-quantum, a character outside Base58, a prefix too long to
/// find, and a prefix no address of this network and scheme can start with (the characters
/// after `sqf` do not take every value: the address is a number in a fixed range).
pub fn vanity_feasible(network: Network, kind: Kind, prefix: &str) -> Result<String, Error> {
    let scheme = kind.pq_scheme().ok_or_else(|| {
        Error::Request("vanity addresses are made for post-quantum addresses only".into())
    })?;
    if prefix.is_empty() || prefix.len() > MAX_VANITY {
        return Err(Error::Request(format!(
            "a vanity prefix is 1 to {MAX_VANITY} characters"
        )));
    }
    if let Some(c) = prefix.chars().find(|c| !BASE58.contains(*c)) {
        return Err(Error::Request(format!(
            "'{c}' cannot appear in an address (Base58 has no 0, O, I or l)"
        )));
    }
    let edge = |byte: u8| {
        keys::encode_pq_yec(
            network,
            &PqKeyId {
                scheme,
                hash: [byte; 32],
            },
        )
        .ok_or_else(|| Error::Key("the scheme has no address on this network".into()))
    };
    // Base58's alphabet is in ASCII order and every address has the same length, so the
    // addresses of one version are exactly the strings between these two.
    let (lo, hi) = (edge(0x00)?, edge(0xff)?);
    let target = format!("{}{prefix}", &lo[..3]);
    let n = target.len();
    if lo[..3] != hi[..3] || target.as_str() < &lo[..n] || target.as_str() > &hi[..n] {
        return Err(Error::Request(format!(
            "no {} address starts with {target}: after {} the next characters run from {} to {}",
            kind.name(),
            &lo[..3],
            &lo[3..n],
            &hi[3..n]
        )));
    }
    Ok(target)
}

fn search(
    network: Network,
    kind: Kind,
    target: &str,
    mut entropy: Entropy,
    stop: &AtomicBool,
    tried: &AtomicU64,
) -> Option<Entry> {
    while !stop.load(Ordering::Relaxed) {
        let mut seed = [0u8; SEED_SIZE];
        entropy.fill("vanity key seed", &mut seed);
        let entry = pq_entry(network, kind, &seed, "random".into());
        wipe(&mut seed);
        tried.fetch_add(1, Ordering::Relaxed);
        match entry {
            Ok(e) if e.address.starts_with(target) => return Some(e),
            Ok(_) => {}
            Err(_) => return None,
        }
    }
    None
}

/// Search for one address of `kind` that starts with its three fixed characters and then
/// `prefix`, on `threads` threads. `progress` is called about once a second with the number of
/// keys tried so far.
pub fn vanity(
    network: Network,
    kind: Kind,
    prefix: &str,
    threads: u32,
    entropy: &mut Entropy,
    progress: &dyn Fn(u64),
) -> Result<Wallet, Error> {
    let target = vanity_feasible(network, kind, prefix)?;
    let stop = Arc::new(AtomicBool::new(false));
    let tried = Arc::new(AtomicU64::new(0));
    let (tx, rx) = mpsc::channel();
    let mut workers = Vec::new();
    for i in 0..threads.clamp(1, 256) {
        let (stop, tried, tx, target) = (stop.clone(), tried.clone(), tx.clone(), target.clone());
        let child = entropy.fork(&format!("vanity worker {i}"));
        workers.push(std::thread::spawn(move || {
            let found = search(network, kind, &target, child, &stop, &tried);
            let _ = tx.send(found);
        }));
    }
    drop(tx);
    let mut found = None;
    let mut live = workers.len();
    while live > 0 && found.is_none() {
        match rx.recv_timeout(std::time::Duration::from_secs(1)) {
            Ok(Some(e)) => found = Some(e),
            Ok(None) => live -= 1,
            Err(mpsc::RecvTimeoutError::Timeout) => progress(tried.load(Ordering::Relaxed)),
            Err(mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    stop.store(true, Ordering::Relaxed);
    for w in workers {
        let _ = w.join();
    }
    let entry =
        found.ok_or_else(|| Error::Key("the vanity search stopped without a key".into()))?;
    Ok(Wallet {
        network,
        phrase: None,
        entries: vec![entry],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entropy() -> Entropy {
        let sys: Vec<u8> = (0u8..64).collect();
        Entropy::mix(&sys, b"vanity").unwrap()
    }

    #[test]
    fn requests_are_checked_before_any_work() {
        let f = |k, p| vanity_feasible(Network::Mainnet, k, p);
        assert!(f(Kind::Sapling, "a").is_err());
        assert!(f(Kind::Falcon, "").is_err());
        assert!(f(Kind::Falcon, "0").is_err());
        assert!(f(Kind::Falcon, "l").is_err());
        assert!(f(Kind::Falcon, "2222222").is_err());
        // Every network and scheme has at least one reachable next character, and the fixed
        // three are the rule-of-thumb prefixes.
        for (network, want) in [
            (Network::Mainnet, ["sqf", "sqs"]),
            (Network::Testnet, ["tqf", "tqs"]),
            (Network::Regtest, ["rqf", "rqs"]),
        ] {
            for (kind, want) in [Kind::Falcon, Kind::SlhDsa].into_iter().zip(want) {
                let ok: Vec<String> = BASE58
                    .chars()
                    .filter_map(|c| vanity_feasible(network, kind, &c.to_string()).ok())
                    .collect();
                assert!(
                    !ok.is_empty() && ok.iter().all(|t| t.starts_with(want)),
                    "{ok:?}"
                );
            }
        }
    }

    #[test]
    fn a_search_finds_an_address_with_the_prefix_and_its_seed_rebuilds_it() {
        // Pick a prefix the range allows, one character long: a few dozen keys at most.
        let c = BASE58
            .chars()
            .find(|c| vanity_feasible(Network::Regtest, Kind::Falcon, &c.to_string()).is_ok())
            .unwrap();
        let w = vanity(
            Network::Regtest,
            Kind::Falcon,
            &c.to_string(),
            2,
            &mut entropy(),
            &|_| {},
        )
        .unwrap();
        assert_eq!(w.phrase, None);
        let e = &w.entries[0];
        assert!(e.address.starts_with(&format!("rqf{c}")));
        let seed: [u8; SEED_SIZE] = keys::unhex(e.secret.split_once(':').unwrap().1)
            .unwrap()
            .try_into()
            .unwrap();
        assert_eq!(
            pq_entry(w.network, e.kind, &seed, "random".into()).unwrap(),
            *e
        );
    }
}
