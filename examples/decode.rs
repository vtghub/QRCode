//! CLI smoke test: decode a QR code from an image file.
//!
//! Usage: `cargo run --example decode -- photo.png`

use std::process::ExitCode;

#[cfg(feature = "image-io")]
fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    if args.len() != 2 {
        eprintln!("usage: {} <image-path>", args[0]);
        return ExitCode::FAILURE;
    }

    match qrcode::decode::decode_file(&args[1]) {
        Ok(decoded) => {
            println!(
                "version {} level {:?} mask {}",
                decoded.version.value(),
                decoded.level,
                decoded.mask
            );
            println!("{}", String::from_utf8_lossy(&decoded.data));
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("decode failed: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(feature = "image-io"))]
fn main() -> ExitCode {
    eprintln!("this example requires the `image-io` feature (the default)");
    ExitCode::FAILURE
}
