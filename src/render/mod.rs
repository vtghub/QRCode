//! Output renderers for a finished [`crate::QrCode`]. `to_matrix()` on the
//! symbol itself is the zero-dependency baseline; these add presentation
//! formats on top of it.

pub mod svg;

#[cfg(feature = "image-io")]
pub mod raster;
