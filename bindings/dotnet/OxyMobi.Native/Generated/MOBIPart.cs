namespace OxyMobi.Native;

public unsafe partial struct MOBIPart
{
    [NativeTypeName("size_t")]
    public nuint uid;

    public MOBIFiletype type;

    [NativeTypeName("size_t")]
    public nuint size;

    [NativeTypeName("unsigned char *")]
    public byte* data;

    [NativeTypeName("struct MOBIPart *")]
    public MOBIPart* next;
}
