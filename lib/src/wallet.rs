// Copyright (c) 2026 The Ycash developers
// Distributed under the MIT software license, see the accompanying
// file LICENSE or https://www.opensource.org/licenses/mit-license.php .

//! Generation: a request, randomness, and YEW's key layer.
//!
//! Two modes, as the Sapling paper wallet this follows had:
//!
//! - **HD** (the default): one 24-word recovery phrase; every address on the sheet derives from
//!   it the way YEW derives it, so the phrase alone restores the sheet in YEW and `yewd`:
//!   post-quantum key `i` is `HKDF-SHA256(BIP39 seed, "Ycash PQ key" ‖ scheme ‖ i)` (the node's
//!   `DerivePQSeed`), Sapling is ZIP-32 `m/32'/347'/0'`, transparent is BIP44 `m/44'/347'/0'/0/i`.
//!   Each address's own secret is printed too, for a wallet that imports single keys (`ycashd`).
//! - **No HD** (`hd = false`): every address has its own random secret and there is no phrase.

use yew_core::keys::{self, wipe, Chain, KeyRing};
use yew_core::params::Network;
use yew_core::pq::{PqKey, PqSeedRoot, SCHEME_FN_DSA_512, SCHEME_SLH_DSA_SHA2_128S, SEED_SIZE};
use yew_core::shielded_keys::SaplingAccount;

use crate::Entropy;

/// The most addresses one sheet holds.
pub const MAX_ADDRESSES: u32 = 1_000;

/// What can go wrong: a bad request, or a key layer refusal.
#[derive(Debug)]
pub enum Error {
    /// The request asks for nothing, for too much, or for something that does not exist.
    Request(String),
    /// YEW's key layer refused (a bad recovery phrase, an encoding failure).
    Key(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Request(s) | Error::Key(s) => f.write_str(s),
        }
    }
}

impl std::error::Error for Error {}

fn key_err(e: impl std::fmt::Display) -> Error {
    Error::Key(e.to_string())
}

/// The kind of address.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Post-quantum, FN-DSA-512 (Falcon): `sqf…` (testnet `tqf…`, regtest `rqf…`).
    Falcon,
    /// Post-quantum, SLH-DSA-SHA2-128s: `sqs…` (testnet `tqs…`, regtest `rqs…`).
    SlhDsa,
    /// Sapling shielded: `ys1…`. Not post-quantum.
    Sapling,
    /// Transparent: `s1…`. Not post-quantum.
    Transparent,
}

impl Kind {
    /// The `type` of the JSON output and the command line.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Falcon => "falcon",
            Kind::SlhDsa => "slh-dsa",
            Kind::Sapling => "sapling",
            Kind::Transparent => "transparent",
        }
    }

    /// The signature scheme or pool, as printed.
    pub fn scheme_name(self) -> &'static str {
        match self {
            Kind::Falcon => "FN-DSA-512 (Falcon)",
            Kind::SlhDsa => "SLH-DSA-SHA2-128s",
            Kind::Sapling => "Sapling",
            Kind::Transparent => "secp256k1 (transparent)",
        }
    }

    /// The post-quantum scheme byte (`1` SLH-DSA-SHA2-128s, `2` FN-DSA-512), if it is one.
    pub fn pq_scheme(self) -> Option<u8> {
        match self {
            Kind::Falcon => Some(SCHEME_FN_DSA_512),
            Kind::SlhDsa => Some(SCHEME_SLH_DSA_SHA2_128S),
            _ => None,
        }
    }

    /// Whether the address is post-quantum.
    pub fn is_post_quantum(self) -> bool {
        self.pq_scheme().is_some()
    }

    /// The node RPC that imports this kind's secret.
    pub fn import_rpc(self) -> &'static str {
        match self {
            Kind::Falcon | Kind::SlhDsa => "z_importpqkey",
            Kind::Sapling => "z_importkey",
            Kind::Transparent => "importprivkey",
        }
    }

    /// What the secret is, as printed.
    pub fn secret_name(self) -> &'static str {
        match self {
            Kind::Falcon | Kind::SlhDsa => "Private key seed",
            Kind::Sapling => "Spending key",
            Kind::Transparent => "Private key (WIF)",
        }
    }
}

/// How many addresses of each kind, on which network, in which mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Request {
    /// The network the addresses are for.
    pub network: Network,
    /// One recovery phrase for the whole sheet (`true`), or a secret per address.
    pub hd: bool,
    /// FN-DSA-512 addresses.
    pub falcon: u32,
    /// SLH-DSA-SHA2-128s addresses.
    pub slh: u32,
    /// Sapling addresses.
    pub sapling: u32,
    /// Transparent addresses.
    pub transparent: u32,
}

impl Request {
    /// One FN-DSA-512 address on `network`, HD.
    pub fn new(network: Network) -> Request {
        Request {
            network,
            hd: true,
            falcon: 1,
            slh: 0,
            sapling: 0,
            transparent: 0,
        }
    }

    fn check(&self) -> Result<(), Error> {
        let total = [self.falcon, self.slh, self.sapling, self.transparent]
            .iter()
            .try_fold(0u32, |a, n| a.checked_add(*n));
        match total {
            Some(0) => Err(Error::Request("no address requested".into())),
            Some(n) if n <= MAX_ADDRESSES => Ok(()),
            _ => Err(Error::Request(format!(
                "at most {MAX_ADDRESSES} addresses per sheet"
            ))),
        }
    }
}

/// One address and its secret.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// Position on the sheet, from 0.
    pub num: u32,
    /// The kind of address.
    pub kind: Kind,
    /// The address to receive at.
    pub address: String,
    /// The same key's Yellowback (YED) address (`ybf…`), for an FN-DSA-512 key.
    pub yed_address: Option<String>,
    /// The secret, in the form its import RPC takes: `<scheme>:<96 hex digits>` for a
    /// post-quantum key, the encoded extended spending key for Sapling, the WIF for transparent.
    pub secret: String,
    /// How the key was made: its derivation from the recovery phrase, or `random`.
    pub derivation: String,
}

/// A sheet: the recovery phrase (HD mode) and the addresses.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wallet {
    /// The network.
    pub network: Network,
    /// The 24-word recovery phrase every entry derives from; `None` without HD.
    pub phrase: Option<String>,
    /// The addresses, post-quantum first.
    pub entries: Vec<Entry>,
}

fn pq_secret(scheme: u8, seed: &[u8; SEED_SIZE]) -> String {
    format!("{scheme}:{}", keys::hex(seed))
}

/// The entry of a post-quantum key made from `seed` (the 48-byte keygen seed).
pub(crate) fn pq_entry(
    network: Network,
    kind: Kind,
    seed: &[u8; SEED_SIZE],
    derivation: String,
) -> Result<Entry, Error> {
    let scheme = kind
        .pq_scheme()
        .ok_or_else(|| Error::Request(format!("{} is not a post-quantum kind", kind.name())))?;
    let id = PqKey::from_seed(scheme, seed).map_err(key_err)?.id();
    let address = keys::encode_pq_yec(network, &id)
        .ok_or_else(|| Error::Key("the scheme has no address on this network".into()))?;
    let yed_address = match kind {
        Kind::Falcon => keys::encode_pq_yellowback(network, &id),
        _ => None,
    };
    Ok(Entry {
        num: 0,
        kind,
        address,
        yed_address,
        secret: pq_secret(scheme, seed),
        derivation,
    })
}

fn sapling_entries(
    account: &SaplingAccount,
    count: u32,
    hd: bool,
    out: &mut Vec<Entry>,
) -> Result<(), Error> {
    let mut next = 0u64;
    for _ in 0..count {
        let (j, address) = account.address_at(next).map_err(key_err)?;
        next = j + 1;
        out.push(Entry {
            num: 0,
            kind: Kind::Sapling,
            address,
            yed_address: None,
            secret: account.spending_key().to_string(),
            derivation: if hd {
                format!("ZIP-32 m/32'/347'/0', diversifier index {j}")
            } else {
                "random".into()
            },
        });
    }
    Ok(())
}

fn transparent_entry(
    network: Network,
    ring: &KeyRing,
    index: u32,
    hd: bool,
) -> Result<Entry, Error> {
    let key = ring.key(Chain::External, index).map_err(key_err)?;
    Ok(Entry {
        num: 0,
        kind: Kind::Transparent,
        address: key.address_s(network),
        yed_address: None,
        secret: key.wif(network),
        derivation: if hd {
            format!("BIP44 m/44'/347'/0'/0/{index}")
        } else {
            "random".into()
        },
    })
}

fn number(mut entries: Vec<Entry>) -> Vec<Entry> {
    for (i, e) in entries.iter_mut().enumerate() {
        e.num = i as u32;
    }
    entries
}

/// The sheet of an existing recovery phrase (12 to 24 BIP39 English words, no passphrase): the
/// addresses YEW shows for it. `request.hd` is ignored: a phrase is HD by definition.
pub fn from_phrase(request: &Request, phrase: &str) -> Result<Wallet, Error> {
    request.check()?;
    let network = request.network;
    let phrase = phrase.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut seed = keys::seed_from_mnemonic(&phrase, "").map_err(key_err)?;
    let result = (|| {
        let mut entries = Vec::new();
        let root = PqSeedRoot::from_seed(&seed);
        for (kind, count) in [(Kind::Falcon, request.falcon), (Kind::SlhDsa, request.slh)] {
            let scheme = kind.pq_scheme().expect("a post-quantum kind");
            for i in 0..count {
                let mut s = root.derive(scheme, i);
                let e = pq_entry(
                    network,
                    kind,
                    &s,
                    format!("Ycash PQ key, scheme {scheme}, index {i}"),
                );
                wipe(&mut s);
                entries.push(e?);
            }
        }
        if request.sapling > 0 {
            let account = SaplingAccount::from_seed(&seed, network).map_err(key_err)?;
            sapling_entries(&account, request.sapling, true, &mut entries)?;
        }
        if request.transparent > 0 {
            let ring = KeyRing::from_seed(&seed).map_err(key_err)?;
            for i in 0..request.transparent {
                entries.push(transparent_entry(network, &ring, i, true)?);
            }
        }
        Ok(entries)
    })();
    wipe(&mut seed);
    Ok(Wallet {
        network,
        phrase: Some(phrase),
        entries: number(result?),
    })
}

/// A new sheet from `entropy`.
pub fn generate(request: &Request, entropy: &mut Entropy) -> Result<Wallet, Error> {
    request.check()?;
    let network = request.network;
    if request.hd {
        let mut e = [0u8; 32];
        entropy.fill("recovery phrase", &mut e);
        let phrase = keys::mnemonic_from_entropy(&e).map_err(key_err);
        wipe(&mut e);
        return from_phrase(request, &phrase?);
    }
    let mut entries = Vec::new();
    for (kind, count) in [(Kind::Falcon, request.falcon), (Kind::SlhDsa, request.slh)] {
        for _ in 0..count {
            let mut s = [0u8; SEED_SIZE];
            entropy.fill("post-quantum key seed", &mut s);
            let e = pq_entry(network, kind, &s, "random".into());
            wipe(&mut s);
            entries.push(e?);
        }
    }
    for _ in 0..request.sapling {
        let mut s = [0u8; 32];
        entropy.fill("sapling seed", &mut s);
        let account = SaplingAccount::from_seed(&s, network).map_err(key_err);
        wipe(&mut s);
        sapling_entries(&account?, 1, false, &mut entries)?;
    }
    for _ in 0..request.transparent {
        let mut s = [0u8; 64];
        entropy.fill("transparent seed", &mut s);
        let ring = KeyRing::from_seed(&s).map_err(key_err);
        wipe(&mut s);
        entries.push(transparent_entry(network, &ring?, 0, false)?);
    }
    Ok(Wallet {
        network,
        phrase: None,
        entries: number(entries),
    })
}

impl Wallet {
    /// The sheet as a JSON value: `generator`, `network`, `recovery_phrase` (or null) and
    /// `addresses`, each `{num, type, scheme, post_quantum, address, private_key, import,
    /// derivation}` plus `yed_address` for an FN-DSA-512 key.
    pub fn to_json(&self) -> serde_json::Value {
        let addresses: Vec<serde_json::Value> = self
            .entries
            .iter()
            .map(|e| {
                let mut o = serde_json::json!({
                    "num": e.num,
                    "type": e.kind.name(),
                    "scheme": e.kind.scheme_name(),
                    "post_quantum": e.kind.is_post_quantum(),
                    "address": e.address,
                    "private_key": e.secret,
                    "import": e.kind.import_rpc(),
                    "derivation": e.derivation,
                });
                if let Some(y) = &e.yed_address {
                    o["yed_address"] = serde_json::Value::String(y.clone());
                }
                o
            })
            .collect();
        serde_json::json!({
            "generator": crate::generator(),
            "network": self.network.chain_name(),
            "recovery_phrase": self.phrase,
            "addresses": addresses,
        })
    }

    /// [`Wallet::to_json`], pretty-printed, with a final newline.
    pub fn to_json_string(&self) -> String {
        let mut s = serde_json::to_string_pretty(&self.to_json()).expect("a JSON value prints");
        s.push('\n');
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entropy() -> Entropy {
        let sys: Vec<u8> = (0u8..64).collect();
        Entropy::mix(&sys, b"test").unwrap()
    }

    fn all(network: Network, hd: bool) -> Request {
        Request {
            network,
            hd,
            falcon: 2,
            slh: 2,
            sapling: 2,
            transparent: 2,
        }
    }

    #[test]
    fn prefixes_follow_the_network_and_the_scheme() {
        for (network, f, s, yf, z, t) in [
            (Network::Mainnet, "sqf", "sqs", "ybf", "ys1", "s1"),
            (Network::Testnet, "tqf", "tqs", "ytf", "ytestsapling1", "sm"),
            (
                Network::Regtest,
                "rqf",
                "rqs",
                "yrf",
                "yregtestsapling1",
                "sm",
            ),
        ] {
            for hd in [true, false] {
                let w = generate(&all(network, hd), &mut entropy()).unwrap();
                assert_eq!(w.phrase.is_some(), hd);
                assert_eq!(w.entries.len(), 8);
                for e in &w.entries {
                    let want = match e.kind {
                        Kind::Falcon => f,
                        Kind::SlhDsa => s,
                        Kind::Sapling => z,
                        Kind::Transparent => t,
                    };
                    assert!(e.address.starts_with(want), "{} on {network:?}", e.address);
                    if e.kind.is_post_quantum() {
                        assert_eq!(e.address.len(), 53);
                    }
                    assert_eq!(e.yed_address.is_some(), e.kind == Kind::Falcon);
                    if let Some(y) = &e.yed_address {
                        assert!(y.starts_with(yf) && y.len() == 53);
                    }
                }
            }
        }
    }

    #[test]
    fn a_post_quantum_secret_is_scheme_and_48_bytes_and_rebuilds_its_address() {
        let w = generate(&all(Network::Mainnet, false), &mut entropy()).unwrap();
        for e in w.entries.iter().filter(|e| e.kind.is_post_quantum()) {
            let (scheme, hex) = e.secret.split_once(':').unwrap();
            assert_eq!(scheme.parse::<u8>().ok(), e.kind.pq_scheme());
            assert_eq!(hex.len(), 96);
            let seed: [u8; SEED_SIZE] = keys::unhex(hex).unwrap().try_into().unwrap();
            let again = pq_entry(w.network, e.kind, &seed, "random".into()).unwrap();
            assert_eq!(again.address, e.address);
            // The address parses back to the key's id under YEW's decoder.
            let id = keys::parse_pq_yec_address(w.network, &e.address).unwrap();
            assert_eq!(Some(id.scheme), e.kind.pq_scheme());
        }
    }

    #[test]
    fn the_phrase_alone_rebuilds_an_hd_sheet() {
        let req = all(Network::Mainnet, true);
        let w = generate(&req, &mut entropy()).unwrap();
        let phrase = w.phrase.clone().unwrap();
        assert_eq!(phrase.split(' ').count(), 24);
        assert_eq!(from_phrase(&req, &phrase).unwrap(), w);
        // Untidy whitespace is the same phrase; another network is other addresses, same keys.
        let untidy = format!("  {}\n", phrase.replace(' ', "  "));
        assert_eq!(from_phrase(&req, &untidy).unwrap(), w);
        let reg = from_phrase(&all(Network::Regtest, true), &phrase).unwrap();
        assert_eq!(reg.entries[0].secret, w.entries[0].secret);
        assert_ne!(reg.entries[0].address, w.entries[0].address);
    }

    #[test]
    fn every_secret_is_its_own_without_hd_and_sheets_differ() {
        let w = generate(&all(Network::Mainnet, false), &mut entropy()).unwrap();
        let mut secrets: Vec<&str> = w.entries.iter().map(|e| e.secret.as_str()).collect();
        secrets.sort_unstable();
        secrets.dedup();
        assert_eq!(secrets.len(), w.entries.len());
        let sys: Vec<u8> = (1u8..65).collect();
        let other = generate(
            &all(Network::Mainnet, false),
            &mut Entropy::mix(&sys, b"test").unwrap(),
        )
        .unwrap();
        assert!(w.entries.iter().all(|e| !other.entries.contains(e)));
    }

    #[test]
    fn requests_are_bounded() {
        let mut r = Request::new(Network::Mainnet);
        r.falcon = 0;
        assert!(generate(&r, &mut entropy()).is_err());
        r.falcon = MAX_ADDRESSES + 1;
        assert!(generate(&r, &mut entropy()).is_err());
        r.falcon = u32::MAX;
        r.slh = 2;
        assert!(generate(&r, &mut entropy()).is_err());
        assert!(from_phrase(&Request::new(Network::Mainnet), "not a phrase").is_err());
    }

    #[test]
    fn json_has_the_documented_shape() {
        let w = generate(&all(Network::Mainnet, true), &mut entropy()).unwrap();
        let j = w.to_json();
        assert_eq!(j["network"], "main");
        assert_eq!(j["recovery_phrase"], w.phrase.clone().unwrap());
        let a = j["addresses"].as_array().unwrap();
        assert_eq!(a.len(), 8);
        assert_eq!(a[0]["type"], "falcon");
        assert_eq!(a[0]["import"], "z_importpqkey");
        assert_eq!(a[0]["post_quantum"], true);
        assert!(a[0]["yed_address"].is_string());
        assert_eq!(a[2]["type"], "slh-dsa");
        assert!(a[2].get("yed_address").is_none());
        assert_eq!(a[4]["import"], "z_importkey");
        assert_eq!(a[6]["import"], "importprivkey");
        assert_eq!(a[7]["post_quantum"], false);
    }
}
