//! Pure-Rust port of libmobi for handling Mobipocket/Kindle (MOBI) ebook documents.
//!
//! Layout and C ABI/API mirror `bfabiszewski/libmobi` (`src/mobi.h`).

pub mod buffer;
pub mod compression;
pub mod debug;
pub mod encryption;
pub mod error;
pub mod index;
pub mod memory;
pub mod meta;
pub mod miniz;
pub mod mobi;
pub mod opf;
pub mod parse_rawml;
pub mod randombytes;
pub mod read;
pub mod sha1;
pub mod structure;
pub mod types;
pub mod util;
pub mod write;
pub mod xmlwriter;

pub use error::{MobiError, Result};
pub use parse_rawml::{parse_rawml, parse_rawml_opt};
pub use read::{load_bytes, load_bytes_with_opt, load_filename, load_reader};
pub use types::*;
pub use write::{write_file, write_filename, write_to_vec};

/// Library version string.
pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}
