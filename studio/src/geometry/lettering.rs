//! Original single-line lettering. Each pair of digits is one pen position.
use super::*;

fn glyph(letter: u8) -> Result<&'static str> {
    Ok(match letter {
        b'A' => "002640 1232",
        b'B' => "00063645443303 3342413000",
        b'C' => "46060040",
        b'D' => "00062644422000",
        b'E' => "46060040 0333",
        b'F' => "000646 0333",
        b'G' => "460600404323",
        b'H' => "0006 0343 4640",
        b'I' => "0646 2620 0040",
        b'J' => "0646413001",
        b'K' => "0006 0346 1340",
        b'L' => "060040",
        b'M' => "0006234640",
        b'N' => "00064046",
        b'O' => "0006464000",
        b'P' => "0006464303",
        b'Q' => "0105163645413001 2240",
        b'R' => "0006464303 2340",
        b'S' => "460603434000",
        b'T' => "0646 2620",
        b'U' => "060110304146",
        b'V' => "062046",
        b'W' => "0600234046",
        b'X' => "0046 0640",
        b'Y' => "062346 2320",
        b'Z' => "06460040",
        b'0' => "100105163645413010",
        b'1' => "142620 1030",
        b'2' => "064643030040",
        b'3' => "06464000 1343",
        b'4' => "060242 4640",
        b'5' => "460603434000",
        b'6' => "460600404303",
        b'7' => "064610",
        b'8' => "0006464000 0343",
        b'9' => "004046060343",
        b' ' => "",
        _ => bail!("Use uppercase letters, spaces or numbers."),
    })
}

pub(super) fn text_profile(text: &str, scale: f64) -> Result<C> {
    ensure!(
        text.len() <= 14 && !text.trim().is_empty(),
        "Use 1–14 uppercase letters, spaces or numbers."
    );
    let mut lines = Vec::new();
    let disk = C::circle(0.63, 20);
    for (index, letter) in text.bytes().enumerate() {
        let offset = 6.2 * (index as f64 - (text.len() - 1) as f64 / 2.);
        for path in glyph(letter)?.split_whitespace() {
            let points = path
                .as_bytes()
                .chunks_exact(2)
                .map(|p| {
                    disk.translate(
                        offset + (f64::from(p[0] - b'0') - 2.),
                        f64::from(p[1] - b'0') - 3.,
                    )
                })
                .collect::<Vec<_>>();
            for span in points.windows(2) {
                lines.push(span[0].union(&span[1]).hull());
            }
        }
    }
    Ok(C::batch_union(&lines).scale(scale, scale))
}

/// The puzzle lid uses rectangular, 1.2 mm wide strokes.
pub fn engrave(label: &str, top: f64) -> Result<M> {
    ensure!(label.len() <= 14 && top.is_finite(), "Invalid engraving.");
    let mut strokes = Vec::new();
    for (index, letter) in label.bytes().enumerate() {
        let offset = 8. * (index as f64 - (label.len() - 1) as f64 / 2.);
        for path in glyph(letter)?.split_whitespace() {
            let points = path
                .as_bytes()
                .chunks_exact(2)
                .map(|p| {
                    [
                        offset + (f64::from(p[0] - b'0') - 2.) * 1.35,
                        (f64::from(p[1] - b'0') - 3.) * 1.35,
                    ]
                })
                .collect::<Vec<_>>();
            for p in points.windows(2) {
                let ([x, y], [u, v]) = (p[0], p[1]);
                strokes.push(
                    M::cube((u - x).hypot(v - y) + 0.65, 1.2, 1.6, true)
                        .rotate(0., 0., (v - y).atan2(u - x).to_degrees())
                        .translate((u + x) / 2., (v + y) / 2., top + 0.2),
                );
            }
        }
    }
    Ok(M::batch_union(&strokes).rotate(0., 0., 90.))
}
