namespace OxyMobi.Native;

public unsafe partial struct MOBIPdbRecord
{
    [NativeTypeName("uint32_t")]
    public uint offset;

    [NativeTypeName("size_t")]
    public nuint size;

    [NativeTypeName("uint8_t")]
    public byte attributes;

    [NativeTypeName("uint32_t")]
    public uint uid;

    [NativeTypeName("unsigned char *")]
    public byte* data;

    [NativeTypeName("struct MOBIPdbRecord *")]
    public MOBIPdbRecord* next;
}
