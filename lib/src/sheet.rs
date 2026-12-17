// Copyright (c) 2026 The Ycash developers
// Distributed under the MIT software license, see the accompanying
// file LICENSE or https://www.opensource.org/licenses/mit-license.php .

//! What a sheet says, once, for both the HTML and the PDF output: the phrase page and one card
//! per address. Plain ASCII only, so the PDF's built-in fonts print every character.

use yew_core::params::Network;

use crate::wallet::{Kind, Wallet};

/// The recovery phrase page of an HD sheet.
pub(crate) struct PhraseCard {
    pub title: String,
    pub words: Vec<String>,
    pub phrase: String,
    pub notes: Vec<String>,
}

/// One address: the public half and the secret half.
pub(crate) struct Card {
    pub title: String,
    pub subtitle: String,
    pub public_label: String,
    pub public_value: String,
    pub public_notes: Vec<String>,
    pub secret_label: String,
    pub secret_value: String,
    pub secret_notes: Vec<String>,
}

pub(crate) fn network_name(network: Network) -> &'static str {
    match network {
        Network::Mainnet => "mainnet",
        Network::Testnet => "testnet",
        Network::Regtest => "regtest",
    }
}

/// The header line of every page.
pub(crate) fn header(w: &Wallet) -> String {
    format!(
        "Ycash paper wallet ({}), made by {}",
        network_name(w.network),
        crate::generator()
    )
}

pub(crate) fn phrase_card(w: &Wallet) -> Option<PhraseCard> {
    let phrase = w.phrase.clone()?;
    let mut notes = vec![
        "SECRET. These words restore every address on this sheet, in order. Anyone who reads \
         them can spend the funds. Never type them into a computer that is online unless you \
         are restoring the wallet to spend."
            .to_string(),
        "Restore in YEW (the mobile or web wallet) or in yewd: choose restore and enter the \
         words, with no passphrase."
            .to_string(),
    ];
    if w.entries.iter().any(|e| e.kind.is_post_quantum()) {
        notes.push(
            "Post-quantum keys follow the Ycash derivation: key i of a scheme is \
             HKDF-SHA256(BIP39 seed, \"Ycash PQ key\" || scheme || i). ycashd imports each \
             address's own seed (printed on its card) with z_importpqkey."
                .to_string(),
        );
    }
    Some(PhraseCard {
        title: "Recovery phrase (24 words)".into(),
        words: phrase.split(' ').map(str::to_string).collect(),
        phrase,
        notes,
    })
}

pub(crate) fn cards(w: &Wallet) -> Vec<Card> {
    w.entries
        .iter()
        .map(|e| {
            let quantum = if e.kind.is_post_quantum() {
                "post-quantum"
            } else {
                "not post-quantum"
            };
            let mut public_notes = vec![match e.kind {
                Kind::Falcon | Kind::SlhDsa => {
                    "Share this address to receive YEC. Post-quantum addresses work on \
                     PQREADY networks only (ycashd 6.25 or later, after the upgrade activates)."
                        .to_string()
                }
                Kind::Sapling => "Share this address to receive shielded YEC.".to_string(),
                Kind::Transparent => "Share this address to receive YEC.".to_string(),
            }];
            if let Some(y) = &e.yed_address {
                public_notes.push(format!("The same key's YED address: {y}"));
            }
            let mut secret_notes = vec![format!(
                "SECRET. Whoever reads this can spend. To spend, import it into a wallet: \
                 ycash-cli {} \"<this value>\"",
                e.kind.import_rpc()
            )];
            if e.kind.is_post_quantum() {
                secret_notes.push(
                    "Format: <scheme>:<48-byte key seed in hex>. Check that the address the \
                     wallet reports after the import is the one printed above."
                        .to_string(),
                );
            }
            secret_notes.push(if e.derivation == "random" {
                "This key is not derived from a recovery phrase: this is its only copy.".to_string()
            } else {
                format!("Derivation from the recovery phrase: {}.", e.derivation)
            });
            Card {
                title: format!("Address {} of {}", e.num + 1, w.entries.len()),
                subtitle: format!(
                    "{}, {} ({})",
                    e.kind.scheme_name(),
                    network_name(w.network),
                    quantum
                ),
                public_label: "ADDRESS (public)".into(),
                public_value: e.address.clone(),
                public_notes,
                secret_label: format!("{} (SECRET)", e.kind.secret_name().to_uppercase()),
                secret_value: e.secret.clone(),
                secret_notes,
            }
        })
        .collect()
}

/// `s` in pieces of at most `n` characters (addresses and keys are ASCII).
pub(crate) fn chunks(s: &str, n: usize) -> Vec<String> {
    s.as_bytes()
        .chunks(n.max(1))
        .map(|c| String::from_utf8_lossy(c).into_owned())
        .collect()
}

/// `text` wrapped at word boundaries to lines of at most `n` characters.
pub(crate) fn wrap(text: &str, n: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && line.len() + 1 + word.len() > n {
            lines.push(std::mem::take(&mut line));
        }
        if word.len() > n {
            for piece in chunks(word, n) {
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                line = piece;
            }
            continue;
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wrapping_keeps_every_word_and_the_width() {
        let text = "one two three four five six seven eight nine ten";
        let lines = wrap(text, 12);
        assert!(lines.iter().all(|l| l.len() <= 12));
        assert_eq!(lines.join(" "), text);
        assert_eq!(wrap("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(chunks("abcdefg", 3), ["abc", "def", "g"]);
    }
}
