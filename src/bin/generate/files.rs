use std::path::{Component, Path, PathBuf};

use anyhow::Context;
use time::OffsetDateTime;

use blakerain_com::page::{FileType, PageMetadata};
use blakerain_com::render::RenderTarget;

#[derive(Debug, Clone)]
pub(crate) enum DirEntry {
    // An index file, named `index.md`
    Index {
        path: PathBuf,
        metadata: PageMetadata,
    },
    // A raw HTML page, named `index.html`
    Html {
        path: PathBuf,
        metadata: PageMetadata,
    },
    // A normal file
    File {
        path: PathBuf,
        metadata: PageMetadata,
    },
    // A directory, containing other entries.
    Dir {
        path: PathBuf,
        metadata: PageMetadata,
        entries: Vec<DirEntry>,
    },
}

impl DirEntry {
    /// Recursively collect the contents of the directory
    pub async fn collect<P: AsRef<Path>>(path: P) -> anyhow::Result<DirEntry> {
        let path = path.as_ref().to_path_buf();
        tracing::debug!(path = %path.display(), "collecting directory entry");

        let metadata = path
            .metadata()
            .with_context(|| format!("failed to retrieve metadata of {:?}", path))?;
        let metadata = PageMetadata::try_from(metadata)
            .with_context(|| format!("failed to process metadata of {:?}", path))?;

        if metadata.file_type == FileType::File {
            if path.file_name().is_some_and(|name| name == "index.md") {
                tracing::debug!(path = %path.display(), "found 'index.md' index file");
                Ok(DirEntry::Index { path, metadata })
            } else if path.file_name().is_some_and(|name| name == "index.html") {
                tracing::debug!(path = %path.display(), "found 'index.html' index file");
                Ok(DirEntry::Html { path, metadata })
            } else {
                tracing::debug!(path = %path.display(), "found file");
                Ok(DirEntry::File { path, metadata })
            }
        } else {
            let mut read_dir = tokio::fs::read_dir(&path)
                .await
                .with_context(|| format!("failed to read directory: {:?}", path))?;

            let mut entries = Vec::new();

            while let Some(entry) = read_dir
                .next_entry()
                .await
                .with_context(|| format!("failed to read directory entry of {:?}", path))?
            {
                let entry = Box::pin(DirEntry::collect(entry.path())).await?;
                entries.push(entry);
            }

            Ok(DirEntry::Dir {
                path,
                metadata,
                entries,
            })
        }
    }

    /// Check if this is an index file.
    pub fn is_index(&self) -> bool {
        matches!(self, Self::Index { .. })
    }

    /// Check if this is a raw HTML page.
    pub fn is_html(&self) -> bool {
        matches!(self, Self::Html { .. })
    }

    /// Check if this is a directory.
    pub fn is_dir(&self) -> bool {
        matches!(self, Self::Dir { .. })
    }

    /// Return the path to this entry.
    pub fn path(&self) -> &PathBuf {
        match self {
            Self::Index { path, .. } => path,
            Self::Html { path, .. } => path,
            Self::File { path, .. } => path,
            Self::Dir { path, .. } => path,
        }
    }

    /// Return the metadata for this entry.
    pub fn metadata(&self) -> &PageMetadata {
        match self {
            Self::Index { metadata, .. } => metadata,
            Self::Html { metadata, .. } => metadata,
            Self::File { metadata, .. } => metadata,
            Self::Dir { metadata, .. } => metadata,
        }
    }

    /// Return the path to the parsed content
    pub fn parsed_path(&self, target: RenderTarget) -> PathBuf {
        let path = self.path();
        PathBuf::from("build").join(
            path.strip_prefix("content")
                .unwrap_or(path)
                .with_extension(format!("{}.json", target.to_path_component())),
        )
    }

    /// Return the most recent last modified time
    pub fn last_modified(&self) -> OffsetDateTime {
        match self {
            Self::Index { metadata, .. } => metadata.modified,
            Self::Html { metadata, .. } => metadata.modified,
            Self::File { metadata, .. } => metadata.modified,
            Self::Dir {
                metadata, entries, ..
            } => entries
                .iter()
                .map(DirEntry::last_modified)
                .max()
                .unwrap_or(metadata.modified)
                .max(metadata.modified),
        }
    }

    pub fn find<P: AsRef<Path>>(&self, path: P) -> Option<(&DirEntry, &DirEntry)> {
        let mut parent = self;
        let mut current = self;

        for component in path.as_ref().components() {
            let Component::Normal(name) = component else {
                panic!("use of '.', '..' or root prefix");
            };

            let DirEntry::Dir { entries, .. } = current else {
                return None;
            };

            let next = entries
                .iter()
                .find(|entry| entry.path().file_name() == Some(name))?;

            parent = current;
            current = next;
        }

        Some((parent, current))
    }

    /// Iterate over this entry (including the entry itself)
    pub fn iter(&self) -> DirEntryIter<'_> {
        DirEntryIter::new(self)
    }

    /// Find the page (a Markdown `index.md` or raw HTML `index.html`) in this directory.
    pub fn get_page(&self) -> Option<&DirEntry> {
        let DirEntry::Dir { entries, .. } = self else {
            return None;
        };

        entries
            .iter()
            .find(|entry| entry.is_index() || entry.is_html())
    }
}

pub(crate) struct DirEntryIter<'a> {
    stack: Vec<&'a DirEntry>,
}

impl<'a> DirEntryIter<'a> {
    fn new(entry: &'a DirEntry) -> Self {
        Self { stack: vec![entry] }
    }
}

impl<'a> Iterator for DirEntryIter<'a> {
    type Item = &'a DirEntry;

    fn next(&mut self) -> Option<Self::Item> {
        let next = self.stack.pop()?;

        if let DirEntry::Dir { entries, .. } = next {
            for entry in entries.iter() {
                self.stack.push(entry);
            }
        }

        Some(next)
    }
}
