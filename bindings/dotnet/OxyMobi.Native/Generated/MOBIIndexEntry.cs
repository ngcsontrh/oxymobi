namespace OxyMobi.Native;

public unsafe partial struct MOBIIndexEntry
{
    [NativeTypeName("char *")]
    public sbyte* label;

    [NativeTypeName("size_t")]
    public nuint tags_count;

    public MOBIIndexTag* tags;
}
