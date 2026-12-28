//! Pure-Rust port of [`libmobi`](https://github.com/bfabiszewski/libmobi) for handling
//! Mobipocket/Kindle (`MOBI`, `AZW`, `AZW3`, `PRC`) ebook documents.
//!
//! Zero external crate dependencies (`std` + OS/libc FFI only). The library target name
//! is `mobi`, while the Cargo package name is `oxymobi`.
//!
//! # Quick Start
//!
//! ```no_run
//! use mobi::{load_filename, parse_rawml, write_filename};
//!
//! fn main() -> mobi::Result<()> {
//!     let mut book = load_filename("book.mobi")?;
//!     println!("Title: {:?}", book.meta_get_title());
//!     println!("Author: {:?}", book.meta_get_author());
//!     println!("Version: {}", book.get_fileversion());
//!
//!     let rawml = parse_rawml(&book)?;
//!     println!(
//!         "Parts: {} markup, {} flows, {} resources",
//!         rawml.markup.len(),
//!         rawml.flow.len(),
//!         rawml.resources.len()
//!     );
//!
//!     book.meta_set_title("Updated Title")?;
//!     write_filename("book-updated.mobi", &mut book)?;
//!     Ok(())
//! }
//! ```
//!
//! # Main Entry Points
//!
//! - **I/O**: [`load_filename`], [`load_bytes`], [`load_bytes_with_opt`], [`load_reader`],
//!   [`write_filename`], [`write_to_vec`], [`write_file`]
//! - **Parsing & reconstruction**: [`parse_rawml()`], [`parse_rawml_opt`], [`MobiData::get_rawml`]
//! - **Metadata & headers**: methods on [`MobiData`] in [`meta`] and [`util`]
//! - **DRM**: [`MobiData::drm_setkey`], [`MobiData::drm_setkey_serial`],
//!   [`MobiData::drm_addvoucher`], [`MobiData::drm_decrypt`], [`MobiData::drm_encrypt`]
//! - **Errors**: [`MobiError`] and [`Result`]
//! - **C ABI**: `extern "C"` exports in [`mobi`] and [`memory`] matching `src/mobi.h`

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
