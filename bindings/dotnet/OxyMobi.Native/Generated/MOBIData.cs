namespace OxyMobi.Native;

public unsafe partial struct MOBIData
{
    [NativeTypeName("_Bool")]
    public bool use_kf8;

    [NativeTypeName("uint32_t")]
    public uint kf8_boundary_offset;

    [NativeTypeName("unsigned char *")]
    public byte* drm_key;

    public MOBIPdbHeader* ph;

    public MOBIRecord0Header* rh;

    public MOBIMobiHeader* mh;

    public MOBIExthHeader* eh;

    public MOBIPdbRecord* rec;

    [NativeTypeName("struct MOBIData *")]
    public MOBIData* next;

    public void* internals;
}
