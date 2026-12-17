// Copyright (c) 2026 The Ycash developers
// Distributed under the MIT software license, see the accompanying
// file LICENSE or https://www.opensource.org/licenses/mit-license.php .

//! QR codes as module matrices (the `qrcode` crate); the HTML and PDF outputs draw them.

use qrcode::{Color, EcLevel, QrCode};

/// The quiet zone around a code, in modules (ISO/IEC 18004: four).
pub const QUIET: usize = 4;

/// A QR code: `width` × `width` modules, dark or light.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Qr {
    width: usize,
    dark: Vec<bool>,
}

impl Qr {
    /// The code of `data` in byte mode at error-correction level M (15 % of the code can be
    /// lost). `None` only if `data` is longer than a QR code holds (2,331 bytes at level M);
    /// nothing a sheet prints comes near it.
    pub fn encode(data: &str) -> Option<Qr> {
        let code = QrCode::with_error_correction_level(data.as_bytes(), EcLevel::M).ok()?;
        Some(Qr {
            width: code.width(),
            dark: code
                .to_colors()
                .into_iter()
                .map(|c| c == Color::Dark)
                .collect(),
        })
    }

    /// Modules per side, without the quiet zone.
    pub fn width(&self) -> usize {
        self.width
    }

    /// Whether module (`x`, `y`) is dark.
    pub fn is_dark(&self, x: usize, y: usize) -> bool {
        x < self.width && y < self.width && self.dark[y * self.width + x]
    }

    /// The dark modules as horizontal runs `(x, y, length)`, row by row.
    pub fn runs(&self) -> Vec<(usize, usize, usize)> {
        let mut out = Vec::new();
        for y in 0..self.width {
            let mut x = 0;
            while x < self.width {
                if self.is_dark(x, y) {
                    let start = x;
                    while self.is_dark(x, y) {
                        x += 1;
                    }
                    out.push((start, y, x - start));
                } else {
                    x += 1;
                }
            }
        }
        out
    }

    /// The code as an inline SVG element with its quiet zone: black on white whatever the page's
    /// colours, sized by CSS (`class="qr"`).
    pub fn svg(&self) -> String {
        let side = self.width + 2 * QUIET;
        let mut d = String::new();
        for (x, y, n) in self.runs() {
            d.push_str(&format!("M{} {}h{}v1h-{}z", x + QUIET, y + QUIET, n, n));
        }
        format!(
            "<svg class=\"qr\" xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {side} {side}\" \
             shape-rendering=\"crispEdges\"><rect width=\"{side}\" height=\"{side}\" fill=\"#fff\"/>\
             <path fill=\"#000\" d=\"{d}\"/></svg>"
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_code_has_its_finder_patterns_and_runs_cover_exactly_the_dark_modules() {
        let q = Qr::encode("sqf2XyKYnkNU").unwrap();
        let w = q.width();
        assert!(w >= 21 && (w - 21).is_multiple_of(4));
        // The three finder patterns: 7×7, dark border, light ring, dark 3×3 centre.
        for (ox, oy) in [(0, 0), (w - 7, 0), (0, w - 7)] {
            for i in 0..7 {
                assert!(q.is_dark(ox + i, oy) && q.is_dark(ox + i, oy + 6));
                assert!(q.is_dark(ox, oy + i) && q.is_dark(ox + 6, oy + i));
            }
            assert!(!q.is_dark(ox + 1, oy + 1) && q.is_dark(ox + 3, oy + 3));
        }
        let dark = (0..w * w).filter(|i| q.is_dark(i % w, i / w)).count();
        assert_eq!(q.runs().iter().map(|r| r.2).sum::<usize>(), dark);
        assert!(!q.is_dark(w, 0) && !q.is_dark(0, w));
    }

    #[test]
    fn the_longest_secret_a_sheet_prints_fits_with_room() {
        // A Sapling extended spending key is the longest value (under 300 characters); a
        // post-quantum key seed is 98 and a 24-word phrase at most 215.
        let long = "x".repeat(300);
        assert!(Qr::encode(&long).unwrap().width() <= 77);
        assert!(
            Qr::encode(&format!("1:{}", "ab".repeat(48)))
                .unwrap()
                .width()
                <= 41
        );
        assert!(Qr::encode(&"y".repeat(3000)).is_none());
    }

    #[test]
    fn svg_is_self_contained() {
        let s = Qr::encode("hello").unwrap().svg();
        assert!(s.starts_with("<svg") && s.ends_with("</svg>"));
        assert!(!s.contains("href") && !s.contains("<script"));
    }
}
