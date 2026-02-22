use crate::models::{CallRelationship, Node};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::analysis::repo_analyzer::FileTreeNode;

pub struct CallGraphAnalyzer {
    pub functions: HashMap<String, Node>,
    pub call_relationships: Vec<CallRelationship>,
    pub base_dir: PathBuf,
}

impl CallGraphAnalyzer {
    pub fn new(base_dir: PathBuf) -> Self {
        Self {
            functions: HashMap::new(),
            call_relationships: Vec::new(),
            base_dir,
        }
    }

    pub fn extract_code_files<'a>(&self, file_tree: &'a FileTreeNode) -> Vec<&'a FileTreeNode> {
        let mut code_files = Vec::new();
        self.traverse_for_code_files(file_tree, &mut code_files);
        code_files
    }

    fn traverse_for_code_files<'a>(
        &self,
        tree: &'a FileTreeNode,
        result: &mut Vec<&'a FileTreeNode>,
    ) {
        match tree {
            FileTreeNode::File { extension, .. } => {
                let code_extensions = vec![
                    "py", "js", "ts", "java", "cs", "c", "cpp", "php", "go", "rs", "tsx", "jsx",
                    "cc", "mjs", "cjs",
                ];

                if let Some(ext) = extension {
                    if code_extensions.contains(&ext.as_str()) {
                        result.push(tree);
                    }
                }
            }
            FileTreeNode::Directory { children, .. } => {
                for child in children {
                    self.traverse_for_code_files(child, result);
                }
            }
        }
    }

    pub fn analyze_code_files(&mut self, code_files: &[&FileTreeNode]) -> anyhow::Result<()> {
        for file_node in code_files {
            if let FileTreeNode::File {
                path, extension, ..
            } = file_node
            {
                let full_path = self.base_dir.join(path);

                if let Ok(content) = std::fs::read_to_string(&full_path) {
                    let ext = extension.as_deref().unwrap_or("");

                    match ext {
                        "py" => self.analyze_file(
                            path,
                            &content,
                            crate::analyzers::analyze_python_file,
                        )?,
                        "js" | "jsx" => self.analyze_file(
                            path,
                            &content,
                            crate::analyzers::analyze_javascript_file,
                        )?,
                        "ts" | "tsx" => self.analyze_file(
                            path,
                            &content,
                            crate::analyzers::analyze_typescript_file,
                        )?,
                        "java" => {
                            self.analyze_file(path, &content, crate::analyzers::analyze_java_file)?
                        }
                        "rs" => {
                            self.analyze_file(path, &content, crate::analyzers::analyze_rust_file)?
                        }
                        "go" => {
                            self.analyze_file(path, &content, crate::analyzers::analyze_go_file)?
                        }
                        "c" | "h" => {
                            self.analyze_file(path, &content, crate::analyzers::analyze_c_file)?
                        }
                        "cpp" | "cc" | "cxx" | "hpp" | "hh" | "hxx" => {
                            self.analyze_file(path, &content, crate::analyzers::analyze_cpp_file)?
                        }
                        "cs" => self.analyze_file(
                            path,
                            &content,
                            crate::analyzers::analyze_csharp_file,
                        )?,
                        "swift" => {
                            self.analyze_file(path, &content, crate::analyzers::analyze_swift_file)?
                        }
                        "m" | "mm" => {
                            self.analyze_file(path, &content, crate::analyzers::analyze_objc_file)?
                        }
                        "php" => {
                            self.analyze_file(path, &content, crate::analyzers::analyze_php_file)?
                        }
                        "cob" | "cbl" | "COB" | "CBL" => {
                            self.analyze_file(path, &content, crate::analyzers::analyze_cobol_file)?
                        }
                        _ => {}
                    }
                }
            }
        }

        self.resolve_call_relationships();
        self.deduplicate_relationships();

        Ok(())
    }

    fn analyze_file<F>(
        &mut self,
        relative_path: &str,
        content: &str,
        analyzer_fn: F,
    ) -> anyhow::Result<()>
    where
        F: Fn(
            &str,
            &str,
        ) -> anyhow::Result<(
            Vec<crate::models::Node>,
            Vec<crate::models::CallRelationship>,
        )>,
    {
        let (nodes, relationships) = analyzer_fn(relative_path, content)?;
        for node in nodes {
            self.functions.insert(node.id.clone(), node);
        }
        self.call_relationships.extend(relationships);
        Ok(())
    }

    fn resolve_call_relationships(&mut self) {
        let mut func_lookup: HashMap<String, String> = HashMap::new();
        for (func_id, func_info) in &self.functions {
            func_lookup.insert(func_id.clone(), func_id.clone());
            func_lookup.insert(func_info.name.clone(), func_id.clone());
            if let Some(ref comp_id) = func_info.component_id {
                func_lookup.insert(comp_id.clone(), func_id.clone());
                if let Some(method_name) = comp_id.split('.').last() {
                    if !func_lookup.contains_key(method_name) {
                        func_lookup.insert(method_name.to_string(), func_id.clone());
                    }
                }
            }
        }

        for rel in &mut self.call_relationships {
            if let Some(mapped_id) = func_lookup.get(&rel.callee) {
                rel.callee = mapped_id.clone();
                rel.is_resolved = true;
            } else if rel.callee.contains('.') {
                if let Some(method_name) = rel.callee.split('.').last() {
                    if let Some(mapped_id) = func_lookup.get(method_name) {
                        rel.callee = mapped_id.clone();
                        rel.is_resolved = true;
                    }
                }
            }
        }
    }

    fn deduplicate_relationships(&mut self) {
        let mut seen = HashSet::new();
        let mut unique: Vec<CallRelationship> = Vec::new();

        for rel in &self.call_relationships {
            let key = format!("{}->{}", rel.caller, rel.callee);
            if !seen.contains(&key) {
                seen.insert(key);
                unique.push(rel.clone());
            }
        }

        self.call_relationships = unique;
    }
}
