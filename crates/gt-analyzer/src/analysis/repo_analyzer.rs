use globset::{Glob, GlobSet, GlobSetBuilder};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum FileTreeNode {
    #[serde(rename = "file")]
    File {
        name: String,
        path: String,
        extension: Option<String>,
        #[serde(rename = "_size_bytes")]
        size_bytes: u64,
    },
    #[serde(rename = "directory")]
    Directory {
        name: String,
        path: String,
        children: Vec<FileTreeNode>,
    },
}

pub struct RepoAnalyzer {
    include_patterns: Option<GlobSet>,
    exclude_patterns: GlobSet,
}

impl RepoAnalyzer {
    pub fn new(
        includes: Option<Vec<String>>,
        excludes: Option<Vec<String>>,
    ) -> anyhow::Result<Self> {
        let mut inc_builder = GlobSetBuilder::new();
        let mut has_includes = false;
        if let Some(incs) = includes {
            for inc in incs {
                inc_builder.add(Glob::new(&inc)?);
                has_includes = true;
            }
        }

        let include_patterns = if has_includes {
            Some(inc_builder.build()?)
        } else {
            None
        };

        let mut exc_builder = GlobSetBuilder::new();
        // Add default ignores
        let default_ignores = vec![
            "node_modules",
            ".git",
            ".idea",
            ".vscode",
            "venv",
            ".venv",
            "env",
            ".env",
            "__pycache__",
            "dist",
            "build",
            "target",
            "coverage",
            ".pytest_cache",
            ".tox",
            ".mypy_cache",
            "bin",
            "obj",
            ".next",
            ".nuxt",
            "out",
        ];

        for ign in default_ignores {
            exc_builder.add(Glob::new(&format!("**/{}", ign))?);
        }

        if let Some(excs) = excludes {
            for exc in excs {
                exc_builder.add(Glob::new(&exc)?);
            }
        }

        Ok(Self {
            include_patterns,
            exclude_patterns: exc_builder.build()?,
        })
    }

    pub fn analyze_repository_structure(
        &self,
        repo_dir: &Path,
    ) -> anyhow::Result<serde_json::Value> {
        let tree = self.build_file_tree(repo_dir, repo_dir)?;

        let mut summary = serde_json::Map::new();
        if let Some(ref root_tree) = tree {
            summary.insert(
                "total_files".to_string(),
                serde_json::json!(self.count_files(root_tree)),
            );
            summary.insert(
                "total_size_kb".to_string(),
                serde_json::json!(self.calculate_size(root_tree) as f64 / 1024.0),
            );
        } else {
            summary.insert("total_files".to_string(), serde_json::json!(0));
            summary.insert("total_size_kb".to_string(), serde_json::json!(0.0));
        }

        let mut result = serde_json::Map::new();
        result.insert("file_tree".to_string(), serde_json::to_value(tree)?);
        result.insert("summary".to_string(), serde_json::Value::Object(summary));

        Ok(serde_json::Value::Object(result))
    }

    fn count_files(&self, tree: &FileTreeNode) -> usize {
        match tree {
            FileTreeNode::File { .. } => 1,
            FileTreeNode::Directory { children, .. } => {
                children.iter().map(|c| self.count_files(c)).sum()
            }
        }
    }

    fn calculate_size(&self, tree: &FileTreeNode) -> u64 {
        match tree {
            FileTreeNode::File { size_bytes, .. } => *size_bytes,
            FileTreeNode::Directory { children, .. } => {
                children.iter().map(|c| self.calculate_size(c)).sum()
            }
        }
    }

    pub fn build_file_tree(
        &self,
        path: &Path,
        base_path: &Path,
    ) -> anyhow::Result<Option<FileTreeNode>> {
        let relative_path = path.strip_prefix(base_path).unwrap_or(path);
        let relative_path_str = relative_path.to_string_lossy().to_string();

        if path.is_symlink() {
            return Ok(None);
        }

        if self.exclude_patterns.is_match(&relative_path_str)
            || self
                .exclude_patterns
                .is_match(path.file_name().unwrap_or_default())
        {
            return Ok(None);
        }

        if path.is_file() {
            if let Some(ref includes) = self.include_patterns {
                if !includes.is_match(&relative_path_str)
                    && !includes.is_match(path.file_name().unwrap_or_default())
                {
                    return Ok(None);
                }
            }

            let metadata = std::fs::metadata(path)?;
            let extension = path.extension().map(|s| s.to_string_lossy().to_string());

            return Ok(Some(FileTreeNode::File {
                name: path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string(),
                path: relative_path_str,
                extension,
                size_bytes: metadata.len(),
            }));
        } else if path.is_dir() {
            let mut children = Vec::new();
            if let Ok(entries) = std::fs::read_dir(path) {
                let mut paths: Vec<_> = entries.filter_map(|e| e.ok()).map(|e| e.path()).collect();
                paths.sort();

                for child_path in paths {
                    if let Ok(Some(child_tree)) = self.build_file_tree(&child_path, base_path) {
                        children.push(child_tree);
                    }
                }
            }

            if !children.is_empty() || relative_path_str.is_empty() {
                return Ok(Some(FileTreeNode::Directory {
                    name: path
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_string(),
                    path: if relative_path_str.is_empty() {
                        ".".to_string()
                    } else {
                        relative_path_str
                    },
                    children,
                }));
            }
        }

        Ok(None)
    }
}
