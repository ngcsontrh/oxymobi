namespace OxyMobi.Native;

public unsafe partial struct MOBIExthHeader
{
    [NativeTypeName("uint32_t")]
    public uint tag;

    [NativeTypeName("uint32_t")]
    public uint size;

    public void* data;

    [NativeTypeName("struct MOBIExthHeader *")]
    public MOBIExthHeader* next;
}
