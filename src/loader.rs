use crate::Index;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug)]
pub struct Warning {
    pub path: PathBuf,
    pub error: io::Error,
}

fn linked(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // Reparse points include directory junctions.
        meta.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    meta.is_symlink()
}

impl Index {
    pub fn load(root: &Path) -> io::Result<(Self, Vec<Warning>)> {
        let meta = fs::symlink_metadata(root)?;
        if linked(&meta) || !meta.is_dir() {
            return Err(io::Error::other("expected a directory that is not a link"));
        }
        let mut index = Self::default();
        let mut warnings = Vec::new();
        let mut pending = vec![(PathBuf::new(), fs::read_dir(root)?)];
        while let Some((relative, entries)) = pending.pop() {
            for entry in entries {
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(error) => {
                        warnings.push(Warning {
                            path: root.join(&relative),
                            error,
                        });
                        continue;
                    }
                };
                let path = entry.path();
                let id = relative.join(entry.file_name());
                let process = || -> io::Result<()> {
                    let meta = fs::symlink_metadata(&path)?;
                    if linked(&meta) {
                        return Ok(());
                    }
                    if meta.is_dir() {
                        pending.push((id, fs::read_dir(&path)?));
                    } else if meta.is_file()
                        && path.extension().is_some_and(|ext| {
                            ext.eq_ignore_ascii_case("txt") || ext.eq_ignore_ascii_case("md")
                        })
                    {
                        index.insert(id, fs::read_to_string(&path)?);
                    }
                    Ok(())
                };
                if let Err(error) = process() {
                    warnings.push(Warning { path, error });
                }
            }
        }
        warnings.sort_by(|a, b| a.path.cmp(&b.path));
        Ok((index, warnings))
    }
}
