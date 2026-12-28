using System.Runtime.CompilerServices;

namespace OxyMobi.Native;

public partial struct MOBIFileMeta
{
    public MOBIFiletype type;

    [NativeTypeName("char[5]")]
    public _extension_e__FixedBuffer extension;

    [NativeTypeName("char[30]")]
    public _mime_type_e__FixedBuffer mime_type;

    [InlineArray(5)]
    public partial struct _extension_e__FixedBuffer
    {
        public sbyte e0;
    }

    [InlineArray(30)]
    public partial struct _mime_type_e__FixedBuffer
    {
        public sbyte e0;
    }
}
