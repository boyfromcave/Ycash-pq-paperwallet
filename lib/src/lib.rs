// Copyright (c) 2026 The Ycash developers
// Distributed under the MIT software license, see the accompanying
// file LICENSE or https://www.opensource.org/licenses/mit-license.php .

//! `ycash-pq-paperlib`: paper wallets for Ycash post-quantum addresses, generated offline.
//!
//! A paper wallet is an address to receive at and the secret that spends from it, printed.
//! This crate makes them for Ycash's post-quantum addresses (FN-DSA-512, `sqf…`, and
//! SLH-DSA-SHA2-128s, `sqs…`) and, because YEW's key layer gives them for free, for Sapling
//! (`ys1…`) and transparent (`s1…`) addresses.
//!
//! Nothing cryptographic is implemented here. Keys, derivations and address encodings are
//! YEW's ([`yew_core`] built without its `wallet` feature); this crate draws the randomness
//! ([`Entropy`]), asks YEW for the keys ([`generate`], [`from_phrase`], [`vanity`]) and lays the
//! result out as JSON, printable HTML and PDF with QR codes.
//!
//! What a sheet carries is small whatever the scheme: a post-quantum key is printed as its
//! 48-byte keygen seed (`<scheme>:<96 hex digits>`, what the node's `z_importpqkey` takes), never
//! as the expanded key, so an SLH-DSA or FN-DSA key fits a QR code as easily as a Sapling one.

mod entropy;
mod html;
#[cfg(not(target_arch = "wasm32"))]
pub mod isolate;
mod pdf;
mod qr;
mod sheet;
#[cfg(not(target_arch = "wasm32"))]
mod vanity;
mod wallet;

pub use entropy::Entropy;
pub use html::{wallet_html, wallet_html_body, PAPER_CSS};
pub use pdf::wallet_pdf;
pub use qr::Qr;
#[cfg(not(target_arch = "wasm32"))]
pub use vanity::{vanity, vanity_feasible};
pub use wallet::{from_phrase, generate, Entry, Error, Kind, Request, Wallet, MAX_ADDRESSES};
pub use yew_core::params::Network;

/// Crate version (the generator string of every output).
pub const VERSION: &str = env!("CARGO_PKG_VERSION");

/// The generator string written into every output.
pub fn generator() -> String {
    format!("ycash-pq-paperwallet {VERSION}")
}
