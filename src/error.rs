//! Error types matching `MOBI_RET` from libmobi.

use std::fmt;
use std::io;

/// Error codes returned by oxymobi functions.
#[derive(Debug)]
pub enum MobiError {
    /// Generic error return value (`MOBI_ERROR`).
    Error(String),
    /// Wrong function parameter (`MOBI_PARAM_ERR`).
    ParamErr,
    /// Corrupted data (`MOBI_DATA_CORRUPT`).
    DataCorrupt(String),
    /// File not found (`MOBI_FILE_NOT_FOUND`).
    FileNotFound,
    /// Unsupported encrypted data (`MOBI_FILE_ENCRYPTED`).
    FileEncrypted,
    /// Unsupported document type (`MOBI_FILE_UNSUPPORTED`).
    FileUnsupported,
    /// Memory allocation error (`MOBI_MALLOC_FAILED`).
    MallocFailed,
    /// Initialization error (`MOBI_INIT_FAILED`).
    InitFailed,
    /// Out of buffer error (`MOBI_BUFFER_END`).
    BufferEnd,
    /// XML writer error (`MOBI_XML_ERR`).
    XmlErr(String),
    /// Invalid DRM PID (`MOBI_DRM_PIDINV`).
    DrmPidInvalid,
    /// DRM key not found (`MOBI_DRM_KEYNOTFOUND`).
    DrmKeyNotFound,
    /// DRM unsupported (`MOBI_DRM_UNSUPPORTED`).
    DrmUnsupported,
    /// Writing to file failed (`MOBI_WRITE_FAILED`).
    WriteFailed,
    /// DRM expired (`MOBI_DRM_EXPIRED`).
    DrmExpired,
    /// DRM random bytes generation failed (`MOBI_DRM_RANDOM_ERR`).
    DrmRandomErr,
    /// Underlying I/O error.
    Io(io::Error),
}

impl MobiError {
    /// Return a numeric code matching libmobi's `MOBI_RET` enum.
    pub fn code(&self) -> i32 {
        match self {
            MobiError::Error(_) => 1,
            MobiError::ParamErr => 2,
            MobiError::DataCorrupt(_) => 3,
            MobiError::FileNotFound => 4,
            MobiError::FileEncrypted => 5,
            MobiError::FileUnsupported => 6,
            MobiError::MallocFailed => 7,
            MobiError::InitFailed => 8,
            MobiError::BufferEnd => 9,
            MobiError::XmlErr(_) => 10,
            MobiError::DrmPidInvalid => 11,
            MobiError::DrmKeyNotFound => 12,
            MobiError::DrmUnsupported => 13,
            MobiError::WriteFailed => 14,
            MobiError::DrmExpired => 15,
            MobiError::DrmRandomErr => 16,
            MobiError::Io(_) => 1,
        }
    }

    pub fn corrupt(msg: impl Into<String>) -> Self {
        MobiError::DataCorrupt(msg.into())
    }

    pub fn msg(msg: impl Into<String>) -> Self {
        MobiError::Error(msg.into())
    }

    pub fn xml(msg: impl Into<String>) -> Self {
        MobiError::XmlErr(msg.into())
    }
}

impl fmt::Display for MobiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MobiError::Error(s) => write!(f, "{s}"),
            MobiError::ParamErr => write!(f, "Invalid parameter"),
            MobiError::DataCorrupt(s) => write!(f, "Corrupted data: {s}"),
            MobiError::FileNotFound => write!(f, "File not found"),
            MobiError::FileEncrypted => write!(f, "File is encrypted"),
            MobiError::FileUnsupported => write!(f, "Unsupported file format"),
            MobiError::MallocFailed => write!(f, "Memory allocation failed"),
            MobiError::InitFailed => write!(f, "Initialization failed"),
            MobiError::BufferEnd => write!(f, "Unexpected end of buffer"),
            MobiError::XmlErr(s) => write!(f, "XML writer error: {s}"),
            MobiError::DrmPidInvalid => write!(f, "Invalid DRM PID"),
            MobiError::DrmKeyNotFound => write!(f, "DRM key not found"),
            MobiError::DrmUnsupported => write!(f, "DRM operation unsupported"),
            MobiError::WriteFailed => write!(f, "Write failed"),
            MobiError::DrmExpired => write!(f, "DRM expired"),
            MobiError::DrmRandomErr => write!(f, "Random bytes generation failed"),
            MobiError::Io(e) => write!(f, "I/O error: {e}"),
        }
    }
}

impl std::error::Error for MobiError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            MobiError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for MobiError {
    fn from(e: io::Error) -> Self {
        if e.kind() == io::ErrorKind::NotFound {
            MobiError::FileNotFound
        } else {
            MobiError::Io(e)
        }
    }
}

pub type Result<T> = std::result::Result<T, MobiError>;
