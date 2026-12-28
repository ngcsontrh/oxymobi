using System.Runtime.CompilerServices;
using System.Runtime.InteropServices;

namespace OxyMobi.Native;

public static unsafe partial class NativeMethods
{
    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("const char *")]
    public static partial sbyte* mobi_version();

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_load_filename(MOBIData* m, [NativeTypeName("const char *")] sbyte* path);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBIData* mobi_init();

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial void mobi_free(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_parse_kf7(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_parse_kf8(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_parse_rawml(MOBIRawml* rawml, [NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_parse_rawml_opt(MOBIRawml* rawml, [NativeTypeName("const MOBIData *")] MOBIData* m, [NativeTypeName("_Bool")] [MarshalAs(UnmanagedType.U1)] bool parse_toc, [NativeTypeName("_Bool")] [MarshalAs(UnmanagedType.U1)] bool parse_dict, [NativeTypeName("_Bool")] [MarshalAs(UnmanagedType.U1)] bool reconstruct);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_get_rawml([NativeTypeName("const MOBIData *")] MOBIData* m, [NativeTypeName("char *")] sbyte* text, [NativeTypeName("size_t *")] nuint* len);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_decode_font_resource([NativeTypeName("unsigned char **")] byte** decoded_font, [NativeTypeName("size_t *")] nuint* decoded_size, MOBIPart* part);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_decode_audio_resource([NativeTypeName("unsigned char **")] byte** decoded_resource, [NativeTypeName("size_t *")] nuint* decoded_size, MOBIPart* part);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_decode_video_resource([NativeTypeName("unsigned char **")] byte** decoded_resource, [NativeTypeName("size_t *")] nuint* decoded_size, MOBIPart* part);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_get_embedded_source([NativeTypeName("unsigned char **")] byte** data, [NativeTypeName("size_t *")] nuint* size, [NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_get_embedded_log([NativeTypeName("unsigned char **")] byte** data, [NativeTypeName("size_t *")] nuint* size, [NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBIPdbRecord* mobi_get_record_by_uid([NativeTypeName("const MOBIData *")] MOBIData* m, [NativeTypeName("const size_t")] nuint uid);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBIPdbRecord* mobi_get_record_by_seqnumber([NativeTypeName("const MOBIData *")] MOBIData* m, [NativeTypeName("const size_t")] nuint uid);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBIPart* mobi_get_flow_by_uid([NativeTypeName("const MOBIRawml *")] MOBIRawml* rawml, [NativeTypeName("const size_t")] nuint uid);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBIPart* mobi_get_flow_by_fid([NativeTypeName("const MOBIRawml *")] MOBIRawml* rawml, [NativeTypeName("const char *")] sbyte* fid);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBIPart* mobi_get_resource_by_uid([NativeTypeName("const MOBIRawml *")] MOBIRawml* rawml, [NativeTypeName("const size_t")] nuint uid);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBIPart* mobi_get_resource_by_fid([NativeTypeName("const MOBIRawml *")] MOBIRawml* rawml, [NativeTypeName("const char *")] sbyte* fid);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBIPart* mobi_get_part_by_uid([NativeTypeName("const MOBIRawml *")] MOBIRawml* rawml, [NativeTypeName("const size_t")] nuint uid);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_get_fullname([NativeTypeName("const MOBIData *")] MOBIData* m, [NativeTypeName("char *")] sbyte* fullname, [NativeTypeName("const size_t")] nuint len);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("size_t")]
    public static partial nuint mobi_get_first_resource_record([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("size_t")]
    public static partial nuint mobi_get_text_maxsize([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("uint16_t")]
    public static partial ushort mobi_get_textrecord_maxsize([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("size_t")]
    public static partial nuint mobi_get_kf8offset([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("size_t")]
    public static partial nuint mobi_get_kf8boundary_seqnumber([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("size_t")]
    public static partial nuint mobi_get_record_extrasize([NativeTypeName("const MOBIPdbRecord *")] MOBIPdbRecord* record, [NativeTypeName("const uint16_t")] ushort flags);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("size_t")]
    public static partial nuint mobi_get_record_mb_extrasize([NativeTypeName("const MOBIPdbRecord *")] MOBIPdbRecord* record, [NativeTypeName("const uint16_t")] ushort flags);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("size_t")]
    public static partial nuint mobi_get_fileversion([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("size_t")]
    public static partial nuint mobi_get_fdst_record_number([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBIExthHeader* mobi_get_exthrecord_by_tag([NativeTypeName("const MOBIData *")] MOBIData* m, [NativeTypeName("const MOBIExthTag")] MOBIExthTag tag);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBIExthHeader* mobi_next_exthrecord_by_tag([NativeTypeName("const MOBIData *")] MOBIData* m, [NativeTypeName("const MOBIExthTag")] MOBIExthTag tag, MOBIExthHeader** start);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_delete_exthrecord_by_tag(MOBIData* m, [NativeTypeName("const MOBIExthTag")] MOBIExthTag tag);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_add_exthrecord(MOBIData* m, [NativeTypeName("const MOBIExthTag")] MOBIExthTag tag, [NativeTypeName("const uint32_t")] uint size, [NativeTypeName("const void *")] void* value);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBIExthMeta mobi_get_exthtagmeta_by_tag([NativeTypeName("const MOBIExthTag")] MOBIExthTag tag);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBIFileMeta mobi_get_filemeta_by_type([NativeTypeName("const MOBIFiletype")] MOBIFiletype type);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("uint32_t")]
    public static partial uint mobi_decode_exthvalue([NativeTypeName("const unsigned char *")] byte* data, [NativeTypeName("const size_t")] nuint size);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("char *")]
    public static partial sbyte* mobi_decode_exthstring([NativeTypeName("const MOBIData *")] MOBIData* m, [NativeTypeName("const unsigned char *")] byte* data, [NativeTypeName("const size_t")] nuint size);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("const char *")]
    public static partial sbyte* mobi_get_locale_string([NativeTypeName("const uint32_t")] uint locale);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("size_t")]
    public static partial nuint mobi_get_locale_number([NativeTypeName("const char *")] sbyte* locale_string);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("uint32_t")]
    public static partial uint mobi_get_orth_entry_offset([NativeTypeName("const MOBIIndexEntry *")] MOBIIndexEntry* entry);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("uint32_t")]
    public static partial uint mobi_get_orth_entry_length([NativeTypeName("const MOBIIndexEntry *")] MOBIIndexEntry* entry);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_remove_hybrid_part(MOBIData* m, [NativeTypeName("const _Bool")] [MarshalAs(UnmanagedType.U1)] bool remove_kf8);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: MarshalAs(UnmanagedType.U1)]
    public static partial bool mobi_exists_mobiheader([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: MarshalAs(UnmanagedType.U1)]
    public static partial bool mobi_exists_fdst([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: MarshalAs(UnmanagedType.U1)]
    public static partial bool mobi_exists_skel_indx([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: MarshalAs(UnmanagedType.U1)]
    public static partial bool mobi_exists_frag_indx([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: MarshalAs(UnmanagedType.U1)]
    public static partial bool mobi_exists_guide_indx([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: MarshalAs(UnmanagedType.U1)]
    public static partial bool mobi_exists_ncx([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: MarshalAs(UnmanagedType.U1)]
    public static partial bool mobi_exists_orth([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: MarshalAs(UnmanagedType.U1)]
    public static partial bool mobi_exists_infl([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: MarshalAs(UnmanagedType.U1)]
    public static partial bool mobi_is_hybrid([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: MarshalAs(UnmanagedType.U1)]
    public static partial bool mobi_is_encrypted([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: MarshalAs(UnmanagedType.U1)]
    public static partial bool mobi_is_mobipocket([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: MarshalAs(UnmanagedType.U1)]
    public static partial bool mobi_is_dictionary([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: MarshalAs(UnmanagedType.U1)]
    public static partial bool mobi_is_kf8([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: MarshalAs(UnmanagedType.U1)]
    public static partial bool mobi_is_replica([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: MarshalAs(UnmanagedType.U1)]
    public static partial bool mobi_is_rawml_kf8([NativeTypeName("const MOBIRawml *")] MOBIRawml* rawml);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBIRawml* mobi_init_rawml([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial void mobi_free_rawml(MOBIRawml* rawml);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("char *")]
    public static partial sbyte* mobi_meta_get_title([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("char *")]
    public static partial sbyte* mobi_meta_get_author([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("char *")]
    public static partial sbyte* mobi_meta_get_publisher([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("char *")]
    public static partial sbyte* mobi_meta_get_imprint([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("char *")]
    public static partial sbyte* mobi_meta_get_description([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("char *")]
    public static partial sbyte* mobi_meta_get_isbn([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("char *")]
    public static partial sbyte* mobi_meta_get_subject([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("char *")]
    public static partial sbyte* mobi_meta_get_publishdate([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("char *")]
    public static partial sbyte* mobi_meta_get_review([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("char *")]
    public static partial sbyte* mobi_meta_get_contributor([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("char *")]
    public static partial sbyte* mobi_meta_get_copyright([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("char *")]
    public static partial sbyte* mobi_meta_get_asin([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    [return: NativeTypeName("char *")]
    public static partial sbyte* mobi_meta_get_language([NativeTypeName("const MOBIData *")] MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_set_title(MOBIData* m, [NativeTypeName("const char *")] sbyte* title);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_add_title(MOBIData* m, [NativeTypeName("const char *")] sbyte* title);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_delete_title(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_set_author(MOBIData* m, [NativeTypeName("const char *")] sbyte* author);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_add_author(MOBIData* m, [NativeTypeName("const char *")] sbyte* author);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_delete_author(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_set_publisher(MOBIData* m, [NativeTypeName("const char *")] sbyte* publisher);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_add_publisher(MOBIData* m, [NativeTypeName("const char *")] sbyte* publisher);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_delete_publisher(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_set_imprint(MOBIData* m, [NativeTypeName("const char *")] sbyte* imprint);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_add_imprint(MOBIData* m, [NativeTypeName("const char *")] sbyte* imprint);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_delete_imprint(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_set_description(MOBIData* m, [NativeTypeName("const char *")] sbyte* description);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_add_description(MOBIData* m, [NativeTypeName("const char *")] sbyte* description);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_delete_description(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_set_isbn(MOBIData* m, [NativeTypeName("const char *")] sbyte* isbn);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_add_isbn(MOBIData* m, [NativeTypeName("const char *")] sbyte* isbn);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_delete_isbn(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_set_subject(MOBIData* m, [NativeTypeName("const char *")] sbyte* subject);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_add_subject(MOBIData* m, [NativeTypeName("const char *")] sbyte* subject);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_delete_subject(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_set_publishdate(MOBIData* m, [NativeTypeName("const char *")] sbyte* publishdate);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_add_publishdate(MOBIData* m, [NativeTypeName("const char *")] sbyte* publishdate);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_delete_publishdate(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_set_review(MOBIData* m, [NativeTypeName("const char *")] sbyte* review);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_add_review(MOBIData* m, [NativeTypeName("const char *")] sbyte* review);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_delete_review(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_set_contributor(MOBIData* m, [NativeTypeName("const char *")] sbyte* contributor);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_add_contributor(MOBIData* m, [NativeTypeName("const char *")] sbyte* contributor);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_delete_contributor(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_set_copyright(MOBIData* m, [NativeTypeName("const char *")] sbyte* copyright);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_add_copyright(MOBIData* m, [NativeTypeName("const char *")] sbyte* copyright);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_delete_copyright(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_set_asin(MOBIData* m, [NativeTypeName("const char *")] sbyte* asin);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_add_asin(MOBIData* m, [NativeTypeName("const char *")] sbyte* asin);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_delete_asin(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_set_language(MOBIData* m, [NativeTypeName("const char *")] sbyte* language);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_add_language(MOBIData* m, [NativeTypeName("const char *")] sbyte* language);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_meta_delete_language(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_drm_setkey(MOBIData* m, [NativeTypeName("const char *")] sbyte* pid);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_drm_setkey_serial(MOBIData* m, [NativeTypeName("const char *")] sbyte* serial);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_drm_addvoucher(MOBIData* m, [NativeTypeName("const char *")] sbyte* serial, [NativeTypeName("const time_t")] nint valid_from, [NativeTypeName("const time_t")] nint valid_to, [NativeTypeName("const MOBIExthTag *")] MOBIExthTag* tamperkeys, [NativeTypeName("const size_t")] nuint tamperkeys_count);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_drm_delkey(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_drm_decrypt(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_drm_encrypt(MOBIData* m);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_load_buffer(MOBIData* m, [NativeTypeName("const unsigned char *")] byte* data, [NativeTypeName("const size_t")] nuint len);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial MOBI_RET mobi_write_buffer(MOBIData* m, [NativeTypeName("unsigned char **")] byte** out_data, [NativeTypeName("size_t *")] nuint* out_len);

    [LibraryImport("mobi")]
    [UnmanagedCallConv(CallConvs = [typeof(CallConvCdecl)])]
    public static partial void mobi_free_buffer(void* ptr);

    [NativeTypeName("#define MOBI_NOTSET UINT32_MAX")]
    public const uint MOBI_NOTSET = (4294967295U);

    [NativeTypeName("#define MOBI_ENCRYPTION_NONE 0")]
    public const int MOBI_ENCRYPTION_NONE = 0;

    [NativeTypeName("#define MOBI_ENCRYPTION_V1 1")]
    public const int MOBI_ENCRYPTION_V1 = 1;

    [NativeTypeName("#define MOBI_ENCRYPTION_V2 2")]
    public const int MOBI_ENCRYPTION_V2 = 2;

    [NativeTypeName("#define MOBI_COMPRESSION_NONE 1")]
    public const int MOBI_COMPRESSION_NONE = 1;

    [NativeTypeName("#define MOBI_COMPRESSION_PALMDOC 2")]
    public const int MOBI_COMPRESSION_PALMDOC = 2;

    [NativeTypeName("#define MOBI_COMPRESSION_HUFFCDIC 17480")]
    public const int MOBI_COMPRESSION_HUFFCDIC = 17480;
}
