using System.Runtime.CompilerServices;

namespace OxyMobi.Native;

public partial struct MOBIPdbHeader
{
    [NativeTypeName("char[33]")]
    public _name_e__FixedBuffer name;

    [NativeTypeName("uint16_t")]
    public ushort attributes;

    [NativeTypeName("uint16_t")]
    public ushort version;

    [NativeTypeName("uint32_t")]
    public uint ctime;

    [NativeTypeName("uint32_t")]
    public uint mtime;

    [NativeTypeName("uint32_t")]
    public uint btime;

    [NativeTypeName("uint32_t")]
    public uint mod_num;

    [NativeTypeName("uint32_t")]
    public uint appinfo_offset;

    [NativeTypeName("uint32_t")]
    public uint sortinfo_offset;

    [NativeTypeName("char[5]")]
    public _type_e__FixedBuffer type;

    [NativeTypeName("char[5]")]
    public _creator_e__FixedBuffer creator;

    [NativeTypeName("uint32_t")]
    public uint uid;

    [NativeTypeName("uint32_t")]
    public uint next_rec;

    [NativeTypeName("uint16_t")]
    public ushort rec_count;

    [InlineArray(33)]
    public partial struct _name_e__FixedBuffer
    {
        public sbyte e0;
    }

    [InlineArray(5)]
    public partial struct _type_e__FixedBuffer
    {
        public sbyte e0;
    }

    [InlineArray(5)]
    public partial struct _creator_e__FixedBuffer
    {
        public sbyte e0;
    }
}
