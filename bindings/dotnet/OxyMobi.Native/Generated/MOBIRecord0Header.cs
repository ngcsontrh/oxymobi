namespace OxyMobi.Native;

public partial struct MOBIRecord0Header
{
    [NativeTypeName("uint16_t")]
    public ushort compression_type;

    [NativeTypeName("uint32_t")]
    public uint text_length;

    [NativeTypeName("uint16_t")]
    public ushort text_record_count;

    [NativeTypeName("uint16_t")]
    public ushort text_record_size;

    [NativeTypeName("uint16_t")]
    public ushort encryption_type;

    [NativeTypeName("uint16_t")]
    public ushort unknown1;
}
