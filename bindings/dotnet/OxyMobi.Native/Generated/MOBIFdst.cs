namespace OxyMobi.Native;

public unsafe partial struct MOBIFdst
{
    [NativeTypeName("size_t")]
    public nuint fdst_section_count;

    [NativeTypeName("uint32_t *")]
    public uint* fdst_section_starts;

    [NativeTypeName("uint32_t *")]
    public uint* fdst_section_ends;
}
