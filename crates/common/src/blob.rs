use std::{cmp::Ordering, fmt::Debug};

use camino::{Utf8Component, Utf8Path};
use rkyv::{Archive, Serialize};

// TODO: check that encoding supports UTF8 end-to-end

#[derive(Archive, Serialize)]
pub struct File {
    path: String,
    mime_type: Option<String>,
    data: Vec<u8>,
}

impl Debug for File {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.path)
    }
}

impl File {
    pub fn new(path: String, mime_type: Option<String>, data: Vec<u8>) -> Self {
        Self {
            path,
            mime_type,
            data,
        }
    }
}

impl ArchivedFile {
    pub fn data(&self) -> &[u8] {
        &self.data
    }

    pub fn mimetype(&self) -> Option<&str> {
        self.mime_type.as_ref().map(|m| m.as_str())
    }
}

#[derive(Debug, Archive, Serialize)]
#[allow(unused, reason = "only the archived variant is used")]
pub struct Directory {
    entries: Vec<File>,
}

impl Directory {
    /// Orders the entries so that [`Self::get`] can find them again.
    pub fn new(mut entries: Vec<File>) -> Self {
        entries.sort_unstable_by(|a, b| cmp_key_path(&a.path, &b.path));

        Self { entries }
    }
}

impl ArchivedDirectory {
    pub fn get(&self, path: &str) -> Option<&ArchivedFile> {
        let entries = &self.entries;

        let idx = entries
            .binary_search_by(|e| cmp_key_path(e.path.as_str(), path))
            .ok()?;

        let file = &entries[idx];

        Some(file)
    }

    pub fn iter_all(&self) -> impl Iterator<Item = (&str, &[u8])> {
        self.entries
            .iter()
            .map(|e| (e.path.as_str(), e.data.as_slice()))
    }
}

fn cmp_key_path(key: &str, path: &str) -> Ordering {
    let path: &Utf8Path = path.into();
    let mut key_segs = key.split('/');
    for comp in path.components() {
        let seg = match comp {
            Utf8Component::Normal(s) => s,
            Utf8Component::CurDir => continue,
            _ => return Ordering::Greater,
        };
        match key_segs.next() {
            Some(k) => match k.cmp(seg) {
                Ordering::Equal => {}
                ord => return ord,
            },
            None => return Ordering::Less,
        }
    }
    if key_segs.next().is_some() {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}
