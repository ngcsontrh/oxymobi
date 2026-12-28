using System.Buffers.Binary;
using System.Text;
using OxyMobi.Native;

namespace OxyMobi.Tests;

public sealed unsafe class MobiWrapperTests
{
    [Fact]
    public void LibraryVersion_IsNotEmpty()
    {
        string version = MobiDocument.LibraryVersion;
        Assert.False(string.IsNullOrWhiteSpace(version));
    }

    [Fact]
    public void NativeStructSizes_MatchExpectedAbi()
    {
        Assert.Equal(nint.Size == 8 ? 72 : 36, sizeof(MOBIData));
        Assert.Equal(40, sizeof(MOBIFileMeta));
        Assert.Equal(88, sizeof(MOBIPdbHeader));
        Assert.Equal(16, sizeof(MOBIRecord0Header));
        Assert.Equal(nint.Size == 8 ? 24 : 16, sizeof(MOBIExthHeader));
        Assert.Equal(nint.Size == 8 ? 88 : 44, sizeof(MOBIRawml));
    }

    [Fact]
    public void CreateAndDispose_IsIdempotentAndThrowsAfterDispose()
    {
        var doc = MobiDocument.Create();
        doc.Dispose();
        doc.Dispose();

        Assert.Throws<ObjectDisposedException>(() => _ = doc.FileVersion);
    }

    [Fact]
    public void Load_InvalidBuffer_ThrowsMobiException()
    {
        byte[] garbage = [0x01, 0x02, 0x03, 0x04];
        var ex = Assert.Throws<MobiException>(() => MobiDocument.Load(garbage));
        Assert.NotEqual(MobiErrorCode.Success, ex.ErrorCode);
    }

    [Fact]
    public void Load_Metadata_Write_RoundTrip()
    {
        byte[] sample = BuildMinimalMobi("Hello OxyMobi", "Sample body text.");

        using var doc = MobiDocument.Load(sample);
        Assert.True(doc.IsMobipocket);
        Assert.False(doc.IsEncrypted);
        Assert.Equal("Hello OxyMobi", doc.GetFullName());

        doc.Title = "Updated Title";
        doc.Author = "OxyMobi Author";
        Assert.Equal("Updated Title", doc.Title);
        Assert.Equal("OxyMobi Author", doc.Author);

        byte[] written = doc.Write();
        Assert.NotEmpty(written);

        using var reloaded = MobiDocument.Load(written);
        Assert.Equal("Updated Title", reloaded.Title);
        Assert.Equal("OxyMobi Author", reloaded.Author);
    }

    private static byte[] BuildMinimalMobi(string title, string body)
    {
        byte[] titleBytes = Encoding.UTF8.GetBytes(title);
        byte[] bodyBytes = Encoding.UTF8.GetBytes(body);

        // Record 0: 16-byte PalmDOC header + 232-byte MOBI header + full name
        int rec0Len = 16 + 232 + titleBytes.Length;
        byte[] rec0 = new byte[rec0Len];
        BinaryPrimitives.WriteUInt16BigEndian(rec0.AsSpan(0, 2), 1); // compression: none
        BinaryPrimitives.WriteUInt32BigEndian(rec0.AsSpan(4, 4), (uint)bodyBytes.Length); // text_length
        BinaryPrimitives.WriteUInt16BigEndian(rec0.AsSpan(8, 2), 1); // text_record_count
        BinaryPrimitives.WriteUInt16BigEndian(rec0.AsSpan(10, 2), 4096); // text_record_size

        Encoding.ASCII.GetBytes("MOBI").CopyTo(rec0, 16);
        BinaryPrimitives.WriteUInt32BigEndian(rec0.AsSpan(20, 4), 232); // header_length
        BinaryPrimitives.WriteUInt32BigEndian(rec0.AsSpan(24, 4), 2); // mobi_type: book
        BinaryPrimitives.WriteUInt32BigEndian(rec0.AsSpan(28, 4), 65001); // UTF-8
        BinaryPrimitives.WriteUInt32BigEndian(rec0.AsSpan(32, 4), 1); // uid
        BinaryPrimitives.WriteUInt32BigEndian(rec0.AsSpan(36, 4), 6); // version
        BinaryPrimitives.WriteUInt32BigEndian(rec0.AsSpan(80, 4), 0xffffffff); // first_non_text
        BinaryPrimitives.WriteUInt32BigEndian(rec0.AsSpan(84, 4), 16 + 232); // full_name_offset
        BinaryPrimitives.WriteUInt32BigEndian(rec0.AsSpan(88, 4), (uint)titleBytes.Length); // full_name_length
        BinaryPrimitives.WriteUInt32BigEndian(rec0.AsSpan(104, 4), 1); // min_version
        BinaryPrimitives.WriteUInt32BigEndian(rec0.AsSpan(108, 4), 2); // first_res_index
        titleBytes.CopyTo(rec0, 16 + 232);

        // PalmDB header (78 bytes) + 2 record info entries (16 bytes) + 2-byte gap
        int headerLen = 78 + (2 * 8) + 2;
        byte[] file = new byte[headerLen + rec0.Length + bodyBytes.Length];
        byte[] dbName = Encoding.ASCII.GetBytes("Minimal_OxyMobi");
        dbName.CopyTo(file, 0);
        Encoding.ASCII.GetBytes("BOOK").CopyTo(file, 60);
        Encoding.ASCII.GetBytes("MOBI").CopyTo(file, 64);
        BinaryPrimitives.WriteUInt16BigEndian(file.AsSpan(76, 2), 2); // rec_count

        // Record 0 info
        BinaryPrimitives.WriteUInt32BigEndian(file.AsSpan(78, 4), (uint)headerLen);
        BinaryPrimitives.WriteUInt32BigEndian(file.AsSpan(82, 4), 0);
        // Record 1 info
        BinaryPrimitives.WriteUInt32BigEndian(file.AsSpan(86, 4), (uint)(headerLen + rec0.Length));
        BinaryPrimitives.WriteUInt32BigEndian(file.AsSpan(90, 4), 1);

        rec0.CopyTo(file, headerLen);
        bodyBytes.CopyTo(file, headerLen + rec0.Length);
        return file;
    }
}
