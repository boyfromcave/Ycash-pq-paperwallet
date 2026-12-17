// Copyright (c) 2026 The Ycash developers
// Distributed under the MIT software license, see the accompanying
// file LICENSE or https://www.opensource.org/licenses/mit-license.php .

//! The printable HTML sheet: one self-contained document, inline SVG QR codes, no script, no
//! external resource. Print it from any browser (or "Save as PDF" in the print dialogue).

use crate::qr::Qr;
use crate::sheet::{self, chunks};
use crate::wallet::Wallet;

/// The sheet's stylesheet (shared with the offline web page). Two cards to an A4 or Letter page.
pub const PAPER_CSS: &str = "\
.sheet{font:13px/1.4 -apple-system,'Segoe UI',Helvetica,Arial,sans-serif;color:#000;background:#fff}\
.sheet .hdr{font-size:11px;color:#444;margin:0 0 6px}\
.card{border:1px solid #000;border-radius:6px;padding:12px 14px;margin:0 0 14px;\
break-inside:avoid;page-break-inside:avoid;background:#fff;color:#000}\
.card h2{font-size:16px;margin:0}\
.card .sub{font-size:12px;color:#333;margin:0 0 8px}\
.half{display:flex;gap:14px;align-items:flex-start}\
.half .txt{flex:1;min-width:0}\
.qr{width:128px;height:128px;flex:none}\
.secret .qr{width:160px;height:160px}\
.lbl{font-weight:700;font-size:12px;letter-spacing:.04em;margin:0 0 2px}\
.val{font:12px/1.35 ui-monospace,Menlo,Consolas,'Courier New',monospace;margin:0 0 6px;\
word-break:break-all}\
.note{font-size:11px;margin:0 0 3px}\
.cut{border-top:1px dashed #000;margin:10px 0 8px;font-size:10px;color:#444;text-align:center}\
.words{display:grid;grid-template-columns:repeat(4,1fr);gap:2px 12px;margin:0 0 8px;padding:0;\
list-style:none;font:13px ui-monospace,Menlo,Consolas,'Courier New',monospace}\
.words b{display:inline-block;width:1.8em;font-weight:400;color:#555}\
@media print{.card{margin:0 0 10mm}.pagebreak{break-after:page;page-break-after:always}}\
@page{margin:12mm}";

/// A secret is printed in groups of this many characters: a post-quantum key seed
/// (`<scheme>:` and 96 hex digits, 98 characters) is two equal lines.
const SECRET_GROUP: usize = 49;

/// `s` with the five HTML-special characters escaped (attribute- and text-safe).
pub(crate) fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

fn qr_svg(data: &str) -> String {
    Qr::encode(data).map(|q| q.svg()).unwrap_or_default()
}

fn notes(out: &mut String, notes: &[String]) {
    for n in notes {
        out.push_str(&format!("<p class=\"note\">{}</p>", esc(n)));
    }
}

/// The sheet's cards as an HTML fragment (`<div class="sheet">…</div>`), styled by
/// [`PAPER_CSS`]. No script and no external reference.
pub fn wallet_html_body(w: &Wallet) -> String {
    let mut out = String::from("<div class=\"sheet\">");
    out.push_str(&format!("<p class=\"hdr\">{}</p>", esc(&sheet::header(w))));
    if let Some(p) = sheet::phrase_card(w) {
        out.push_str("<section class=\"card secret pagebreak\">");
        out.push_str(&format!(
            "<h2>{}</h2><p class=\"sub\">&nbsp;</p>",
            esc(&p.title)
        ));
        out.push_str("<div class=\"half\">");
        out.push_str(&qr_svg(&p.phrase));
        out.push_str("<div class=\"txt\"><ol class=\"words\">");
        for (i, word) in p.words.iter().enumerate() {
            out.push_str(&format!("<li><b>{}</b>{}</li>", i + 1, esc(word)));
        }
        out.push_str("</ol>");
        notes(&mut out, &p.notes);
        out.push_str("</div></div></section>");
    }
    for c in sheet::cards(w) {
        out.push_str("<section class=\"card\">");
        out.push_str(&format!(
            "<h2>{}</h2><p class=\"sub\">{}</p>",
            esc(&c.title),
            esc(&c.subtitle)
        ));
        out.push_str("<div class=\"half public\">");
        out.push_str(&qr_svg(&c.public_value));
        out.push_str(&format!(
            "<div class=\"txt\"><p class=\"lbl\">{}</p><p class=\"val\">{}</p>",
            esc(&c.public_label),
            esc(&c.public_value)
        ));
        notes(&mut out, &c.public_notes);
        out.push_str("</div></div>");
        out.push_str("<div class=\"cut\">fold or cut here: keep the part below secret</div>");
        out.push_str("<div class=\"half secret\">");
        out.push_str(&qr_svg(&c.secret_value));
        out.push_str(&format!(
            "<div class=\"txt\"><p class=\"lbl\">{}</p><p class=\"val\">{}</p>",
            esc(&c.secret_label),
            // In groups (a space between): easier to read back, and a clean line break.
            esc(&chunks(&c.secret_value, SECRET_GROUP).join(" "))
        ));
        notes(&mut out, &c.secret_notes);
        out.push_str("</div></div></section>");
    }
    out.push_str("</div>");
    out
}

/// The sheet as a complete HTML document.
pub fn wallet_html(w: &Wallet) -> String {
    format!(
        "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\">\
         <meta http-equiv=\"Content-Security-Policy\" content=\"default-src 'none'; \
         style-src 'unsafe-inline'\">\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\
         <title>Ycash paper wallet</title><style>body{{margin:16px;background:#fff}}{PAPER_CSS}</style>\
         </head><body>{}</body></html>\n",
        wallet_html_body(w)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{generate, Entropy, Network, Request};

    #[test]
    fn the_sheet_prints_every_address_and_secret_and_loads_nothing() {
        let sys: Vec<u8> = (0u8..64).collect();
        let mut r = Request::new(Network::Mainnet);
        (r.slh, r.sapling, r.transparent) = (1, 1, 1);
        let w = generate(&r, &mut Entropy::mix(&sys, b"").unwrap()).unwrap();
        let html = wallet_html(&w);
        for e in &w.entries {
            assert!(html.contains(&e.address));
            assert!(html.contains(&chunks(&e.secret, SECRET_GROUP).join(" ")));
        }
        for word in w.phrase.as_ref().unwrap().split(' ') {
            assert!(html.contains(&format!("</b>{word}</li>")));
        }
        // One QR per address, one per secret, one for the phrase.
        assert_eq!(html.matches("<svg").count(), 2 * w.entries.len() + 1);
        // Nothing is loaded or run: the only URL is the SVG namespace.
        let rest = html.replace("http://www.w3.org/2000/svg", "");
        for banned in ["<script", "http://", "https://", "src=", "href=", "url("] {
            assert!(!rest.contains(banned), "{banned}");
        }
        assert!(html.contains("default-src 'none'"));
    }

    #[test]
    fn escaping_covers_the_special_characters() {
        assert_eq!(
            esc("<a href=\"x\">&'"),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#39;"
        );
    }
}
