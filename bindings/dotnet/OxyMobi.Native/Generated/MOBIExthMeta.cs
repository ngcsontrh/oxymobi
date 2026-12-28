namespace OxyMobi.Native;

public unsafe partial struct MOBIExthMeta
{
    public MOBIExthTag tag;

    public MOBIExthType type;

    [NativeTypeName("char *")]
    public sbyte* name;
}
