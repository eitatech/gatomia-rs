use crate::models::{CallRelationship, Node};
use tree_sitter::{Node as TSNode, Parser};

struct Ctx<'a> {
    content: &'a str,
    path: &'a str,
    nodes: Vec<Node>,
    relationships: Vec<CallRelationship>,
    current_class: Option<String>,
    current_function: Option<String>,
}

pub fn analyze_php_file(
    relative_path: &str,
    content: &str,
) -> anyhow::Result<(Vec<Node>, Vec<CallRelationship>)> {
    let mut parser = Parser::new();
    let language = tree_sitter_php::LANGUAGE_PHP;
    parser
        .set_language(&language.into())
        .map_err(|e| anyhow::anyhow!("Error loading PHP grammar: {}", e))?;

    let tree = parser
        .parse(content, None)
        .ok_or_else(|| anyhow::anyhow!("Failed to parse PHP code"))?;

    let mut ctx = Ctx {
        content,
        path: relative_path,
        nodes: Vec::new(),
        relationships: Vec::new(),
        current_class: None,
        current_function: None,
    };

    traverse(tree.root_node(), &mut ctx);

    Ok((ctx.nodes, ctx.relationships))
}

fn traverse(node: TSNode, ctx: &mut Ctx) {
    let kind = node.kind();

    match kind {
        "class_declaration" | "trait_declaration" | "interface_declaration" => {
            let prev_class = ctx.current_class.clone();
            if let Some(name_node) = node.child_by_field_name("name") {
                if let Ok(name) = name_node.utf8_text(ctx.content.as_bytes()) {
                    let name = name.to_string();
                    let id = format!("{}::{}", ctx.path, name);
                    ctx.current_class = Some(name.clone());

                    ctx.nodes.push(Node {
                        id,
                        name: name.clone(),
                        component_type: kind.replace("_declaration", ""),
                        file_path: ctx.path.to_string(),
                        start_line: node.start_position().row,
                        end_line: node.end_position().row,
                        source_code: node
                            .utf8_text(ctx.content.as_bytes())
                            .ok()
                            .map(String::from),
                        relative_path: ctx.path.to_string(),
                        depends_on: std::collections::HashSet::new(),
                        has_docstring: false,
                        docstring: String::new(),
                        parameters: None,
                        node_type: Some(kind.replace("_declaration", "")),
                        base_classes: None,
                        class_name: ctx.current_class.clone(),
                        display_name: Some(name.clone()),
                        component_id: Some(name.clone()),
                    });
                }
            }

            for i in 0..node.child_count() {
                if let Some(child) = node.child(i) {
                    traverse(child, ctx);
                }
            }
            ctx.current_class = prev_class;
        }
        "method_declaration" => {
            let prev_func = ctx.current_function.clone();
            if let Some(name_node) = node.child_by_field_name("name") {
                if let Ok(method_name) = name_node.utf8_text(ctx.content.as_bytes()) {
                    let method_name = method_name.to_string();
                    let full_name = if let Some(class_name) = &ctx.current_class {
                        format!("{}::{}", class_name, method_name)
                    } else {
                        method_name.clone()
                    };

                    let id = format!("{}::{}", ctx.path, full_name);
                    ctx.current_function = Some(full_name.clone());

                    ctx.nodes.push(Node {
                        id,
                        name: method_name.clone(),
                        component_type: "method".to_string(),
                        file_path: ctx.path.to_string(),
                        start_line: node.start_position().row,
                        end_line: node.end_position().row,
                        source_code: node
                            .utf8_text(ctx.content.as_bytes())
                            .ok()
                            .map(String::from),
                        relative_path: ctx.path.to_string(),
                        depends_on: std::collections::HashSet::new(),
                        has_docstring: false,
                        docstring: String::new(),
                        parameters: None,
                        node_type: Some("method".to_string()),
                        base_classes: None,
                        class_name: ctx.current_class.clone(),
                        display_name: Some(method_name.clone()),
                        component_id: Some(full_name),
                    });
                }
            }

            for i in 0..node.child_count() {
                if let Some(child) = node.child(i) {
                    traverse(child, ctx);
                }
            }
            ctx.current_function = prev_func;
        }
        "function_declaration" => {
            let prev_func = ctx.current_function.clone();
            if let Some(name_node) = node.child_by_field_name("name") {
                if let Ok(name) = name_node.utf8_text(ctx.content.as_bytes()) {
                    let name = name.to_string();
                    let id = format!("{}::{}", ctx.path, name);
                    ctx.current_function = Some(name.clone());

                    ctx.nodes.push(Node {
                        id,
                        name: name.clone(),
                        component_type: "function".to_string(),
                        file_path: ctx.path.to_string(),
                        start_line: node.start_position().row,
                        end_line: node.end_position().row,
                        source_code: node
                            .utf8_text(ctx.content.as_bytes())
                            .ok()
                            .map(String::from),
                        relative_path: ctx.path.to_string(),
                        depends_on: std::collections::HashSet::new(),
                        has_docstring: false,
                        docstring: String::new(),
                        parameters: None,
                        node_type: Some("function".to_string()),
                        base_classes: None,
                        class_name: None,
                        display_name: Some(name.clone()),
                        component_id: Some(name),
                    });
                }
            }

            for i in 0..node.child_count() {
                if let Some(child) = node.child(i) {
                    traverse(child, ctx);
                }
            }
            ctx.current_function = prev_func;
        }
        "function_call_expression" | "method_call_expression" | "scoped_call_expression" => {
            if let Some(caller) = &ctx.current_function {
                let name_node = if kind == "function_call_expression" {
                    node.child_by_field_name("function")
                } else {
                    node.child_by_field_name("name")
                };

                if let Some(n) = name_node {
                    if let Ok(callee_name) = n.utf8_text(ctx.content.as_bytes()) {
                        ctx.relationships.push(CallRelationship {
                            caller: caller.clone(),
                            callee: callee_name.to_string(),
                            call_line: Some(node.start_position().row + 1),
                            is_resolved: false,
                        });
                    }
                }
            }

            for i in 0..node.child_count() {
                if let Some(child) = node.child(i) {
                    traverse(child, ctx);
                }
            }
        }
        _ => {
            for i in 0..node.child_count() {
                if let Some(child) = node.child(i) {
                    traverse(child, ctx);
                }
            }
        }
    }
}
