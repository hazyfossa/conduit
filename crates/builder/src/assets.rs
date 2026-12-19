//! Reading a project's assets out of the filesystem, either a folder or a
//! `.zip` archive holding it.

use std::convert::Infallible;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use camino::{Utf8Path, Utf8PathBuf};
use conduit_common::blob::{Directory, File};
use eyre::{Context, OptionExt, Result, bail, ensure};
use fs_err as fs;
use zip::ZipArchive;

use crate::dsl::Setting;

#[derive(Clone, Debug)]
pub enum AssetSource {
    Folder(PathBuf),
    Zip(PathBuf),
}

impl AssetSource {
    pub fn path(&self) -> &Path {
        match self {
            Self::Folder(path) | Self::Zip(path) => path,
        }
    }
}

impl FromStr for AssetSource {
    type Err = Infallible;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Ok(if let Some(path) = text.strip_prefix("zip:") {
            Self::Zip(path.into())
        } else {
            Self::Folder(text.strip_prefix("folder:").unwrap_or(text).into())
        })
    }
}

impl Setting for AssetSource {
    type Source = &'static str;

    fn from_source(source: Self::Source) -> Self {
        source.parse().unwrap()
    }

    fn shown(&self) -> String {
        let kind = match self {
            Self::Folder(_) => "folder",
            Self::Zip(_) => "zip archive",
        };
        format!("{} ({kind})", self.path().display())
    }
}

pub fn encode_assets(source: &AssetSource) -> Result<Directory> {
    match source {
        AssetSource::Folder(path) => {
            let path = Utf8Path::from_path(path).ok_or_eyre("Only UTF-8 paths are supported")?;
            encode_dir(path)
        }
        AssetSource::Zip(path) => encode_zip(path),
    }
}

fn encode_dir(root: &Utf8Path) -> Result<Directory> {
    let mut entries = Vec::new();
    let mut stack = vec![root.to_path_buf()];

    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir)? {
            let entry = entry?;
            let ty = entry.file_type()?;
            let path = Utf8PathBuf::try_from(entry.path()).context("Non-UTF8 path")?;

            if ty.is_dir() {
                stack.push(path);
            } else if ty.is_file() {
                let entry = encode_file(root, path)?;
                entries.push(entry);
            }
        }
    }

    Ok(Directory::new(entries))
}

fn encode_file(root: &Utf8Path, path: Utf8PathBuf) -> Result<File> {
    let mime_type = mime_guess2::from_path(&path).first().map(|m| m.to_string());

    let data = fs::read(&path)?;

    let rel = path
        .strip_prefix(root)
        .context("walk escaped from directory root")?;

    let path = rel.to_string().replace('\\', "/");

    Ok(File::new(path, mime_type, data))
}

fn encode_zip(path: &std::path::Path) -> Result<Directory> {
    let mut archive =
        ZipArchive::new(fs::File::open(path)?).context("Failed to read the archive")?;

    // The names are read apart from the contents: a shared root is only known
    // once every entry has been named, and stripping it has to happen before the
    // mime type of an entry is guessed from its name.
    let mut entries = Vec::new();
    for index in 0..archive.len() {
        let file = archive
            .by_index(index)
            .context("Failed to read an archive entry")?;

        // Neither carries content an application can be served from, and a
        // directory walk hands neither of them to the encoder.
        if file.is_dir() || file.is_symlink() {
            continue;
        }

        entries.push((index, entry_key(&file.name()?)?));
    }

    let mut names = entries
        .iter()
        .map(|(_, name)| name.as_str())
        .collect::<Vec<_>>();
    names.sort_unstable();
    if let Some(duplicate) = names.windows(2).find(|pair| pair[0] == pair[1]) {
        bail!("The archive holds {} twice", duplicate[0]);
    }

    let root = shared_root(entries.iter().map(|(_, name)| name.as_str()));

    let mut files = Vec::with_capacity(entries.len());
    for (index, name) in &entries {
        let path = match root {
            Some(root) => name[root.len() + 1..].to_string(),
            None => name.to_string(),
        };

        let mut file = archive
            .by_index(*index)
            .context("Failed to read an archive entry")?;

        // The size an entry declares is attacker supplied, so it only ever hints
        // at a capacity, and never becomes one unbounded.
        let hint = usize::try_from(file.size()).unwrap_or(0).min(1 << 20);
        let mut data = Vec::with_capacity(hint);
        file.read_to_end(&mut data)?;

        let mime_type = mime_guess2::from_path(&path).first().map(|m| m.to_string());

        files.push(File::new(path, mime_type, data));
    }

    Ok(Directory::new(files))
}

// The path an entry is served under, relative to the root of the archive.
fn entry_key(name: &str) -> Result<String> {
    let mut segments = Vec::new();
    for segment in name.split(['/', '\\']) {
        match segment {
            "" | "." => continue,
            ".." => bail!("The archive entry {name} escapes the archive root"),
            _ if segment.contains(':') => bail!("The archive entry {name} is not relative"),
            _ if segment.contains('\0') => bail!("The archive entry {name} has a nul byte"),
            _ => segments.push(segment),
        }
    }

    ensure!(!segments.is_empty(), "The archive has a nameless entry");

    Ok(segments.join("/"))
}

fn shared_root<'a>(names: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let mut root = None;
    for name in names {
        // An entry at the top level means the entries are already url shaped.
        let Some((head, _)) = name.split_once('/') else {
            return None;
        };

        if root.is_some_and(|known| known != head) {
            return None;
        }

        root = Some(head);
    }

    root
}
