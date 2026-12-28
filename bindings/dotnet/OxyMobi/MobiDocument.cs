using System.Runtime.InteropServices;
using System.Text;
using OxyMobi.Native;

namespace OxyMobi;

/// <summary>
/// Managed wrapper over a native <see cref="MOBIData"/> handle.
/// Always disposes the root handle once (safe for hybrid MOBI documents whose <c>next</c> node shares pointers).
/// </summary>
public sealed unsafe class MobiDocument : IDisposable
{
    private MOBIData* _handle;

    private MobiDocument(MOBIData* handle)
    {
        _handle = handle;
    }

    /// <summary>Gets the underlying native library version string.</summary>
    public static string LibraryVersion
    {
        get
        {
            sbyte* ptr = NativeMethods.mobi_version();
            return ptr is null ? string.Empty : Marshal.PtrToStringUTF8((nint)ptr) ?? string.Empty;
        }
    }

    /// <summary>Creates an empty MOBI document handle.</summary>
    public static MobiDocument Create()
    {
        MOBIData* handle = NativeMethods.mobi_init();
        if (handle is null)
        {
            throw new MobiException(MobiErrorCode.InitFailed, "mobi_init returned null");
        }
        return new MobiDocument(handle);
    }

    /// <summary>Loads a MOBI document from a memory span using <c>mobi_load_buffer</c>.</summary>
    public static MobiDocument Load(ReadOnlySpan<byte> data)
    {
        var doc = Create();
        try
        {
            fixed (byte* ptr = data)
            {
                MOBI_RET ret = NativeMethods.mobi_load_buffer(doc._handle, ptr, (nuint)data.Length);
                MobiException.ThrowIfError(ret, nameof(NativeMethods.mobi_load_buffer));
            }
            return doc;
        }
        catch
        {
            doc.Dispose();
            throw;
        }
    }

    /// <summary>Loads a MOBI document from a file path on disk.</summary>
    public static MobiDocument LoadFile(string path)
    {
        ArgumentNullException.ThrowIfNull(path);
        var doc = Create();
        try
        {
            WithUtf8(path, ptr =>
            {
                MOBI_RET ret = NativeMethods.mobi_load_filename(doc._handle, ptr);
                MobiException.ThrowIfError(ret, nameof(NativeMethods.mobi_load_filename));
            });
            return doc;
        }
        catch
        {
            doc.Dispose();
            throw;
        }
    }

    /// <summary>Serializes the document to a byte array using <c>mobi_write_buffer</c>.</summary>
    public byte[] Write()
    {
        EnsureNotDisposed();
        byte* outData = null;
        nuint outLen = 0;
        MOBI_RET ret = NativeMethods.mobi_write_buffer(_handle, &outData, &outLen);
        MobiException.ThrowIfError(ret, nameof(NativeMethods.mobi_write_buffer));
        if (outData is null)
        {
            return [];
        }
        try
        {
            return new ReadOnlySpan<byte>(outData, checked((int)outLen)).ToArray();
        }
        finally
        {
            NativeMethods.mobi_free_buffer(outData);
        }
    }

    /// <summary>Parses the KF7 part of the document.</summary>
    public void ParseKf7()
    {
        EnsureNotDisposed();
        MobiException.ThrowIfError(NativeMethods.mobi_parse_kf7(_handle), nameof(NativeMethods.mobi_parse_kf7));
    }

    /// <summary>Parses the KF8 part of the document.</summary>
    public void ParseKf8()
    {
        EnsureNotDisposed();
        MobiException.ThrowIfError(NativeMethods.mobi_parse_kf8(_handle), nameof(NativeMethods.mobi_parse_kf8));
    }

    /// <summary>Extracts the raw decompressed markup bytes (RAWML).</summary>
    public byte[] GetRawml()
    {
        EnsureNotDisposed();
        nuint len = NativeMethods.mobi_get_text_maxsize(_handle);
        if (len == 0)
        {
            return [];
        }
        var buffer = new byte[checked((int)len)];
        fixed (byte* ptr = buffer)
        {
            MOBI_RET ret = NativeMethods.mobi_get_rawml(_handle, (sbyte*)ptr, &len);
            MobiException.ThrowIfError(ret, nameof(NativeMethods.mobi_get_rawml));
        }
        if ((int)len < buffer.Length)
        {
            Array.Resize(ref buffer, checked((int)len));
        }
        return buffer;
    }

    public bool IsEncrypted => NativeMethods.mobi_is_encrypted(EnsureNotDisposed());
    public bool IsHybrid => NativeMethods.mobi_is_hybrid(EnsureNotDisposed());
    public bool IsKf8 => NativeMethods.mobi_is_kf8(EnsureNotDisposed());
    public bool IsMobipocket => NativeMethods.mobi_is_mobipocket(EnsureNotDisposed());
    public bool IsDictionary => NativeMethods.mobi_is_dictionary(EnsureNotDisposed());
    public bool IsReplica => NativeMethods.mobi_is_replica(EnsureNotDisposed());
    public nuint FileVersion => NativeMethods.mobi_get_fileversion(EnsureNotDisposed());

    /// <summary>Gets or sets the document title metadata.</summary>
    public string? Title
    {
        get => TakeOwnedUtf8(NativeMethods.mobi_meta_get_title(EnsureNotDisposed()));
        set => SetMeta(value, &NativeMethods.mobi_meta_set_title, &NativeMethods.mobi_meta_delete_title);
    }

    /// <summary>Gets or sets the document author metadata.</summary>
    public string? Author
    {
        get => TakeOwnedUtf8(NativeMethods.mobi_meta_get_author(EnsureNotDisposed()));
        set => SetMeta(value, &NativeMethods.mobi_meta_set_author, &NativeMethods.mobi_meta_delete_author);
    }

    /// <summary>Gets or sets the document publisher metadata.</summary>
    public string? Publisher
    {
        get => TakeOwnedUtf8(NativeMethods.mobi_meta_get_publisher(EnsureNotDisposed()));
        set => SetMeta(value, &NativeMethods.mobi_meta_set_publisher, &NativeMethods.mobi_meta_delete_publisher);
    }

    /// <summary>Gets or sets the document description metadata.</summary>
    public string? Description
    {
        get => TakeOwnedUtf8(NativeMethods.mobi_meta_get_description(EnsureNotDisposed()));
        set => SetMeta(value, &NativeMethods.mobi_meta_set_description, &NativeMethods.mobi_meta_delete_description);
    }

    /// <summary>Gets or sets the document ISBN metadata.</summary>
    public string? Isbn
    {
        get => TakeOwnedUtf8(NativeMethods.mobi_meta_get_isbn(EnsureNotDisposed()));
        set => SetMeta(value, &NativeMethods.mobi_meta_set_isbn, &NativeMethods.mobi_meta_delete_isbn);
    }

    /// <summary>Gets or sets the document language metadata.</summary>
    public string? Language
    {
        get => TakeOwnedUtf8(NativeMethods.mobi_meta_get_language(EnsureNotDisposed()));
        set => SetMeta(value, &NativeMethods.mobi_meta_set_language, &NativeMethods.mobi_meta_delete_language);
    }

    /// <summary>Gets or sets the document ASIN metadata.</summary>
    public string? Asin
    {
        get => TakeOwnedUtf8(NativeMethods.mobi_meta_get_asin(EnsureNotDisposed()));
        set => SetMeta(value, &NativeMethods.mobi_meta_set_asin, &NativeMethods.mobi_meta_delete_asin);
    }

    /// <summary>Sets a DRM decryption key using a PID string.</summary>
    public void SetDrmKey(string pid)
    {
        ArgumentNullException.ThrowIfNull(pid);
        var handle = EnsureNotDisposed();
        WithUtf8(pid, ptr => MobiException.ThrowIfError(NativeMethods.mobi_drm_setkey(handle, ptr), nameof(NativeMethods.mobi_drm_setkey)));
    }

    /// <summary>Decrypts DRM-protected records using the configured key.</summary>
    public void Decrypt()
    {
        MobiException.ThrowIfError(NativeMethods.mobi_drm_decrypt(EnsureNotDisposed()), nameof(NativeMethods.mobi_drm_decrypt));
    }

    /// <summary>Encrypts records using the configured key.</summary>
    public void Encrypt()
    {
        MobiException.ThrowIfError(NativeMethods.mobi_drm_encrypt(EnsureNotDisposed()), nameof(NativeMethods.mobi_drm_encrypt));
    }

    /// <summary>Gets the decoded document full name from the MOBI header.</summary>
    public string GetFullName()
    {
        var handle = EnsureNotDisposed();
        Span<byte> buf = stackalloc byte[512];
        fixed (byte* ptr = buf)
        {
            MOBI_RET ret = NativeMethods.mobi_get_fullname(handle, (sbyte*)ptr, (nuint)buf.Length);
            MobiException.ThrowIfError(ret, nameof(NativeMethods.mobi_get_fullname));
            int nul = buf.IndexOf((byte)0);
            return Encoding.UTF8.GetString(nul >= 0 ? buf[..nul] : buf);
        }
    }

    public void Dispose()
    {
        MOBIData* handle = _handle;
        if (handle is not null)
        {
            _handle = null;
            NativeMethods.mobi_free(handle);
        }
        GC.SuppressFinalize(this);
    }

    ~MobiDocument()
    {
        Dispose();
    }

    private MOBIData* EnsureNotDisposed()
    {
        MOBIData* handle = _handle;
        ObjectDisposedException.ThrowIf(handle is null, this);
        return handle;
    }

    private void SetMeta(
        string? value,
        delegate* managed<MOBIData*, sbyte*, MOBI_RET> setter,
        delegate* managed<MOBIData*, MOBI_RET> deleter)
    {
        var handle = EnsureNotDisposed();
        if (value is null)
        {
            MobiException.ThrowIfError(deleter(handle));
            return;
        }
        WithUtf8(value, ptr => MobiException.ThrowIfError(setter(handle, ptr)));
    }

    private static string? TakeOwnedUtf8(sbyte* ptr)
    {
        if (ptr is null)
        {
            return null;
        }
        try
        {
            return Marshal.PtrToStringUTF8((nint)ptr);
        }
        finally
        {
            NativeMethods.mobi_free_buffer(ptr);
        }
    }

    private delegate void Utf8PointerAction(sbyte* ptr);

    private static void WithUtf8(string value, Utf8PointerAction action)
    {
        int byteCount = Encoding.UTF8.GetByteCount(value);
        byte[]? rented = null;
        Span<byte> utf8 = byteCount < 256
            ? stackalloc byte[byteCount + 1]
            : (rented = new byte[byteCount + 1]);
        int written = Encoding.UTF8.GetBytes(value, utf8);
        utf8[written] = 0;
        fixed (byte* ptr = utf8)
        {
            action((sbyte*)ptr);
        }
        _ = rented;
    }
}
