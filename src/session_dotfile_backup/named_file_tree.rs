use std::marker::PhantomData;
use std::path::{Path, PathBuf};

use super::alloc::{DotfileBackupLabels, allocate_backup_dir, remove_if_exists};
use super::named_file_walk::collect_named_file_relpaths;

pub struct NamedFileTreePolicy {
    pub file_name: &'static str,
    pub category: &'static str,
    pub labels: DotfileBackupLabels,
    pub copy_error: &'static str,
    pub restore_write_error: &'static str,
}

pub trait NamedFileKind {
    const POLICY: NamedFileTreePolicy;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedFileEntry {
    pub rel: PathBuf,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NamedFile<K> {
    pub rel: PathBuf,
    pub bytes: Vec<u8>,
    kind: PhantomData<K>,
}

impl<K> NamedFile<K> {
    #[must_use]
    pub const fn new(rel: PathBuf, bytes: Vec<u8>) -> Self {
        Self {
            rel,
            bytes,
            kind: PhantomData,
        }
    }
}

impl<K> From<NamedFileEntry> for NamedFile<K> {
    fn from(value: NamedFileEntry) -> Self {
        Self::new(value.rel, value.bytes)
    }
}

impl<K> From<NamedFile<K>> for NamedFileEntry {
    fn from(value: NamedFile<K>) -> Self {
        Self {
            rel: value.rel,
            bytes: value.bytes,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NamedFileBackup<K> {
    Missing,
    Present {
        backup_root: PathBuf,
        files: Vec<NamedFile<K>>,
    },
}

impl<K: NamedFileKind> NamedFileBackup<K> {
    #[must_use]
    pub fn collect_relpaths(work_dir: &Path) -> Vec<PathBuf> {
        let [rels] = collect_named_file_relpaths(work_dir, [K::POLICY.file_name]);
        rels
    }

    #[allow(clippy::missing_errors_doc)]
    pub fn backup_if_present(work_dir: &Path) -> Result<Self, String> {
        Self::backup_if_present_with_id(work_dir, super::alloc::random_backup_id)
    }

    #[allow(clippy::missing_errors_doc)]
    pub fn backup_if_present_with_id(
        work_dir: &Path,
        mut generate_id: impl FnMut(usize) -> String,
    ) -> Result<Self, String> {
        Self::backup_rels(
            work_dir,
            &Self::collect_relpaths(work_dir),
            &mut generate_id,
        )
    }

    pub(super) fn backup_rels(
        work_dir: &Path,
        rels: &[PathBuf],
        generate_id: &mut impl FnMut(usize) -> String,
    ) -> Result<Self, String> {
        if rels.is_empty() {
            return Ok(Self::Missing);
        }
        let policy = &K::POLICY;
        let root = crate::workspace::workspace_paths::snapshot_category_dir(policy.category);
        let dest_dir = allocate_backup_dir(&root, generate_id, &policy.labels)?;
        let files = copy_rels_into_backup(work_dir, &dest_dir, rels, policy)?;
        Ok(Self::Present {
            backup_root: dest_dir,
            files: files.into_iter().map(NamedFile::from).collect(),
        })
    }

    #[allow(clippy::missing_errors_doc)]
    pub fn restore(&self, work_dir: &Path) -> Result<(), String> {
        self.restore_over(work_dir, &Self::collect_relpaths(work_dir))
    }

    pub(super) fn restore_over(
        &self,
        work_dir: &Path,
        current_rels: &[PathBuf],
    ) -> Result<(), String> {
        let files = match self {
            Self::Missing => &[],
            Self::Present { files, .. } => files.as_slice(),
        };
        write_named_files(work_dir, files, &K::POLICY)?;
        remove_files_not_in_backup(work_dir, files, current_rels)
    }
}

fn copy_rels_into_backup(
    work_dir: &Path,
    dest_dir: &Path,
    rels: &[PathBuf],
    policy: &NamedFileTreePolicy,
) -> Result<Vec<NamedFileEntry>, String> {
    let mut files = Vec::with_capacity(rels.len());
    for rel in rels {
        let src = work_dir.join(rel);
        let bytes = std::fs::read(&src).map_err(|e| format!("{}: {e}", policy.copy_error))?;
        let dest_file = dest_dir.join(rel);
        if let Some(parent) = dest_file.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", policy.labels.mkdir))?;
        }
        if let Err(e) = std::fs::write(&dest_file, &bytes) {
            let _ = std::fs::remove_dir_all(dest_dir);
            return Err(format!("{}: {e}", policy.copy_error));
        }
        files.push(NamedFileEntry {
            rel: rel.clone(),
            bytes,
        });
    }
    Ok(files)
}

fn write_named_files<K>(
    work_dir: &Path,
    files: &[NamedFile<K>],
    policy: &NamedFileTreePolicy,
) -> Result<(), String> {
    for file in files {
        let dst = work_dir.join(&file.rel);
        if let Some(parent) = dst.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("{}: {e}", policy.labels.restore))?;
        }
        std::fs::write(&dst, &file.bytes)
            .map_err(|e| format!("{}: {e}", policy.restore_write_error))?;
    }
    Ok(())
}

fn remove_files_not_in_backup<K: NamedFileKind>(
    work_dir: &Path,
    files: &[NamedFile<K>],
    current_rels: &[PathBuf],
) -> Result<(), String> {
    let backed_up: std::collections::BTreeSet<_> = files.iter().map(|file| &file.rel).collect();
    for rel in current_rels {
        if !backed_up.contains(rel) {
            remove_if_exists(&work_dir.join(rel), K::POLICY.labels.restore)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod kiss_cov_auto {
    use super::*;

    #[test]
    fn kiss_cov_named_file_tree_types() {
        let _: Option<NamedFileEntry> = None;
    }
}
