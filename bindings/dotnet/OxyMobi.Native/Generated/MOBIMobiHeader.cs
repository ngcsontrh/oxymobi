using System.Runtime.CompilerServices;

namespace OxyMobi.Native;

public unsafe partial struct MOBIMobiHeader
{
    [NativeTypeName("char[5]")]
    public _mobi_magic_e__FixedBuffer mobi_magic;

    [NativeTypeName("uint32_t *")]
    public uint* header_length;

    [NativeTypeName("uint32_t *")]
    public uint* mobi_type;

    public MOBIEncoding* text_encoding;

    [NativeTypeName("uint32_t *")]
    public uint* uid;

    [NativeTypeName("uint32_t *")]
    public uint* version;

    [NativeTypeName("uint32_t *")]
    public uint* orth_index;

    [NativeTypeName("uint32_t *")]
    public uint* infl_index;

    [NativeTypeName("uint32_t *")]
    public uint* names_index;

    [NativeTypeName("uint32_t *")]
    public uint* keys_index;

    [NativeTypeName("uint32_t *")]
    public uint* extra0_index;

    [NativeTypeName("uint32_t *")]
    public uint* extra1_index;

    [NativeTypeName("uint32_t *")]
    public uint* extra2_index;

    [NativeTypeName("uint32_t *")]
    public uint* extra3_index;

    [NativeTypeName("uint32_t *")]
    public uint* extra4_index;

    [NativeTypeName("uint32_t *")]
    public uint* extra5_index;

    [NativeTypeName("uint32_t *")]
    public uint* non_text_index;

    [NativeTypeName("uint32_t *")]
    public uint* full_name_offset;

    [NativeTypeName("uint32_t *")]
    public uint* full_name_length;

    [NativeTypeName("uint32_t *")]
    public uint* locale;

    [NativeTypeName("uint32_t *")]
    public uint* dict_input_lang;

    [NativeTypeName("uint32_t *")]
    public uint* dict_output_lang;

    [NativeTypeName("uint32_t *")]
    public uint* min_version;

    [NativeTypeName("uint32_t *")]
    public uint* image_index;

    [NativeTypeName("uint32_t *")]
    public uint* huff_rec_index;

    [NativeTypeName("uint32_t *")]
    public uint* huff_rec_count;

    [NativeTypeName("uint32_t *")]
    public uint* datp_rec_index;

    [NativeTypeName("uint32_t *")]
    public uint* datp_rec_count;

    [NativeTypeName("uint32_t *")]
    public uint* exth_flags;

    [NativeTypeName("uint32_t *")]
    public uint* unknown6;

    [NativeTypeName("uint32_t *")]
    public uint* drm_offset;

    [NativeTypeName("uint32_t *")]
    public uint* drm_count;

    [NativeTypeName("uint32_t *")]
    public uint* drm_size;

    [NativeTypeName("uint32_t *")]
    public uint* drm_flags;

    [NativeTypeName("uint16_t *")]
    public ushort* first_text_index;

    [NativeTypeName("uint16_t *")]
    public ushort* last_text_index;

    [NativeTypeName("uint32_t *")]
    public uint* fdst_index;

    [NativeTypeName("uint32_t *")]
    public uint* fdst_section_count;

    [NativeTypeName("uint32_t *")]
    public uint* fcis_index;

    [NativeTypeName("uint32_t *")]
    public uint* fcis_count;

    [NativeTypeName("uint32_t *")]
    public uint* flis_index;

    [NativeTypeName("uint32_t *")]
    public uint* flis_count;

    [NativeTypeName("uint32_t *")]
    public uint* unknown10;

    [NativeTypeName("uint32_t *")]
    public uint* unknown11;

    [NativeTypeName("uint32_t *")]
    public uint* srcs_index;

    [NativeTypeName("uint32_t *")]
    public uint* srcs_count;

    [NativeTypeName("uint32_t *")]
    public uint* unknown12;

    [NativeTypeName("uint32_t *")]
    public uint* unknown13;

    [NativeTypeName("uint16_t *")]
    public ushort* extra_flags;

    [NativeTypeName("uint32_t *")]
    public uint* ncx_index;

    [NativeTypeName("uint32_t *")]
    public uint* unknown14;

    [NativeTypeName("uint32_t *")]
    public uint* fragment_index;

    [NativeTypeName("uint32_t *")]
    public uint* unknown15;

    [NativeTypeName("uint32_t *")]
    public uint* skeleton_index;

    [NativeTypeName("uint32_t *")]
    public uint* datp_index;

    [NativeTypeName("uint32_t *")]
    public uint* unknown16;

    [NativeTypeName("uint32_t *")]
    public uint* guide_index;

    [NativeTypeName("uint32_t *")]
    public uint* unknown17;

    [NativeTypeName("uint32_t *")]
    public uint* unknown18;

    [NativeTypeName("uint32_t *")]
    public uint* unknown19;

    [NativeTypeName("uint32_t *")]
    public uint* unknown20;

    [NativeTypeName("char *")]
    public sbyte* full_name;

    [InlineArray(5)]
    public partial struct _mobi_magic_e__FixedBuffer
    {
        public sbyte e0;
    }
}
