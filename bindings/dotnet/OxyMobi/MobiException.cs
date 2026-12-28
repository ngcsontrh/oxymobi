using OxyMobi.Native;

namespace OxyMobi;

/// <summary>
/// Exception thrown when an underlying oxymobi operation returns an error code.
/// </summary>
public sealed class MobiException : Exception
{
    public MobiErrorCode ErrorCode { get; }

    public MobiException(MobiErrorCode errorCode, string? message = null)
        : base(message ?? $"oxymobi error: {errorCode} ({(uint)errorCode})")
    {
        ErrorCode = errorCode;
    }

    internal static void ThrowIfError(MOBI_RET ret, string? context = null)
    {
        if (ret != MOBI_RET.MOBI_SUCCESS)
        {
            var code = (MobiErrorCode)ret;
            var msg = context is null
                ? $"oxymobi error: {code} ({(uint)code})"
                : $"{context} failed: {code} ({(uint)code})";
            throw new MobiException(code, msg);
        }
    }
}
