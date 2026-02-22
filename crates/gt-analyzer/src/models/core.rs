use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    pub id: String,
    pub name: String,
    pub component_type: String,
    pub file_path: String,
    pub relative_path: String,
    #[serde(default)]
    pub depends_on: HashSet<String>,
    pub source_code: Option<String>,
    #[serde(default)]
    pub start_line: usize,
    #[serde(default)]
    pub end_line: usize,
    #[serde(default)]
    pub has_docstring: bool,
    #[serde(default)]
    pub docstring: String,
    pub parameters: Option<Vec<String>>,
    pub node_type: Option<String>,
    pub base_classes: Option<Vec<String>>,
    pub class_name: Option<String>,
    pub display_name: Option<String>,
    pub component_id: Option<String>,
}

impl Node {
    pub fn get_display_name(&self) -> &str {
        if let Some(ref display_name) = self.display_name {
            display_name
        } else {
            &self.name
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CallRelationship {
    pub caller: String,
    pub callee: String,
    pub call_line: Option<usize>,
    #[serde(default)]
    pub is_resolved: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Repository {
    pub url: String,
    pub name: String,
    pub clone_path: String,
    pub analysis_id: String,
}
