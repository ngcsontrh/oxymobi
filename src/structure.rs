//! Internal data structures (trie for dictionary inflections v1) ported from libmobi `structure.c`.

use std::collections::HashMap;

/// Trie storing suffix-matched inflection strings (keys inserted in reverse byte order).
#[derive(Debug, Default)]
pub struct MobiTrie {
    children: HashMap<u8, MobiTrie>,
    values: Vec<Vec<u8>>,
}

impl MobiTrie {
    pub fn new() -> Self {
        Self::default()
    }

    /// Insert `key` in reversed byte order associated with `value`.
    pub fn insert_reversed(&mut self, key: &[u8], value: Vec<u8>) {
        if key.is_empty() {
            return;
        }
        let mut node = self;
        for &b in key.iter().rev() {
            node = node.children.entry(b).or_default();
        }
        node.values.push(value);
    }

    /// Collect all inflection strings matching suffixes of `word` (up to `max_results`).
    /// Mirrors `mobi_trie_get_inflgroups` in `index.c`.
    pub fn get_inflgroups(
        &self,
        word: &[u8],
        max_results: usize,
        max_label_len: usize,
    ) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        let mut node = self;
        let mut remaining = word.len();
        while remaining > 0 {
            let b = word[remaining - 1];
            let Some(next) = node.children.get(&b) else {
                break;
            };
            remaining -= 1;
            for suffix in &next.values {
                if out.len() >= max_results {
                    return out;
                }
                if remaining + suffix.len() > max_label_len {
                    continue;
                }
                let mut combined = Vec::with_capacity(remaining + suffix.len());
                combined.extend_from_slice(&word[..remaining]);
                combined.extend_from_slice(suffix);
                out.push(combined);
            }
            node = next;
        }
        out
    }
}
