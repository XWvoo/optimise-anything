//! Measuring how big the source code is.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// Folders never measured.
const SKIP_DIRS: &[&str] = &[
    "target",
    "node_modules",
    "__pycache__",
    "venv",
    "dist",
    "build",
    "vendor",
];

/// Size of a set of source files.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CodeSize {
    /// Number of files.
    pub files: usize,
    /// All lines.
    pub lines: usize,
    /// Non-blank lines that aren't only a comment.
    pub code_lines: usize,
    /// Bytes on disk.
    pub bytes: u64,
}

/// Whether a trimmed line is only a comment in common languages.
fn is_comment(trimmed: &str) -> bool {
    trimmed == "*"
        || ["#", "//", "--", "/*", "* ", "*/", "<!--", "\"\"\""]
            .iter()
            .any(|p| trimmed.starts_with(p))
}

/// Measure one piece of text.
#[must_use]
pub fn measure_text(text: &str) -> CodeSize {
    let mut size = CodeSize {
        files: 1,
        bytes: text.len() as u64,
        ..CodeSize::default()
    };
    for line in text.lines() {
        size.lines += 1;
        let t = line.trim();
        if !t.is_empty() && !is_comment(t) {
            size.code_lines += 1;
        }
    }
    size
}

fn collect(path: &Path, exts: &[String], out: &mut Vec<PathBuf>) -> Result<()> {
    if path.is_file() {
        let ok = exts.is_empty()
            || path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| exts.iter().any(|x| x.trim_start_matches('.') == e));
        if ok {
            out.push(path.to_path_buf());
        }
        return Ok(());
    }
    if path.is_dir() {
        for entry in
            std::fs::read_dir(path).with_context(|| format!("reading {}", path.display()))?
        {
            let entry = entry?;
            let p = entry.path();
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or_default();
            // `file_type` doesn't follow symlinks: never descend into a linked
            // folder, which could loop forever or count files twice.
            let kind = entry.file_type()?;
            if name.starts_with('.')
                || (kind.is_dir() && SKIP_DIRS.contains(&name))
                || (kind.is_symlink() && p.is_dir())
            {
                continue;
            }
            collect(&p, exts, out)?;
        }
    }
    Ok(())
}

/// Measure every matching file under `paths` (relative to `root`).
///
/// # Errors
///
/// Fails if a directory can't be read. Missing paths count as empty.
pub fn measure(root: &Path, paths: &[PathBuf], exts: &[String]) -> Result<CodeSize> {
    let mut files = Vec::new();
    for p in paths {
        collect(&root.join(p), exts, &mut files)?;
    }
    files.sort();
    files.dedup();

    let mut total = CodeSize::default();
    for f in files {
        let bytes = std::fs::read(&f).with_context(|| format!("reading {}", f.display()))?;
        let s = measure_text(&String::from_utf8_lossy(&bytes));
        total.files += 1;
        total.lines += s.lines;
        total.code_lines += s.code_lines;
        total.bytes += bytes.len() as u64;
    }
    Ok(total)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_code_lines_without_blanks_or_comments() {
        let s = measure_text("# header\n\nx = 1\n  // note\ny = 2  # trailing ok\n");
        assert_eq!((s.lines, s.code_lines), (5, 2));
    }

    #[test]
    fn filters_extensions_and_skips_build_dirs() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        std::fs::create_dir_all(root.join("src/node_modules"))?;
        std::fs::write(root.join("src/a.py"), "a = 1\nb = 2\n")?;
        std::fs::write(root.join("src/b.txt"), "ignored\n")?;
        std::fs::write(root.join("src/node_modules/c.py"), "skipped = 1\n")?;
        let s = measure(root, &["src".into()], &["py".into()])?;
        assert_eq!((s.files, s.code_lines), (1, 2));
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn does_not_follow_symlinked_folders() -> Result<()> {
        let tmp = tempfile::tempdir()?;
        let root = tmp.path();
        std::fs::create_dir(root.join("src"))?;
        std::fs::write(root.join("src/a.py"), "a = 1\n")?;
        std::os::unix::fs::symlink(root, root.join("src/loop"))?; // points back up
        let s = measure(root, &["src".into()], &[])?;
        assert_eq!(s.files, 1);
        Ok(())
    }
}
