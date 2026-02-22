use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::models::core::{CallRelationship, Node, Repository};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AnalysisResult {
    /// Result of analyzing a repository
    pub repository: Repository,
    pub functions: Vec<Node>,
    pub relationships: Vec<CallRelationship>,
    pub file_tree: serde_json::Value,
    pub summary: serde_json::Value,
    #[serde(default)]
    pub visualization: serde_json::Value,
    pub readme_content: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeSelection {
    /// Selected nodes for partial export
    #[serde(default)]
    pub selected_nodes: Vec<String>,
    #[serde(default = "default_include_relationships")]
    pub include_relationships: bool,
    #[serde(default)]
    pub custom_names: HashMap<String, String>,
}

fn default_include_relationships() -> bool {
    true
}
