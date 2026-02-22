use petgraph::algo::tarjan_scc;
use petgraph::graphmap::DiGraphMap;
use std::collections::{HashMap, HashSet};

/// Detects cycles in a dependency graph using Tarjan's strongly connected components algorithm.
pub fn detect_cycles(graph: &HashMap<String, HashSet<String>>) -> Vec<Vec<String>> {
    let mut pg: DiGraphMap<&str, ()> = DiGraphMap::new();

    // Populate petgraph from our HashMap
    for (node, deps) in graph {
        pg.add_node(node.as_str());
        for dep in deps {
            pg.add_edge(node.as_str(), dep.as_str(), ());
        }
    }

    let scc = tarjan_scc(&pg);
    let mut result = Vec::new();

    for component_nodes in scc {
        if component_nodes.len() > 1 {
            result.push(component_nodes.into_iter().map(String::from).collect());
        }
    }

    result
}

/// Resolves cycles by breaking them to form a Directed Acyclic Graph.
pub fn resolve_cycles(
    graph: &HashMap<String, HashSet<String>>,
) -> HashMap<String, HashSet<String>> {
    let cycles = detect_cycles(graph);
    if cycles.is_empty() {
        return graph.clone();
    }

    let mut new_graph = graph.clone();

    for cycle in cycles {
        // Break the cycle arbitrarily at the last edge for simplicity, mimicking Python parity.
        for i in 0..cycle.len() - 1 {
            let current = &cycle[i];
            let next_node = &cycle[i + 1];

            if let Some(deps) = new_graph.get_mut(current) {
                if deps.contains(next_node) {
                    deps.remove(next_node);
                    break;
                }
            }
        }
    }

    new_graph
}

/// Performs a topological sort on the dependency graph.
pub fn topological_sort(graph: &HashMap<String, HashSet<String>>) -> Vec<String> {
    let acyclic_graph = resolve_cycles(graph);

    let mut in_degree: HashMap<String, usize> =
        acyclic_graph.keys().map(|k| (k.clone(), 0)).collect();

    for deps in acyclic_graph.values() {
        for dep in deps {
            *in_degree.entry(dep.clone()).or_insert(0) += 1;
        }
    }

    let mut queue: std::collections::VecDeque<String> = in_degree
        .iter()
        .filter(|(_, &deg)| deg == 0)
        .map(|(k, _)| k.clone())
        .collect();

    let mut result = Vec::new();

    while let Some(node) = queue.pop_front() {
        result.push(node.clone());

        for (dependent, deps) in &acyclic_graph {
            if deps.contains(&node) {
                if let Some(deg) = in_degree.get_mut(dependent) {
                    *deg -= 1;
                    if *deg == 0 {
                        queue.push_back(dependent.clone());
                    }
                }
            }
        }
    }

    if result.len() != acyclic_graph.len() {
        return acyclic_graph.keys().cloned().collect();
    }

    result.into_iter().rev().collect()
}
