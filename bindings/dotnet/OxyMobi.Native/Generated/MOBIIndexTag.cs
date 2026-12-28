namespace OxyMobi.Native;

public unsafe partial struct MOBIIndexTag
{
    [NativeTypeName("size_t")]
    public nuint tagid;

    [NativeTypeName("size_t")]
    public nuint tagvalues_count;

    [NativeTypeName("uint32_t *")]
    public uint* tagvalues;
}
