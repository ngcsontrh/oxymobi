namespace OxyMobi.Native;

public unsafe partial struct MOBIIndx
{
    [NativeTypeName("size_t")]
    public nuint type;

    [NativeTypeName("size_t")]
    public nuint entries_count;

    public MOBIEncoding encoding;

    [NativeTypeName("size_t")]
    public nuint total_entries_count;

    [NativeTypeName("size_t")]
    public nuint ordt_offset;

    [NativeTypeName("size_t")]
    public nuint ligt_offset;

    [NativeTypeName("size_t")]
    public nuint ligt_entries_count;

    [NativeTypeName("size_t")]
    public nuint cncx_records_count;

    public MOBIPdbRecord* cncx_record;

    public MOBIIndexEntry* entries;

    [NativeTypeName("char *")]
    public sbyte* orth_index_name;
}
