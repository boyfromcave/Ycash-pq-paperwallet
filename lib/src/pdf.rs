// Copyright (c) 2026 The Ycash developers
// Distributed under the MIT software license, see the accompanying
// file LICENSE or https://www.opensource.org/licenses/mit-license.php .

//! The PDF sheet, written directly: PDF 1.4, A4, the built-in Helvetica and Courier fonts, QR
//! codes as filled rectangles. No PDF library, no embedded font or image, no compression, no
//! date: the same sheet is the same bytes on every machine.

use crate::qr::{Qr, QUIET};
use crate::sheet::{self, chunks, wrap, Card, PhraseCard};
use crate::wallet::Wallet;

const PAGE_W: f32 = 595.0;
const PAGE_H: f32 = 842.0;
const LEFT: f32 = 40.0;
/// Card height including the gap below it; two cards to a page.
const CARD_PITCH: f32 = 380.0;
const FIRST_CARD_TOP: f32 = 800.0;

/// Fonts: `/F1` Helvetica, `/F2` Helvetica-Bold, `/F3` Courier.
#[derive(Clone, Copy)]
enum Font {
    Regular = 1,
    Bold = 2,
    Mono = 3,
}

#[derive(Default)]
struct Page {
    ops: String,
}

/// A PDF literal string: printable ASCII with `\`, `(` and `)` escaped; anything else is `?`.
fn literal(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('(');
    for c in s.chars() {
        match c {
            '\\' | '(' | ')' => {
                out.push('\\');
                out.push(c);
            }
            ' '..='~' => out.push(c),
            _ => out.push('?'),
        }
    }
    out.push(')');
    out
}

impl Page {
    fn text(&mut self, font: Font, size: f32, x: f32, y: f32, s: &str) {
        self.ops.push_str(&format!(
            "BT /F{} {size:.1} Tf {x:.2} {y:.2} Td {} Tj ET\n",
            font as u8,
            literal(s)
        ));
    }

    /// Lines of text from `y` downwards, `step` apart; returns the next free baseline.
    fn lines(
        &mut self,
        font: Font,
        size: f32,
        x: f32,
        mut y: f32,
        step: f32,
        lines: &[String],
    ) -> f32 {
        for l in lines {
            self.text(font, size, x, y, l);
            y -= step;
        }
        y
    }

    /// A QR code of `data`, `size` points square including its quiet zone, top-left at (x, top).
    fn qr(&mut self, x: f32, top: f32, size: f32, data: &str) {
        let Some(q) = Qr::encode(data) else { return };
        let m = size / (q.width() + 2 * QUIET) as f32;
        self.ops.push_str("0 g\n");
        for (rx, ry, n) in q.runs() {
            // A hair of overlap so that viewers leave no seam between rows.
            self.ops.push_str(&format!(
                "{:.3} {:.3} {:.3} {:.3} re\n",
                x + (rx + QUIET) as f32 * m,
                top - (ry + QUIET + 1) as f32 * m - 0.03,
                n as f32 * m + 0.03,
                m + 0.03
            ));
        }
        self.ops.push_str("f\n");
    }

    fn dashed(&mut self, x1: f32, x2: f32, y: f32) {
        self.ops.push_str(&format!(
            "0.5 w [4 3] 0 d {x1:.2} {y:.2} m {x2:.2} {y:.2} l S [] 0 d\n"
        ));
    }

    fn frame(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.ops
            .push_str(&format!("0.8 w {x:.2} {y:.2} {w:.2} {h:.2} re S\n"));
    }
}

fn card(page: &mut Page, top: f32, c: &Card) {
    page.frame(
        LEFT - 10.0,
        top - 348.0,
        PAGE_W - 2.0 * (LEFT - 10.0),
        352.0,
    );
    page.text(Font::Bold, 13.0, LEFT, top - 14.0, &c.title);
    page.text(Font::Regular, 9.0, LEFT, top - 28.0, &c.subtitle);

    page.qr(LEFT, top - 38.0, 118.0, &c.public_value);
    let x = LEFT + 132.0;
    page.text(Font::Bold, 9.0, x, top - 50.0, &c.public_label);
    let mut y = page.lines(
        Font::Mono,
        9.0,
        x,
        top - 64.0,
        11.0,
        &chunks(&c.public_value, 64),
    );
    y -= 3.0;
    for n in &c.public_notes {
        y = page.lines(Font::Regular, 8.0, x, y, 10.0, &wrap(n, 86));
    }

    page.dashed(LEFT - 10.0, PAGE_W - LEFT + 10.0, top - 166.0);
    page.text(
        Font::Regular,
        7.0,
        LEFT,
        top - 175.0,
        "fold or cut here: keep the part below secret",
    );

    page.qr(LEFT, top - 184.0, 150.0, &c.secret_value);
    let x = LEFT + 164.0;
    page.text(Font::Bold, 9.0, x, top - 196.0, &c.secret_label);
    let mut y = page.lines(
        Font::Mono,
        8.0,
        x,
        top - 209.0,
        10.0,
        &chunks(&c.secret_value, 64),
    );
    y -= 3.0;
    for n in &c.secret_notes {
        y = page.lines(Font::Regular, 8.0, x, y, 9.5, &wrap(n, 80));
    }
}

fn phrase_page(page: &mut Page, p: &PhraseCard) {
    page.frame(LEFT - 10.0, 470.0, PAGE_W - 2.0 * (LEFT - 10.0), 338.0);
    page.text(Font::Bold, 15.0, LEFT, 786.0, &p.title);
    page.qr(LEFT, 772.0, 190.0, &p.phrase);
    for (i, word) in p.words.iter().enumerate() {
        let (col, row) = ((i % 4) as f32, (i / 4) as f32);
        page.text(
            Font::Mono,
            10.0,
            LEFT + 205.0 + col * 80.0,
            752.0 - row * 20.0,
            &format!("{:>2} {word}", i + 1),
        );
    }
    let mut y = 562.0;
    for n in &p.notes {
        y = page.lines(Font::Regular, 9.0, LEFT, y, 11.5, &wrap(n, 110)) - 4.0;
    }
}

/// The sheet as a PDF file: the recovery phrase on its own page (HD), then two addresses to a
/// page, each with its address and its secret as text and as QR codes.
pub fn wallet_pdf(w: &Wallet) -> Vec<u8> {
    let header = sheet::header(w);
    let mut pages: Vec<Page> = Vec::new();
    if let Some(p) = sheet::phrase_card(w) {
        let mut page = Page::default();
        phrase_page(&mut page, &p);
        pages.push(page);
    }
    for (i, c) in sheet::cards(w).iter().enumerate() {
        if i % 2 == 0 {
            pages.push(Page::default());
        }
        let top = FIRST_CARD_TOP - (i % 2) as f32 * CARD_PITCH;
        card(pages.last_mut().expect("a page was just pushed"), top, c);
    }
    let count = pages.len();
    for (i, page) in pages.iter_mut().enumerate() {
        page.text(
            Font::Regular,
            8.0,
            LEFT,
            822.0,
            &format!("{header}  -  page {} of {count}", i + 1),
        );
    }

    // Objects: 1 catalog, 2 page tree, 3-5 fonts, then a page and its content stream per page,
    // then the document information.
    let mut objects: Vec<String> = Vec::new();
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".into());
    let kids: Vec<String> = (0..count).map(|i| format!("{} 0 R", 6 + 2 * i)).collect();
    objects.push(format!(
        "<< /Type /Pages /Kids [{}] /Count {count} >>",
        kids.join(" ")
    ));
    for base in ["Helvetica", "Helvetica-Bold", "Courier"] {
        objects.push(format!(
            "<< /Type /Font /Subtype /Type1 /BaseFont /{base} /Encoding /WinAnsiEncoding >>"
        ));
    }
    for (i, page) in pages.iter().enumerate() {
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W:.0} {PAGE_H:.0}] /Resources << \
             /Font << /F1 3 0 R /F2 4 0 R /F3 5 0 R >> >> /Contents {} 0 R >>",
            7 + 2 * i
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{}endstream",
            page.ops.len(),
            page.ops
        ));
    }
    let info = objects.len() + 1;
    objects.push(format!(
        "<< /Title (Ycash paper wallet) /Producer {} >>",
        literal(&crate::generator())
    ));

    let mut out = String::from("%PDF-1.4\n");
    let mut offsets = Vec::with_capacity(objects.len());
    for (i, body) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.push_str(&format!("{} 0 obj\n{body}\nendobj\n", i + 1));
    }
    let xref = out.len();
    out.push_str(&format!(
        "xref\n0 {}\n0000000000 65535 f \n",
        objects.len() + 1
    ));
    for o in offsets {
        out.push_str(&format!("{o:010} 00000 n \n"));
    }
    out.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R /Info {info} 0 R >>\nstartxref\n{xref}\n%%EOF\n",
        objects.len() + 1
    ));
    out.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{generate, Entropy, Network, Request};

    fn sheet(hd: bool) -> Wallet {
        let sys: Vec<u8> = (0u8..64).collect();
        let mut r = Request::new(Network::Mainnet);
        (r.hd, r.falcon, r.slh, r.sapling, r.transparent) = (hd, 1, 1, 1, 0);
        generate(&r, &mut Entropy::mix(&sys, b"").unwrap()).unwrap()
    }

    /// The cross-reference table points at every object, and every stream has its length.
    #[test]
    fn the_file_is_well_formed() {
        let w = sheet(true);
        let pdf = String::from_utf8(wallet_pdf(&w)).expect("the file is ASCII");
        assert!(pdf.is_ascii() && pdf.starts_with("%PDF-1.4\n") && pdf.ends_with("%%EOF\n"));
        let start: usize = pdf
            .rsplit("startxref\n")
            .next()
            .and_then(|t| t.lines().next())
            .and_then(|n| n.parse().ok())
            .unwrap();
        let table = &pdf[start..];
        assert!(table.starts_with("xref\n0 "));
        let mut lines = table.lines().skip(1);
        let n: usize = lines.next().unwrap()[2..].parse().unwrap();
        assert_eq!(lines.next().unwrap(), "0000000000 65535 f ");
        for i in 1..n {
            let line = lines.next().unwrap();
            assert_eq!(line.len(), 19, "an entry is 20 bytes with its newline");
            let off: usize = line[..10].parse().unwrap();
            assert!(pdf[off..].starts_with(&format!("{i} 0 obj\n")));
        }
        // 3 cards: the phrase page and two card pages.
        assert!(pdf.contains("/Count 3 "));
        for part in pdf.split(" 0 obj\n<< /Length ").skip(1) {
            let len: usize = part[..part.find(' ').unwrap()].parse().unwrap();
            let body = &part[part.find("stream\n").unwrap() + 7..];
            assert!(body[len..].starts_with("endstream"));
        }
    }

    #[test]
    fn every_address_secret_and_word_is_printed_as_text() {
        for hd in [true, false] {
            let w = sheet(hd);
            let pdf = String::from_utf8(wallet_pdf(&w)).unwrap();
            for e in &w.entries {
                for piece in chunks(&e.address, 64).iter().chain(&chunks(&e.secret, 64)) {
                    assert!(pdf.contains(&literal(piece)), "{piece}");
                }
            }
            assert_eq!(pdf.contains("Recovery phrase"), hd);
            if let Some(p) = &w.phrase {
                for (i, word) in p.split(' ').enumerate() {
                    assert!(pdf.contains(&format!("({:>2} {word})", i + 1)));
                }
            }
        }
    }

    #[test]
    fn the_same_sheet_is_the_same_bytes() {
        assert_eq!(wallet_pdf(&sheet(true)), wallet_pdf(&sheet(true)));
        assert_eq!(literal("a(b)c\\d\u{e9}"), "(a\\(b\\)c\\\\d?)");
    }
}
