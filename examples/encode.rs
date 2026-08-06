//! CLI smoke test: encode text to a QR code, written as PNG (or SVG if the
//! output path ends in `.svg`).
//!
//! Usage: `cargo run --example encode -- "some text" out.png`

use qrcode::{EcLevel, QrCode};
use std::env;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = env::args().collect();
    if args.len() != 3 {
        eprintln!("usage: {} <text> <output-path (.png or .svg)>", args[0]);
        return ExitCode::FAILURE;
    }
    let (text, path) = (&args[1], &args[2]);

    let qr = match QrCode::encode(text.as_bytes(), EcLevel::Medium) {
        Ok(qr) => qr,
        Err(e) => {
            eprintln!("encode failed: {e}");
            return ExitCode::FAILURE;
        }
    };
    println!(
        "encoded {} bytes as version {} ({}x{} modules), mask {}",
        text.len(),
        qr.version().value(),
        qr.size(),
        qr.size(),
        qr.mask()
    );

    let result = if path.ends_with(".svg") {
        std::fs::write(path, qrcode::render::svg::to_svg(&qr, 8, 4))
    } else {
        #[cfg(feature = "image-io")]
        {
            qrcode::render::raster::save_png(&qr, 8, 4, path).map_err(std::io::Error::other)
        }
        #[cfg(not(feature = "image-io"))]
        {
            eprintln!("PNG output requires the `image-io` feature; use a .svg path instead");
            return ExitCode::FAILURE;
        }
    };

    match result {
        Ok(()) => {
            println!("wrote {path}");
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("failed to write {path}: {e}");
            ExitCode::FAILURE
        }
    }
}
