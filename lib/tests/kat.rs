// Copyright (c) 2026 The Ycash developers
// Distributed under the MIT software license, see the accompanying
// file LICENSE or https://www.opensource.org/licenses/mit-license.php .

//! Known-answer tests: the node's own derivation vectors, and this generator's.

use serde_json::Value;
use ycash_pq_paperlib::{from_phrase, generate, Entropy, Kind, Network, Request};
use yew_core::keys;
use yew_core::pq::PqKeyId;

fn request(falcon: u32, slh: u32, sapling: u32, transparent: u32) -> Request {
    let mut r = Request::new(Network::Mainnet);
    (r.falcon, r.slh, r.sapling, r.transparent) = (falcon, slh, sapling, transparent);
    r
}

/// The node derives post-quantum key seeds from a wallet's BIP39 seed; its vector file fixes a
/// phrase and the seeds. A sheet made from that phrase must print exactly those seeds, and the
/// SLH-DSA address must be the address of the public key hash the node computed.
#[test]
fn the_sheet_of_the_node_vector_phrase_prints_the_node_seeds() {
    let v: Value =
        serde_json::from_str(include_str!("vectors/pq_wallet_vectors.json")).expect("vector file");
    let m = &v["mnemonic"];
    let w = from_phrase(&request(4, 4, 0, 0), m["phrase"].as_str().unwrap()).unwrap();
    let mut checked = 0;
    for d in m["derive"].as_array().unwrap() {
        let (scheme, index) = (d["scheme"].as_u64().unwrap(), d["index"].as_u64().unwrap());
        let kind = if scheme == 2 {
            Kind::Falcon
        } else {
            Kind::SlhDsa
        };
        let Some(e) = w
            .entries
            .iter()
            .filter(|e| e.kind == kind)
            .nth(index as usize)
        else {
            continue;
        };
        assert_eq!(
            e.secret,
            format!("{scheme}:{}", d["seed"].as_str().unwrap())
        );
        assert_eq!(
            e.derivation,
            format!("Ycash PQ key, scheme {scheme}, index {index}")
        );
        checked += 1;
    }
    assert!(checked >= 2, "the vector file covers both schemes");

    let slh = &m["slh"];
    let id = PqKeyId {
        scheme: 1,
        hash: keys::unhex(slh["keyhash"].as_str().unwrap())
            .unwrap()
            .try_into()
            .unwrap(),
    };
    let entry = w
        .entries
        .iter()
        .filter(|e| e.kind == Kind::SlhDsa)
        .nth(slh["index"].as_u64().unwrap() as usize)
        .unwrap();
    assert_eq!(
        Some(entry.address.clone()),
        keys::encode_pq_yec(Network::Mainnet, &id)
    );
    assert!(entry.address.starts_with("sqs"));
}

/// Fixed entropy gives a fixed sheet: the phrase, every address and every secret. A change in
/// the entropy mix, in a derivation or in an encoding shows here.
#[test]
fn fixed_entropy_gives_the_recorded_sheet() {
    let kat: Value =
        serde_json::from_str(include_str!("../../web/tests/web_kat.json")).expect("vector file");
    let r = &kat["request"];
    let n = |k: &str| r[k].as_u64().unwrap() as u32;
    let system = keys::unhex(r["system_entropy"].as_str().unwrap()).unwrap();
    let mut entropy =
        Entropy::mix(&system, r["user_entropy"].as_str().unwrap().as_bytes()).unwrap();
    let req = request(n("falcon"), n("slh"), n("sapling"), n("transparent"));
    let w = generate(&req, &mut entropy).unwrap();
    assert_eq!(kat["recovery_phrase"], w.phrase.clone().unwrap());
    let list = |k: &str| -> Vec<String> {
        kat[k]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s.as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        list("addresses"),
        w.entries
            .iter()
            .map(|e| e.address.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        list("private_keys"),
        w.entries
            .iter()
            .map(|e| e.secret.clone())
            .collect::<Vec<_>>()
    );
    // The phrase alone gives the same sheet.
    assert_eq!(
        from_phrase(&req, kat["recovery_phrase"].as_str().unwrap()).unwrap(),
        w
    );
}
