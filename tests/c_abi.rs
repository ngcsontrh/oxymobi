use std::ffi::{CStr, CString, c_char, c_void};
use std::mem::size_of;
use std::ptr;

use mobi::ExthTag;
use mobi::memory::{
    MOBI_SUCCESS, MOBIData, MOBIExthHeader, MOBIExthMeta, MOBIFdst, MOBIFileMeta, MOBIIndexEntry,
    MOBIIndexTag, MOBIIndx, MOBIMobiHeader, MOBIPart, MOBIPdbHeader, MOBIPdbRecord, MOBIRawml,
    MOBIRecord0Header, T_HTML, free, mobi_free, mobi_free_rawml, mobi_init, mobi_init_rawml,
};
use mobi::mobi::{
    mobi_add_exthrecord, mobi_delete_exthrecord_by_tag, mobi_drm_addvoucher, mobi_drm_decrypt,
    mobi_drm_encrypt, mobi_drm_setkey_serial, mobi_exists_mobiheader, mobi_free_buffer,
    mobi_get_exthtagmeta_by_tag, mobi_get_filemeta_by_type, mobi_get_fileversion,
    mobi_get_first_resource_record, mobi_get_fullname, mobi_get_locale_number,
    mobi_get_locale_string, mobi_is_encrypted, mobi_is_hybrid, mobi_load_buffer,
    mobi_load_filename, mobi_meta_add_subject, mobi_meta_delete_subject, mobi_meta_get_author,
    mobi_meta_get_subject, mobi_meta_get_title, mobi_meta_set_title, mobi_next_exthrecord_by_tag,
    mobi_parse_rawml, mobi_version, mobi_write_buffer, mobi_write_file,
};

unsafe extern "C" {
    fn fopen(path: *const c_char, mode: *const c_char) -> *mut mobi::memory::FILE;
    fn fclose(stream: *mut mobi::memory::FILE) -> std::ffi::c_int;
}

#[test]
#[cfg(target_pointer_width = "64")]
fn c_struct_sizes_match_mobi_h() {
    assert_eq!(size_of::<MOBIFileMeta>(), 40);
    assert_eq!(size_of::<MOBIPdbHeader>(), 88);
    assert_eq!(size_of::<MOBIPdbRecord>(), 40);
    assert_eq!(size_of::<MOBIExthHeader>(), 24);
    assert_eq!(size_of::<MOBIExthMeta>(), 16);
    assert_eq!(size_of::<MOBIRecord0Header>(), 16);
    assert_eq!(size_of::<MOBIMobiHeader>(), 496);
    assert_eq!(size_of::<MOBIData>(), 72);
    assert_eq!(size_of::<MOBIFdst>(), 24);
    assert_eq!(size_of::<MOBIIndexTag>(), 24);
    assert_eq!(size_of::<MOBIIndexEntry>(), 24);
    assert_eq!(size_of::<MOBIIndx>(), 88);
    assert_eq!(size_of::<MOBIPart>(), 40);
    assert_eq!(size_of::<MOBIRawml>(), 88);
}

#[test]
fn c_abi_end_to_end_roundtrip() {
    unsafe {
        let ver = CStr::from_ptr(mobi_version()).to_str().unwrap();
        assert_eq!(ver, env!("CARGO_PKG_VERSION"));

        let fm = mobi_get_filemeta_by_type(T_HTML);
        assert_eq!(fm.r#type, T_HTML);
        assert_eq!(
            CStr::from_ptr(fm.extension.as_ptr()).to_str().unwrap(),
            "html"
        );

        let tag_meta = mobi_get_exthtagmeta_by_tag(ExthTag::Title as u32);
        assert_eq!(tag_meta.tag, ExthTag::Title as u32);
        assert!(!tag_meta.name.is_null());

        let unknown_meta = mobi_get_exthtagmeta_by_tag(99999);
        assert_eq!(unknown_meta.tag, 0);
        assert!(unknown_meta.name.is_null());

        let loc_en = CString::new("en-us").unwrap();
        let loc_num = mobi_get_locale_number(loc_en.as_ptr());
        assert!(loc_num > 0);
        let loc_str = mobi_get_locale_string(loc_num as u32);
        assert!(!loc_str.is_null());

        let base_dir = std::env::var_os("LIBMOBI_TESTS_DIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests"));
        let sample = base_dir.join("samples/sample-unicode-huffdic.mobi");
        if !sample.is_file() {
            eprintln!(
                "Skipping c_abi sample checks: corpus not found at {}",
                sample.display()
            );
            return;
        }

        let m = mobi_init();
        assert!(!m.is_null());
        let path_c = CString::new(sample.to_str().unwrap()).unwrap();
        assert_eq!(mobi_load_filename(m, path_c.as_ptr()), MOBI_SUCCESS);

        assert!(mobi_exists_mobiheader(m));
        assert!(mobi_is_hybrid(m));
        assert!(!mobi_is_encrypted(m));
        assert_eq!(mobi_get_fileversion(m), 8);
        assert_eq!(mobi_get_fileversion((*m).next), 6);
        assert!(mobi_get_first_resource_record(m) > 0);

        let mut fullname_buf = [0 as c_char; 256];
        assert_eq!(
            mobi_get_fullname(m, fullname_buf.as_mut_ptr(), fullname_buf.len()),
            MOBI_SUCCESS
        );
        let title_ptr = mobi_meta_get_title(m);
        assert!(!title_ptr.is_null());
        free(title_ptr as *mut c_void);

        let author_ptr = mobi_meta_get_author(m);
        assert!(!author_ptr.is_null());
        free(author_ptr as *mut c_void);

        // parse_rawml through C API
        let rawml = mobi_init_rawml(m);
        assert!(!rawml.is_null());
        assert_eq!(mobi_parse_rawml(rawml, m), MOBI_SUCCESS);
        assert!(!(*rawml).markup.is_null());
        assert!(!(*rawml).resources.is_null());
        mobi_free_rawml(rawml);

        // Metadata mutation through C API
        let new_title = CString::new("C ABI Title").unwrap();
        let subj = CString::new("Testing").unwrap();
        assert_eq!(mobi_meta_set_title(m, new_title.as_ptr()), MOBI_SUCCESS);
        assert_eq!(mobi_meta_add_subject(m, subj.as_ptr()), MOBI_SUCCESS);
        let subj_ptr = mobi_meta_get_subject(m);
        assert!(!subj_ptr.is_null());
        assert!(
            CStr::from_ptr(subj_ptr)
                .to_str()
                .unwrap()
                .contains("Testing")
        );
        free(subj_ptr as *mut c_void);
        assert_eq!(mobi_meta_delete_subject(m), MOBI_SUCCESS);

        // Arbitrary numeric EXTH add / iterate / delete
        let custom_val = b"hello";
        assert_eq!(
            mobi_add_exthrecord(
                m,
                999,
                custom_val.len() as u32,
                custom_val.as_ptr() as *const c_void
            ),
            MOBI_SUCCESS
        );
        let mut start: *mut MOBIExthHeader = ptr::null_mut();
        let found = mobi_next_exthrecord_by_tag(m, 999, &mut start);
        assert!(!found.is_null());
        assert_eq!((*found).tag, 999);
        assert_eq!((*found).size, 5);
        assert_eq!(mobi_delete_exthrecord_by_tag(m, 999), MOBI_SUCCESS);

        // DRM encrypt / write / reload / decrypt round-trip (non-hybrid file)
        let m_plain = mobi_init();
        let plain_sample = base_dir.join("samples/sample-cp1252.mobi");
        let plain_c = CString::new(plain_sample.to_str().unwrap()).unwrap();
        assert_eq!(mobi_load_filename(m_plain, plain_c.as_ptr()), MOBI_SUCCESS);
        let serial = CString::new("B001XXXXXXXXXXXX").unwrap();
        assert_eq!(
            mobi_drm_addvoucher(m_plain, serial.as_ptr(), -1, -1, ptr::null(), 0),
            MOBI_SUCCESS
        );
        assert_eq!(mobi_drm_encrypt(m_plain), MOBI_SUCCESS);
        assert!(mobi_is_encrypted(m_plain));

        let tmp_path =
            std::env::temp_dir().join(format!("oxymobi_cabi_{}.mobi", std::process::id()));
        let tmp_c = CString::new(tmp_path.to_str().unwrap()).unwrap();
        let wb = CString::new("wb").unwrap();
        let fp = fopen(tmp_c.as_ptr(), wb.as_ptr());
        assert!(!fp.is_null());
        assert_eq!(mobi_write_file(fp, m_plain), MOBI_SUCCESS);
        fclose(fp);
        mobi_free(m_plain);

        let m_dec = mobi_init();
        assert_eq!(mobi_load_filename(m_dec, tmp_c.as_ptr()), MOBI_SUCCESS);
        assert!(mobi_is_encrypted(m_dec));
        let _ = mobi_drm_setkey_serial(m_dec, serial.as_ptr());
        assert_eq!(mobi_drm_decrypt(m_dec), MOBI_SUCCESS);
        assert!(!mobi_is_encrypted(m_dec));
        mobi_free(m_dec);
        let _ = std::fs::remove_file(&tmp_path);

        // In-memory FFI buffer extensions round-trip (no FILE* or libc::free needed)
        let raw_bytes = std::fs::read(&plain_sample).unwrap();
        let m_buf = mobi_init();
        assert_eq!(
            mobi_load_buffer(m_buf, raw_bytes.as_ptr(), raw_bytes.len()),
            MOBI_SUCCESS
        );
        let t_ptr = mobi_meta_get_title(m_buf);
        assert!(!t_ptr.is_null());
        let expected_title = CStr::from_ptr(t_ptr).to_str().unwrap().to_owned();
        mobi_free_buffer(t_ptr as *mut c_void);

        let mut out_ptr: *mut u8 = ptr::null_mut();
        let mut out_len: usize = 0;
        assert_eq!(
            mobi_write_buffer(m_buf, &mut out_ptr, &mut out_len),
            MOBI_SUCCESS
        );
        assert!(!out_ptr.is_null());
        assert!(out_len > 0);
        mobi_free(m_buf);

        let m_buf2 = mobi_init();
        assert_eq!(mobi_load_buffer(m_buf2, out_ptr, out_len), MOBI_SUCCESS);
        let t_ptr2 = mobi_meta_get_title(m_buf2);
        assert!(!t_ptr2.is_null());
        assert_eq!(CStr::from_ptr(t_ptr2).to_str().unwrap(), expected_title);
        mobi_free_buffer(t_ptr2 as *mut c_void);
        mobi_free_buffer(out_ptr as *mut c_void);
        mobi_free(m_buf2);

        mobi_free(m);
    }
}
