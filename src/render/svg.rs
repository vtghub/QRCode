//! Zero-dependency SVG rendering.

use crate::qrcode::QrCode;

/// Render `qr` as an SVG document. `module_size` and `quiet_zone` are both
/// in output pixels/modules; the spec recommends a quiet zone of at least 4
/// modules around the symbol for reliable scanning.
pub fn to_svg(qr: &QrCode, module_size: u32, quiet_zone: u32) -> String {
    let size = qr.size() as u32;
    let dim = (size + quiet_zone * 2) * module_size;

    let mut path = String::new();
    for r in 0..qr.size() {
        for c in 0..qr.size() {
            if qr.is_dark(r, c) {
                let x = (c as u32 + quiet_zone) * module_size;
                let y = (r as u32 + quiet_zone) * module_size;
                path.push_str(&format!(
                    "M{x} {y}h{module_size}v{module_size}h-{module_size}z"
                ));
            }
        }
    }

    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {dim} {dim}\" width=\"{dim}\" height=\"{dim}\" shape-rendering=\"crispEdges\">\n\
         <rect width=\"{dim}\" height=\"{dim}\" fill=\"#ffffff\"/>\n\
         <path d=\"{path}\" fill=\"#000000\"/>\n\
         </svg>\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::version::EcLevel;

    #[test]
    fn produces_well_formed_svg_containing_every_dark_module() {
        let qr = QrCode::encode(b"SVG TEST", EcLevel::Medium).unwrap();
        let svg = to_svg(&qr, 4, 4);
        assert!(svg.starts_with("<svg"));
        assert!(svg.trim_end().ends_with("</svg>"));

        let dark_count = (0..qr.size())
            .flat_map(|r| (0..qr.size()).map(move |c| (r, c)))
            .filter(|&(r, c)| qr.is_dark(r, c))
            .count();
        assert_eq!(svg.matches('M').count(), dark_count);
    }
}
