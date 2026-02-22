use crate::clustering::topo_sort::resolve_cycles;
use crate::models::Node;
use std::collections::{HashMap, HashSet};

/// Builds a dependency graph from a collection of code components.
///
/// The graph uses the natural dependency direction:
/// - If A depends on B, we create an edge A -> B.
pub fn build_graph_from_components(
    components: &HashMap<String, Node>,
) -> HashMap<String, HashSet<String>> {
    let mut graph = HashMap::new();

    for (comp_id, component) in components {
        let entry = graph.entry(comp_id.clone()).or_insert_with(HashSet::new);
        for dep_id in &component.depends_on {
            if components.contains_key(dep_id) {
                entry.insert(dep_id.clone());
            }
        }
    }

    graph
}

/// Finds leaf nodes (nodes that no other nodes depend on) and filters them.
pub fn get_leaf_nodes(
    graph: &HashMap<String, HashSet<String>>,
    components: &HashMap<String, Node>,
) -> Vec<String> {
    let acyclic_graph = resolve_cycles(graph);
    let mut leaf_nodes: HashSet<String> = acyclic_graph.keys().cloned().collect();

    // Concise node transformation
    let concise_node = |nodes: &HashSet<String>| -> HashSet<String> {
        let mut concise_nodes = HashSet::new();
        for node in nodes {
            if node.ends_with("__init__") {
                concise_nodes.insert(node.replace(".__init__", ""));
            } else {
                concise_nodes.insert(node.clone());
            }
        }

        let mut available_types = HashSet::new();
        for comp in components.values() {
            available_types.insert(comp.component_type.as_str());
        }

        let mut valid_types: HashSet<&str> = vec![
            "class",
            "interface",
            "struct",
            "type",
            "enum",
            "record",
            "annotation",
            "abstract class",
        ]
        .into_iter()
        .collect();

        if available_types.intersection(&valid_types).count() == 0 {
            valid_types.insert("function");
        }

        let mut keep_leaf_nodes = HashSet::new();
        for node in concise_nodes.iter() {
            if let Some(comp) = components.get(node) {
                if valid_types.contains(comp.component_type.as_str()) {
                    keep_leaf_nodes.insert(node.clone());
                }
            }
        }

        keep_leaf_nodes
    };

    let mut concise_leaf_nodes = concise_node(&leaf_nodes);

    if concise_leaf_nodes.len() >= 400 {
        // Remove nodes that are dependencies of other nodes
        for deps in acyclic_graph.values() {
            for dep in deps {
                leaf_nodes.remove(dep);
            }
        }
        concise_leaf_nodes = concise_node(&leaf_nodes);
    }

    let mut final_leaf_nodes = Vec::new();
    let valid_types: HashSet<&str> = vec![
        "class",
        "interface",
        "struct",
        "type",
        "enum",
        "record",
        "annotation",
        "abstract class",
    ]
    .into_iter()
    .collect();

    let mut fallback_valid_types = valid_types.clone();
    fallback_valid_types.insert("function");

    let mut available_types = HashSet::new();
    for comp in components.values() {
        available_types.insert(comp.component_type.as_str());
    }

    let actual_valid_types = if available_types.intersection(&valid_types).count() == 0 {
        fallback_valid_types
    } else {
        valid_types
    };

    for leaf_node in concise_leaf_nodes {
        if leaf_node.trim().is_empty() {
            continue;
        }

        if let Some(comp) = components.get(&leaf_node) {
            if actual_valid_types.contains(comp.component_type.as_str()) {
                final_leaf_nodes.push(leaf_node.clone());
            }
        }
    }

    final_leaf_nodes
}
