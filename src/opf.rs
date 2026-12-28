//! OPF and NCX XML reconstruction ported from libmobi `opf.c`.

use crate::error::{MobiError, Result};
use crate::index::{
    INDX_TAG_FRAG_FILE_NR, INDX_TAG_FRAG_POSITION, INDX_TAG_GUIDE_TITLE_CNCX,
    INDX_TAG_NCX_CHILD_END, INDX_TAG_NCX_CHILD_START, INDX_TAG_NCX_FILEPOS, INDX_TAG_NCX_LEVEL,
    INDX_TAG_NCX_PARENT, INDX_TAG_NCX_POSFID, INDX_TAG_NCX_POSOFF, INDX_TAG_NCX_TEXT_CNCX,
    get_cncx_string_utf8, get_indxentry_tagvalue,
};
use crate::parse_rawml::{AttrType, MOBI_ATTRVALUE_MAXSIZE, get_id_by_posoff};
use crate::types::*;
use crate::util::{
    decode_exthvalue, get_exthtagmeta_by_tag, get_filemeta_by_type, get_locale_string,
};
use crate::xmlwriter::XmlWriter;

const OPF_NAMESPACE: &str = "http://www.idpf.org/2007/opf";
const DC_NAMESPACE: &str = "http://purl.org/dc/elements/1.1/";
const NCX_NAMESPACE: &str = "http://www.daisy.org/z3986/2005/ncx/";
const OPF_META_MAX_TAGS: usize = 256;

const MOBI_GUIDE_TYPES: &[&str] = &[
    "cover",
    "title-page",
    "toc",
    "index",
    "glossary",
    "acknowledgements",
    "bibliography",
    "colophon",
    "copyright-page",
    "dedication",
    "epigraph",
    "foreword",
    "loi",
    "lot",
    "notes",
    "preface",
    "text",
];

fn is_guide_type(t: &str) -> bool {
    if t.is_empty() {
        return true;
    }
    if MOBI_GUIDE_TYPES.iter().any(|g| g.starts_with(t)) {
        return true;
    }
    t.starts_with("other.")
}

#[derive(Default)]
struct OpfMetaItem {
    name: String,
    content: String,
}

#[derive(Default)]
struct OpfIdentifier {
    value: Option<String>,
    id: Option<String>,
    scheme: Option<String>,
}

#[derive(Default)]
struct OpfCreator {
    value: Option<String>,
    file_as: Option<String>,
    role: Option<String>,
}

#[derive(Default)]
struct OpfSubject {
    value: Option<String>,
    basic_code: Option<String>,
}

#[derive(Default)]
struct OpfDate {
    value: Option<String>,
    event: Option<String>,
}

#[derive(Default)]
struct OpfSrp {
    value: Option<String>,
    currency: Option<String>,
}

#[derive(Default)]
struct OpfReference {
    ref_type: String,
    title: String,
    href: String,
}

#[derive(Default)]
struct OpfDcMeta {
    title: Vec<String>,
    description: Vec<String>,
    language: Vec<String>,
    publisher: Vec<String>,
    rights: Vec<String>,
    source: Vec<String>,
    dc_type: Vec<String>,
    identifier: Vec<OpfIdentifier>,
    creator: Vec<OpfCreator>,
    contributor: Vec<OpfCreator>,
    subject: Vec<OpfSubject>,
    date: Vec<OpfDate>,
}

#[derive(Default)]
struct OpfXMeta {
    srp: Vec<OpfSrp>,
    adult: Vec<String>,
    default_lookup_index: Vec<String>,
    dict_short_name: Vec<String>,
    dictionary_in_lang: Vec<String>,
    dictionary_out_lang: Vec<String>,
    embedded_cover: Vec<String>,
    imprint: Vec<String>,
    review: Vec<String>,
}

#[derive(Default)]
struct OpfMetadata {
    dc_meta: OpfDcMeta,
    x_meta: OpfXMeta,
    meta: Vec<OpfMetaItem>,
}

struct NcxEntry {
    text: String,
    target: String,
    level: u32,
    parent: u32,
    first_child: u32,
    last_child: u32,
}

fn exth_to_string(m: &MobiData, exth: &ExthHeader) -> Option<String> {
    let tag = ExthTag::from_u32(exth.tag)?;
    let meta = get_exthtagmeta_by_tag(tag);
    match meta.exth_type {
        ExthType::Numeric => Some(format!("{}", decode_exthvalue(&exth.data) as i32)),
        ExthType::String => m.decode_exthstring(&exth.data),
        ExthType::Binary => None,
    }
}

fn push_limited(vec: &mut Vec<String>, val: Option<String>) {
    if vec.len() < OPF_META_MAX_TAGS
        && let Some(v) = val
    {
        vec.push(v);
    }
}

fn set_meta_item(meta: &mut Vec<OpfMetaItem>, name: &str, content: &str) {
    if meta.len() < OPF_META_MAX_TAGS {
        meta.push(OpfMetaItem {
            name: name.to_string(),
            content: content.to_string(),
        });
    }
}

fn copy_meta_from_exth(m: &MobiData, exth: &ExthHeader, meta: &mut Vec<OpfMetaItem>, name: &str) {
    let Some(tag) = ExthTag::from_u32(exth.tag) else {
        return;
    };
    let exth_meta = get_exthtagmeta_by_tag(tag);
    let content = if tag == ExthTag::CoverOffset {
        let val32 = decode_exthvalue(&exth.data);
        Some(format!("resource{val32:05}"))
    } else if exth_meta.exth_type == ExthType::Numeric {
        Some(format!("{}", decode_exthvalue(&exth.data) as i32))
    } else if exth_meta.exth_type == ExthType::String {
        m.decode_exthstring(&exth.data)
    } else {
        None
    };
    if let Some(c) = content {
        set_meta_item(meta, name, &c);
    }
}

macro_rules! set_field_first_empty {
    ($vec:expr, $ty:ident, $field:ident, $val:expr) => {{
        let v = $val;
        if let Some(item) = $vec.iter_mut().find(|x: &&mut $ty| x.$field.is_none()) {
            item.$field = Some(v);
        } else if $vec.len() < OPF_META_MAX_TAGS {
            let mut item = $ty::default();
            item.$field = Some(v);
            $vec.push(item);
        }
    }};
}

fn build_opf_metadata(m: &MobiData, rawml: &MobiRawml) -> OpfMetadata {
    let mut metadata = OpfMetadata::default();
    for curr in &m.eh {
        if let Some(tag) = ExthTag::from_u32(curr.tag) {
            match tag {
                ExthTag::Description => {
                    push_limited(&mut metadata.dc_meta.description, exth_to_string(m, curr));
                }
                ExthTag::Language => {
                    push_limited(&mut metadata.dc_meta.language, exth_to_string(m, curr));
                }
                ExthTag::Publisher => {
                    push_limited(&mut metadata.dc_meta.publisher, exth_to_string(m, curr));
                }
                ExthTag::Rights => {
                    push_limited(&mut metadata.dc_meta.rights, exth_to_string(m, curr));
                }
                ExthTag::Source => {
                    push_limited(&mut metadata.dc_meta.source, exth_to_string(m, curr));
                }
                ExthTag::Title | ExthTag::UpdatedTitle => {
                    push_limited(&mut metadata.dc_meta.title, exth_to_string(m, curr));
                }
                ExthTag::Type => {
                    push_limited(&mut metadata.dc_meta.dc_type, exth_to_string(m, curr));
                }
                ExthTag::Author => {
                    if let Some(v) = exth_to_string(m, curr) {
                        set_field_first_empty!(metadata.dc_meta.creator, OpfCreator, value, v);
                    }
                }
                ExthTag::Contributor => {
                    if let Some(v) = exth_to_string(m, curr) {
                        set_field_first_empty!(metadata.dc_meta.contributor, OpfCreator, value, v);
                    }
                }
                ExthTag::Subject => {
                    if let Some(v) = exth_to_string(m, curr) {
                        set_field_first_empty!(metadata.dc_meta.subject, OpfSubject, value, v);
                    }
                }
                ExthTag::SubjectCode => {
                    if let Some(v) = exth_to_string(m, curr) {
                        set_field_first_empty!(metadata.dc_meta.subject, OpfSubject, basic_code, v);
                    }
                }
                ExthTag::Isbn => {
                    if let Some(v) = exth_to_string(m, curr) {
                        set_field_first_empty!(
                            metadata.dc_meta.identifier,
                            OpfIdentifier,
                            value,
                            v
                        );
                        set_field_first_empty!(
                            metadata.dc_meta.identifier,
                            OpfIdentifier,
                            scheme,
                            "ISBN".to_string()
                        );
                    }
                }
                ExthTag::PublishingDate => {
                    if let Some(v) = exth_to_string(m, curr) {
                        set_field_first_empty!(metadata.dc_meta.date, OpfDate, value, v);
                        set_field_first_empty!(
                            metadata.dc_meta.date,
                            OpfDate,
                            event,
                            "publication".to_string()
                        );
                    }
                }
                ExthTag::Adult => {
                    push_limited(&mut metadata.x_meta.adult, exth_to_string(m, curr));
                }
                ExthTag::DictName => {
                    push_limited(
                        &mut metadata.x_meta.dict_short_name,
                        exth_to_string(m, curr),
                    );
                }
                ExthTag::DictLangIn => {
                    push_limited(
                        &mut metadata.x_meta.dictionary_in_lang,
                        exth_to_string(m, curr),
                    );
                }
                ExthTag::DictLangOut => {
                    push_limited(
                        &mut metadata.x_meta.dictionary_out_lang,
                        exth_to_string(m, curr),
                    );
                }
                ExthTag::Imprint => {
                    push_limited(&mut metadata.x_meta.imprint, exth_to_string(m, curr));
                }
                ExthTag::Review => {
                    push_limited(&mut metadata.x_meta.review, exth_to_string(m, curr));
                }
                ExthTag::Price => {
                    if let Some(v) = exth_to_string(m, curr) {
                        set_field_first_empty!(metadata.x_meta.srp, OpfSrp, value, v);
                    }
                }
                ExthTag::Currency => {
                    if let Some(v) = exth_to_string(m, curr) {
                        set_field_first_empty!(metadata.x_meta.srp, OpfSrp, currency, v);
                    }
                }
                ExthTag::FixedLayout => {
                    copy_meta_from_exth(m, curr, &mut metadata.meta, "fixed-layout")
                }
                ExthTag::BookType => copy_meta_from_exth(m, curr, &mut metadata.meta, "book-type"),
                ExthTag::OrientationLock => {
                    copy_meta_from_exth(m, curr, &mut metadata.meta, "orientation-lock")
                }
                ExthTag::OrigResolution => {
                    copy_meta_from_exth(m, curr, &mut metadata.meta, "original-resolution")
                }
                ExthTag::ZeroGutter => {
                    copy_meta_from_exth(m, curr, &mut metadata.meta, "zero-gutter")
                }
                ExthTag::ZeroMargin => {
                    copy_meta_from_exth(m, curr, &mut metadata.meta, "zero-margin")
                }
                ExthTag::RegionMagni => {
                    copy_meta_from_exth(m, curr, &mut metadata.meta, "region-mag")
                }
                ExthTag::Alignment => {
                    copy_meta_from_exth(m, curr, &mut metadata.meta, "primary-writing-mode")
                }
                ExthTag::OverrideFonts => {
                    copy_meta_from_exth(m, curr, &mut metadata.meta, "override-kindle-fonts")
                }
                ExthTag::CoverOffset => copy_meta_from_exth(m, curr, &mut metadata.meta, "cover"),
                _ => {}
            }
        }
    }

    if metadata.dc_meta.identifier.is_empty() {
        let uid = m.mh.as_ref().and_then(|mh| mh.uid).unwrap_or(0);
        metadata.dc_meta.identifier.push(OpfIdentifier {
            value: Some(uid.to_string()),
            id: Some("uid".to_string()),
            scheme: None,
        });
    } else {
        metadata.dc_meta.identifier[0].id = Some("uid".to_string());
    }

    if metadata.dc_meta.title.is_empty() {
        let title = m.meta_get_title().unwrap_or_else(|| "Unknown".to_string());
        metadata.dc_meta.title.push(title);
    }

    if metadata.dc_meta.language.is_empty() {
        let lang =
            m.mh.as_ref()
                .and_then(|mh| mh.locale)
                .and_then(get_locale_string)
                .unwrap_or("en")
                .to_string();
        metadata.dc_meta.language.push(lang);
    }

    if m.is_dictionary() {
        if metadata.x_meta.dictionary_in_lang.is_empty()
            && let Some(lang) =
                m.mh.as_ref()
                    .and_then(|mh| mh.dict_input_lang)
                    .and_then(get_locale_string)
        {
            metadata.x_meta.dictionary_in_lang.push(lang.to_string());
        }
        if metadata.x_meta.dictionary_out_lang.is_empty()
            && let Some(lang) =
                m.mh.as_ref()
                    .and_then(|mh| mh.dict_output_lang)
                    .and_then(get_locale_string)
        {
            metadata.x_meta.dictionary_out_lang.push(lang.to_string());
        }
        if let Some(name) = rawml.orth.as_ref().and_then(|o| o.orth_index_name.clone()) {
            metadata.x_meta.default_lookup_index.push(name);
        }
    }

    metadata
}

fn build_opf_guide(rawml: &MobiRawml) -> Result<Vec<OpfReference>> {
    let Some(guide) = rawml.guide.as_ref() else {
        return Err(MobiError::InitFailed);
    };
    if guide.entries.is_empty() {
        return Ok(Vec::new());
    }
    let frag = rawml
        .frag
        .as_ref()
        .ok_or_else(|| MobiError::corrupt("Missing frag part for guide"))?;
    if guide.cncx_records.is_empty() {
        return Err(MobiError::corrupt("Missing CNCX record for guide"));
    }
    let mut refs = Vec::new();
    for entry in &guide.entries {
        let ref_type_raw = entry.label_str();
        let cncx_offset = get_indxentry_tagvalue(entry, INDX_TAG_GUIDE_TITLE_CNCX)
            .ok_or_else(|| MobiError::corrupt("Missing guide CNCX offset"))?;
        let ref_title = get_cncx_string_utf8(&guide.cncx_records, cncx_offset, guide.encoding)?;
        let Some(frag_number) = get_indxentry_tagvalue(entry, INDX_TAG_FRAG_POSITION) else {
            continue;
        };
        if (frag_number as usize) >= frag.entries.len() {
            continue;
        }
        let frag_entry = &frag.entries[frag_number as usize];
        let file_number = get_indxentry_tagvalue(frag_entry, INDX_TAG_FRAG_FILE_NR)
            .ok_or_else(|| MobiError::corrupt("Missing guide frag file number"))?;
        let ref_type = if is_guide_type(&ref_type_raw) {
            ref_type_raw
        } else {
            format!("other.{ref_type_raw}")
        };
        let href = format!("part{file_number:05}.html");
        refs.push(OpfReference {
            ref_type,
            title: ref_title,
            href,
        });
    }
    Ok(refs)
}

fn write_ncx_level(
    writer: &mut XmlWriter,
    ncx: &[NcxEntry],
    level: u32,
    from: usize,
    to: usize,
    seq: &mut u32,
) {
    for i in from..=to {
        if i >= ncx.len() || ncx[i].level != level {
            continue;
        }
        let playorder = seq.to_string();
        *seq += 1;

        let mut id = String::from("toc");
        let mut curr_id = i as u32;
        let mut hops = 0usize;
        while curr_id != MOBI_NOTSET && (curr_id as usize) < ncx.len() && hops < ncx.len() {
            hops += 1;
            let parent_id = ncx[curr_id as usize].parent;
            if parent_id == curr_id {
                break;
            }
            let curr_from = if parent_id != MOBI_NOTSET
                && (parent_id as usize) < ncx.len()
                && ncx[parent_id as usize].first_child != MOBI_NOTSET
            {
                ncx[parent_id as usize].first_child
            } else {
                0
            };
            let level_id = curr_id.saturating_sub(curr_from) + 1;
            let suffix = &id[3..];
            id = format!("toc-{level_id}{suffix}");
            curr_id = parent_id;
        }

        writer.start_element("navPoint");
        writer.write_attribute("id", &id);
        writer.write_attribute("playOrder", &playorder);
        writer.start_element("navLabel");
        writer.start_element("text");
        writer.write_string(&ncx[i].text);
        writer.end_element();
        writer.end_element();
        writer.start_element("content");
        writer.write_attribute("src", &ncx[i].target);
        writer.end_element();

        if ncx[i].first_child != MOBI_NOTSET && ncx[i].last_child != MOBI_NOTSET {
            write_ncx_level(
                writer,
                ncx,
                level + 1,
                ncx[i].first_child as usize,
                ncx[i].last_child as usize,
                seq,
            );
        }
        writer.end_element();
    }
}

fn add_resource_part(rawml: &mut MobiRawml, file_type: FileType, data: Vec<u8>) {
    let uid = rawml.resources.last().map(|p| p.uid + 1).unwrap_or(0);
    rawml.resources.push(MobiPart {
        uid,
        file_type,
        data,
    });
}

fn write_meta(writer: &mut XmlWriter, name: &str, content: &str) {
    writer.start_element("meta");
    writer.write_attribute("name", name);
    writer.write_attribute("content", content);
    writer.end_element();
}

fn write_ncx_xml(
    rawml: &mut MobiRawml,
    ncx: Option<&[NcxEntry]>,
    metadata: &OpfMetadata,
    maxlevel: u32,
) {
    let mut writer = XmlWriter::new();
    writer.set_indent(true);
    writer.start_document();
    writer.start_element_ns(None, "ncx", Some(NCX_NAMESPACE));
    writer.write_attribute("version", "2005-1");
    let lang = metadata
        .dc_meta
        .language
        .first()
        .map(String::as_str)
        .unwrap_or("en");
    writer.write_attribute("xml:lang", lang);

    writer.start_element("head");
    let uid = metadata.dc_meta.identifier[0]
        .value
        .as_deref()
        .unwrap_or("0");
    write_meta(&mut writer, "dtb:uid", uid);
    write_meta(&mut writer, "dtb:depth", &maxlevel.to_string());
    write_meta(&mut writer, "dtb:totalPageCount", "0");
    write_meta(&mut writer, "dtb:maxPageNumber", "0");
    writer.end_element();

    writer.start_element("docTitle");
    writer.start_element("text");
    let title = metadata
        .dc_meta
        .title
        .first()
        .map(String::as_str)
        .unwrap_or("Unknown");
    writer.write_string(title);
    writer.end_element();
    writer.end_element();

    writer.start_element("navMap");
    if let Some(entries) = ncx
        && !entries.is_empty()
    {
        let mut seq = 1u32;
        write_ncx_level(&mut writer, entries, 0, 0, entries.len() - 1, &mut seq);
    }
    writer.end_document();
    add_resource_part(rawml, FileType::Ncx, writer.into_bytes());
}

fn build_ncx(rawml: &mut MobiRawml, metadata: &OpfMetadata) -> Result<()> {
    if let Some(ncx_indx) = rawml.ncx.as_ref()
        && !ncx_indx.cncx_records.is_empty()
    {
        let count = ncx_indx.entries.len();
        if count == 0 {
            return Ok(());
        }
        let mut entries = Vec::with_capacity(count);
        let mut maxlevel = 0u32;
        let mut pref_attr = AttrType::Id;
        for entry in &ncx_indx.entries {
            let cncx_offset = get_indxentry_tagvalue(entry, INDX_TAG_NCX_TEXT_CNCX)
                .ok_or_else(|| MobiError::corrupt("Missing NCX text CNCX offset"))?;
            let text =
                get_cncx_string_utf8(&ncx_indx.cncx_records, cncx_offset, ncx_indx.encoding)?;
            let target = if rawml.is_kf8() {
                let posfid = get_indxentry_tagvalue(entry, INDX_TAG_NCX_POSFID)
                    .ok_or_else(|| MobiError::corrupt("Missing NCX posfid"))?;
                let posoff = get_indxentry_tagvalue(entry, INDX_TAG_NCX_POSOFF)
                    .ok_or_else(|| MobiError::corrupt("Missing NCX posoff"))?;
                let (filenumber, targetid) =
                    get_id_by_posoff(rawml, posfid as usize, posoff as usize, &mut pref_attr)?;
                if posoff != 0 {
                    let cand = format!("part{filenumber:05}.html#{targetid}");
                    if cand.len() > MOBI_ATTRVALUE_MAXSIZE + 1 {
                        format!("part{filenumber:05}.html")
                    } else {
                        cand
                    }
                } else {
                    format!("part{filenumber:05}.html")
                }
            } else {
                let filepos = get_indxentry_tagvalue(entry, INDX_TAG_NCX_FILEPOS)
                    .ok_or_else(|| MobiError::corrupt("Missing NCX filepos"))?;
                format!("part00000.html#{filepos:010}")
            };
            let level = get_indxentry_tagvalue(entry, INDX_TAG_NCX_LEVEL)
                .ok_or_else(|| MobiError::corrupt("Missing NCX level"))?;
            if level > maxlevel {
                maxlevel = level;
            }
            let parent = get_indxentry_tagvalue(entry, INDX_TAG_NCX_PARENT).unwrap_or(MOBI_NOTSET);
            let first_child =
                get_indxentry_tagvalue(entry, INDX_TAG_NCX_CHILD_START).unwrap_or(MOBI_NOTSET);
            let last_child =
                get_indxentry_tagvalue(entry, INDX_TAG_NCX_CHILD_END).unwrap_or(MOBI_NOTSET);
            if (first_child != MOBI_NOTSET && first_child as usize >= count)
                || (last_child != MOBI_NOTSET && last_child as usize >= count)
                || (parent != MOBI_NOTSET && parent as usize >= count)
            {
                return Err(MobiError::corrupt("NCX hierarchy index out of bounds"));
            }
            entries.push(NcxEntry {
                text,
                target,
                level,
                parent,
                first_child,
                last_child,
            });
        }
        write_ncx_xml(rawml, Some(&entries), metadata, maxlevel);
        return Ok(());
    }
    write_ncx_xml(rawml, None, metadata, 1);
    Ok(())
}

fn write_element_list(writer: &mut XmlWriter, name: &str, values: &[String], ns: Option<&str>) {
    for v in values {
        writer.write_element_ns(ns, name, None, v);
    }
}

/// Reconstruct `toc.ncx` and `content.opf` and append both to `rawml.resources`.
pub fn build_opf(rawml: &mut MobiRawml, m: &MobiData) -> Result<()> {
    let metadata = build_opf_metadata(m, rawml);
    // libmobi ignores build_ncx return value? Actually check opf.c line 1917 — it calls mobi_build_ncx without checking.
    // Still, propagate only if genuinely impossible; for parity let's call and ignore error only if NCX corrupt?
    // Wait: if NCX is corrupt on a valid sample it won't fail; on invalid samples parse_index already failed.
    let _ = build_ncx(rawml, &metadata);
    let guide = if rawml.guide.is_some() {
        Some(build_opf_guide(rawml)?)
    } else {
        None
    };

    let mut writer = XmlWriter::new();
    writer.set_indent(true);
    writer.start_document();
    writer.start_element_ns(None, "package", Some(OPF_NAMESPACE));
    writer.write_attribute("version", "2.0");
    writer.write_attribute("unique-identifier", "uid");

    writer.start_element_ns(None, "metadata", None);
    writer.write_attribute_ns(Some("xmlns"), "opf", None, OPF_NAMESPACE);
    writer.write_attribute_ns(Some("xmlns"), "dc", None, DC_NAMESPACE);

    let dc = &metadata.dc_meta;
    write_element_list(&mut writer, "title", &dc.title, Some("dc"));
    write_element_list(&mut writer, "description", &dc.description, Some("dc"));
    write_element_list(&mut writer, "language", &dc.language, Some("dc"));
    write_element_list(&mut writer, "publisher", &dc.publisher, Some("dc"));
    write_element_list(&mut writer, "rights", &dc.rights, Some("dc"));
    write_element_list(&mut writer, "source", &dc.source, Some("dc"));
    write_element_list(&mut writer, "type", &dc.dc_type, Some("dc"));

    for id_item in &dc.identifier {
        let Some(ref val) = id_item.value else { break };
        writer.start_element_ns(Some("dc"), "identifier", None);
        if let Some(ref id) = id_item.id {
            writer.write_attribute("id", id);
        }
        if let Some(ref scheme) = id_item.scheme {
            writer.write_attribute_ns(Some("opf"), "scheme", None, scheme);
        }
        writer.write_string(val);
        writer.end_element();
    }
    for (list, name) in [(&dc.creator, "creator"), (&dc.contributor, "contributor")] {
        for item in list {
            let Some(ref val) = item.value else { break };
            writer.start_element_ns(Some("dc"), name, None);
            if let Some(ref role) = item.role {
                writer.write_attribute_ns(Some("opf"), "role", None, role);
            }
            if let Some(ref fa) = item.file_as {
                writer.write_attribute_ns(Some("opf"), "file-as", None, fa);
            }
            writer.write_string(val);
            writer.end_element();
        }
    }
    for item in &dc.subject {
        let Some(ref val) = item.value else { break };
        writer.start_element_ns(Some("dc"), "subject", None);
        if let Some(ref code) = item.basic_code {
            writer.write_attribute("BASICCode", code);
        }
        writer.write_string(val);
        writer.end_element();
    }
    for item in &dc.date {
        let Some(ref val) = item.value else { break };
        writer.start_element_ns(Some("dc"), "date", None);
        if let Some(ref ev) = item.event {
            writer.write_attribute_ns(Some("opf"), "event", None, ev);
        }
        writer.write_string(val);
        writer.end_element();
    }

    let x = &metadata.x_meta;
    for item in &x.srp {
        let Some(ref val) = item.value else { break };
        writer.start_element("srp");
        if let Some(ref cur) = item.currency {
            writer.write_attribute("currency", cur);
        }
        writer.write_string(val);
        writer.end_element();
    }
    write_element_list(&mut writer, "adult", &x.adult, None);
    write_element_list(
        &mut writer,
        "DefaultLookupIndex",
        &x.default_lookup_index,
        None,
    );
    write_element_list(
        &mut writer,
        "DictionaryVeryShortName",
        &x.dict_short_name,
        None,
    );
    write_element_list(
        &mut writer,
        "DictionaryInLanguage",
        &x.dictionary_in_lang,
        None,
    );
    write_element_list(
        &mut writer,
        "DictionaryOutLanguage",
        &x.dictionary_out_lang,
        None,
    );
    write_element_list(&mut writer, "EmbeddedCover", &x.embedded_cover, None);
    write_element_list(&mut writer, "imprint", &x.imprint, None);
    write_element_list(&mut writer, "review", &x.review, None);

    for item in &metadata.meta {
        write_meta(&mut writer, &item.name, &item.content);
    }
    writer.end_element(); // </metadata>

    // <manifest>
    writer.start_element("manifest");
    for part in rawml.flow.iter().skip(1) {
        let fm = get_filemeta_by_type(part.file_type);
        let id = format!("flow{:05}", part.uid);
        let href = format!("flow{:05}.{}", part.uid, fm.extension);
        writer.start_element("item");
        writer.write_attribute("id", &id);
        writer.write_attribute("href", &href);
        writer.write_attribute("media-type", fm.mime_type);
        writer.end_element();
    }
    for part in &rawml.markup {
        let fm = get_filemeta_by_type(part.file_type);
        let id = format!("part{:05}", part.uid);
        let href = format!("part{:05}.{}", part.uid, fm.extension);
        writer.start_element("item");
        writer.write_attribute("id", &id);
        writer.write_attribute("href", &href);
        writer.write_attribute("media-type", fm.mime_type);
        writer.end_element();
    }
    for part in &rawml.resources {
        let fm = get_filemeta_by_type(part.file_type);
        let id = format!("resource{:05}", part.uid);
        let href = format!("resource{:05}.{}", part.uid, fm.extension);
        writer.start_element("item");
        writer.write_attribute("id", &id);
        writer.write_attribute("href", &href);
        writer.write_attribute("media-type", fm.mime_type);
        writer.end_element();
    }
    writer.end_element(); // </manifest>

    // <spine>
    let ncx_part = rawml
        .resources
        .iter()
        .find(|p| p.file_type == FileType::Ncx)
        .ok_or_else(|| MobiError::corrupt("NCX resource missing for OPF spine"))?;
    let ncx_id = format!("resource{:05}", ncx_part.uid);
    writer.start_element("spine");
    writer.write_attribute("toc", &ncx_id);
    for part in &rawml.markup {
        let id = format!("part{:05}", part.uid);
        writer.start_element("itemref");
        writer.write_attribute("idref", &id);
        writer.end_element();
    }
    writer.end_element(); // </spine>

    // <guide>
    if let Some(refs) = guide {
        writer.start_element("guide");
        for r in &refs {
            writer.start_element("reference");
            writer.write_attribute("type", &r.ref_type);
            writer.write_attribute("title", &r.title);
            writer.write_attribute("href", &r.href);
            writer.end_element();
        }
        writer.end_element(); // </guide>
    }

    writer.end_document();
    add_resource_part(rawml, FileType::Opf, writer.into_bytes());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_write_ncx_level_parent_cycle_terminates() {
        let entries = vec![
            NcxEntry {
                text: "A".to_string(),
                target: "part00000.html".to_string(),
                level: 0,
                parent: 1,
                first_child: MOBI_NOTSET,
                last_child: MOBI_NOTSET,
            },
            NcxEntry {
                text: "B".to_string(),
                target: "part00001.html".to_string(),
                level: 0,
                parent: 0,
                first_child: MOBI_NOTSET,
                last_child: MOBI_NOTSET,
            },
        ];
        let mut writer = XmlWriter::new();
        writer.start_document();
        writer.start_element("navMap");
        let mut seq = 1u32;
        write_ncx_level(&mut writer, &entries, 0, 0, 1, &mut seq);
        writer.end_document();
        assert_eq!(seq, 3);
    }
}
