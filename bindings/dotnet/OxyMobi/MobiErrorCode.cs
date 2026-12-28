namespace OxyMobi;

/// <summary>
/// Error codes returned by oxymobi operations.
/// </summary>
public enum MobiErrorCode : uint
{
    Success = 0,
    Error = 1,
    InvalidParameter = 2,
    DataCorrupt = 3,
    FileNotFound = 4,
    FileEncrypted = 5,
    FileUnsupported = 6,
    AllocationFailed = 7,
    InitFailed = 8,
    BufferEnd = 9,
    XmlError = 10,
    DrmInvalidPid = 11,
    DrmKeyNotFound = 12,
    DrmUnsupported = 13,
    WriteFailed = 14,
    DrmExpired = 15,
    DrmRandomError = 16,
}
