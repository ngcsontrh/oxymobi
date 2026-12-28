//! Metadata manipulation helpers ported from libmobi `meta.c`.

use crate::error::Result;
use crate::types::{ExthTag, MOBI_TITLE_SIZEMAX, MobiData};
use crate::util::get_locale_number;

impl MobiData {
    fn meta_get_exthstring(&self, tag: ExthTag) -> Option<String> {
        let mut parts: Vec<String> = Vec::new();
        for rec in self.eh.iter().filter(|e| e.tag == tag as u32) {
            if let Some(s) = self.decode_exthstring(&rec.data) {
                parts.push(s);
            }
        }
        if parts.is_empty() {
            None
        } else {
            Some(parts.join("; "))
        }
    }

    pub fn meta_get_title(&self) -> Option<String> {
        if let Some(title) = self.meta_get_exthstring(ExthTag::UpdatedTitle) {
            return Some(title);
        }
        if let Some(fullname) = self.get_fullname(MOBI_TITLE_SIZEMAX) {
            return Some(fullname);
        }
        self.ph.as_ref().map(|p| p.name.clone())
    }

    pub fn meta_add_title(&mut self, title: &str) -> Result<()> {
        self.add_exthrecord(ExthTag::UpdatedTitle, title.as_bytes())
    }

    pub fn meta_delete_title(&mut self) -> Result<()> {
        if let Some(mh) = self.mh.as_mut() {
            mh.full_name = Some(String::new());
            mh.full_name_raw = Some(Vec::new());
        }
        if let Some(next) = self.next.as_mut()
            && let Some(mh) = next.mh.as_mut()
        {
            mh.full_name = Some(String::new());
            mh.full_name_raw = Some(Vec::new());
        }
        self.delete_exthrecord_by_tag(ExthTag::UpdatedTitle);
        Ok(())
    }

    pub fn meta_set_title(&mut self, title: &str) -> Result<()> {
        self.set_fullname(title)?;
        self.set_pdbname(title)?;
        self.delete_exthrecord_by_tag(ExthTag::UpdatedTitle);
        self.meta_add_title(title)
    }

    pub fn meta_get_author(&self) -> Option<String> {
        self.meta_get_exthstring(ExthTag::Author)
    }
    pub fn meta_add_author(&mut self, val: &str) -> Result<()> {
        self.add_exthrecord(ExthTag::Author, val.as_bytes())
    }
    pub fn meta_delete_author(&mut self) {
        self.delete_exthrecord_by_tag(ExthTag::Author);
    }
    pub fn meta_set_author(&mut self, val: &str) -> Result<()> {
        self.meta_delete_author();
        self.meta_add_author(val)
    }

    pub fn meta_get_subject(&self) -> Option<String> {
        self.meta_get_exthstring(ExthTag::Subject)
    }
    pub fn meta_add_subject(&mut self, val: &str) -> Result<()> {
        self.add_exthrecord(ExthTag::Subject, val.as_bytes())
    }
    pub fn meta_delete_subject(&mut self) {
        self.delete_exthrecord_by_tag(ExthTag::Subject);
    }
    pub fn meta_set_subject(&mut self, val: &str) -> Result<()> {
        self.meta_delete_subject();
        self.meta_add_subject(val)
    }

    pub fn meta_get_publisher(&self) -> Option<String> {
        self.meta_get_exthstring(ExthTag::Publisher)
    }
    pub fn meta_add_publisher(&mut self, val: &str) -> Result<()> {
        self.add_exthrecord(ExthTag::Publisher, val.as_bytes())
    }
    pub fn meta_delete_publisher(&mut self) {
        self.delete_exthrecord_by_tag(ExthTag::Publisher);
    }
    pub fn meta_set_publisher(&mut self, val: &str) -> Result<()> {
        self.meta_delete_publisher();
        self.meta_add_publisher(val)
    }

    pub fn meta_get_publishdate(&self) -> Option<String> {
        self.meta_get_exthstring(ExthTag::PublishingDate)
    }
    pub fn meta_add_publishdate(&mut self, val: &str) -> Result<()> {
        self.add_exthrecord(ExthTag::PublishingDate, val.as_bytes())
    }
    pub fn meta_delete_publishdate(&mut self) {
        self.delete_exthrecord_by_tag(ExthTag::PublishingDate);
    }
    pub fn meta_set_publishdate(&mut self, val: &str) -> Result<()> {
        self.meta_delete_publishdate();
        self.meta_add_publishdate(val)
    }

    pub fn meta_get_description(&self) -> Option<String> {
        self.meta_get_exthstring(ExthTag::Description)
    }
    pub fn meta_add_description(&mut self, val: &str) -> Result<()> {
        self.add_exthrecord(ExthTag::Description, val.as_bytes())
    }
    pub fn meta_delete_description(&mut self) {
        self.delete_exthrecord_by_tag(ExthTag::Description);
    }
    pub fn meta_set_description(&mut self, val: &str) -> Result<()> {
        self.meta_delete_description();
        self.meta_add_description(val)
    }

    pub fn meta_get_imprint(&self) -> Option<String> {
        self.meta_get_exthstring(ExthTag::Imprint)
    }
    pub fn meta_add_imprint(&mut self, val: &str) -> Result<()> {
        self.add_exthrecord(ExthTag::Imprint, val.as_bytes())
    }
    pub fn meta_delete_imprint(&mut self) {
        self.delete_exthrecord_by_tag(ExthTag::Imprint);
    }
    pub fn meta_set_imprint(&mut self, val: &str) -> Result<()> {
        self.meta_delete_imprint();
        self.meta_add_imprint(val)
    }

    pub fn meta_get_contributor(&self) -> Option<String> {
        self.meta_get_exthstring(ExthTag::Contributor)
    }
    pub fn meta_add_contributor(&mut self, val: &str) -> Result<()> {
        self.add_exthrecord(ExthTag::Contributor, val.as_bytes())
    }
    pub fn meta_delete_contributor(&mut self) {
        self.delete_exthrecord_by_tag(ExthTag::Contributor);
    }
    pub fn meta_set_contributor(&mut self, val: &str) -> Result<()> {
        self.meta_delete_contributor();
        self.meta_add_contributor(val)
    }

    pub fn meta_get_review(&self) -> Option<String> {
        self.meta_get_exthstring(ExthTag::Review)
    }
    pub fn meta_add_review(&mut self, val: &str) -> Result<()> {
        self.add_exthrecord(ExthTag::Review, val.as_bytes())
    }
    pub fn meta_delete_review(&mut self) {
        self.delete_exthrecord_by_tag(ExthTag::Review);
    }
    pub fn meta_set_review(&mut self, val: &str) -> Result<()> {
        self.meta_delete_review();
        self.meta_add_review(val)
    }

    pub fn meta_get_copyright(&self) -> Option<String> {
        self.meta_get_exthstring(ExthTag::Rights)
    }
    pub fn meta_add_copyright(&mut self, val: &str) -> Result<()> {
        self.add_exthrecord(ExthTag::Rights, val.as_bytes())
    }
    pub fn meta_delete_copyright(&mut self) {
        self.delete_exthrecord_by_tag(ExthTag::Rights);
    }
    pub fn meta_set_copyright(&mut self, val: &str) -> Result<()> {
        self.meta_delete_copyright();
        self.meta_add_copyright(val)
    }

    pub fn meta_get_isbn(&self) -> Option<String> {
        self.meta_get_exthstring(ExthTag::Isbn)
    }
    pub fn meta_add_isbn(&mut self, val: &str) -> Result<()> {
        self.add_exthrecord(ExthTag::Isbn, val.as_bytes())
    }
    pub fn meta_delete_isbn(&mut self) {
        self.delete_exthrecord_by_tag(ExthTag::Isbn);
    }
    pub fn meta_set_isbn(&mut self, val: &str) -> Result<()> {
        self.meta_delete_isbn();
        self.meta_add_isbn(val)
    }

    pub fn meta_get_asin(&self) -> Option<String> {
        self.meta_get_exthstring(ExthTag::Asin)
    }
    pub fn meta_add_asin(&mut self, val: &str) -> Result<()> {
        self.add_exthrecord(ExthTag::Asin, val.as_bytes())
    }
    pub fn meta_delete_asin(&mut self) {
        self.delete_exthrecord_by_tag(ExthTag::Asin);
    }
    pub fn meta_set_asin(&mut self, val: &str) -> Result<()> {
        self.meta_delete_asin();
        self.meta_add_asin(val)
    }

    pub fn meta_get_language(&self) -> Option<String> {
        if let Some(lang) = self.meta_get_exthstring(ExthTag::Language) {
            return Some(lang);
        }
        if let Some(locale) = self.mh.as_ref().and_then(|mh| mh.locale)
            && locale != 0
        {
            return crate::util::get_locale_string(locale).map(str::to_string);
        }
        None
    }
    pub fn meta_add_language(&mut self, val: &str) -> Result<()> {
        self.add_exthrecord(ExthTag::Language, val.as_bytes())
    }
    pub fn meta_delete_language(&mut self) {
        if let Some(mh) = self.mh.as_mut()
            && mh.locale.is_some()
        {
            mh.locale = Some(0);
        }
        if let Some(next) = self.next.as_mut()
            && let Some(mh) = next.mh.as_mut()
            && mh.locale.is_some()
        {
            mh.locale = Some(0);
        }
        self.delete_exthrecord_by_tag(ExthTag::Language);
    }
    pub fn meta_set_language(&mut self, val: &str) -> Result<()> {
        self.meta_delete_language();
        self.meta_add_language(val)?;
        let locale_num = get_locale_number(val) as u32;
        if let Some(mh) = self.mh.as_mut()
            && mh.locale.is_some()
        {
            mh.locale = Some(locale_num);
        }
        if let Some(next) = self.next.as_mut()
            && let Some(mh) = next.mh.as_mut()
            && mh.locale.is_some()
        {
            mh.locale = Some(locale_num);
        }
        Ok(())
    }
}
