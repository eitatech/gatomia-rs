use crate::models::{CallRelationship, Node};
use std::collections::HashSet;
use tree_sitter::{Node as TSNode, Parser};

/// Analyze a Go source file, extracting structs, interfaces, functions,
/// methods, and call relationships.
///
/// Supports Go 1.22+ including:
///   - Struct types
///   - Interface types (including type constraints for generics)
///   - Functions and methods (with receivers)
///   - Goroutines (go func())
///   - Deferred calls
///   - Generic functions and types
pub fn analyze_go_file(
    relative_path: &str,
    content: &str,
) -> anyhow::Result<(Vec<Node>, Vec<CallRelationship>)> {
    let mut parser = Parser::new();
    let language = tree_sitter_go::LANGUAGE;
    parser.set_language(&language.into())?;

    let tree = parser
        .parse(content, None)
        .ok_or_else(|| anyhow::anyhow!("Failed to parse Go code"))?;

    let mut nodes = Vec::new();
    let mut relationships = Vec::new();
    let module_path = relative_path
        .replace('/', ".")
        .replace('\\', ".")
        .trim_end_matches(".go")
        .to_string();

    let mut ctx = Context {
        content,
        relative_path,
        module_path: &module_path,
        nodes: &mut nodes,
        relationships: &mut relationships,
        current_type: None,
        current_function: None,
    };

    traverse_node(tree.root_node(), &mut ctx);

    Ok((nodes, relationships))
}

struct Context<'a, 'b> {
    content: &'a str,
    relative_path: &'a str,
    module_path: &'a str,
    nodes: &'b mut Vec<Node>,
    relationships: &'b mut Vec<CallRelationship>,
    current_type: Option<String>,
    current_function: Option<String>,
}

fn traverse_node(node: TSNode, ctx: &mut Context) {
    match node.kind() {
        "type_declaration" => visit_type_declaration(node, ctx),
        "function_declaration" => visit_function(node, ctx),
        "method_declaration" => visit_method(node, ctx),
        "call_expression" => visit_call(node, ctx),
        _ => visit_children(node, ctx),
    }
}

fn visit_children(node: TSNode, ctx: &mut Context) {
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            traverse_node(child, ctx);
        }
    }
}

fn visit_type_declaration(node: TSNode, ctx: &mut Context) {
    // type_declaration wraps type_spec children
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if child.kind() == "type_spec" {
                visit_type_spec(child, ctx);
            }
        }
    }
}

fn visit_type_spec(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("AnonymousType")
        .to_string();

    let type_body = node.child_by_field_name("type");
    let comp_type = type_body
        .map(|t| match t.kind() {
            "struct_type" => "struct",
            "interface_type" => "interface",
            _ => "type_alias",
        })
        .unwrap_or("type_alias");

    let component_id = format!("{}.{}", ctx.module_path, name);
    let docstring = get_go_comment(node, ctx.content);

    let type_node = Node {
        id: component_id.clone(),
        name: name.clone(),
        component_type: comp_type.to_string(),
        file_path: ctx.relative_path.to_string(),
        relative_path: ctx.relative_path.to_string(),
        depends_on: HashSet::new(),
        source_code: Some(
            node.utf8_text(ctx.content.as_bytes())
                .unwrap_or("")
                .to_string(),
        ),
        start_line: node.start_position().row + 1,
        end_line: node.end_position().row + 1,
        has_docstring: !docstring.is_empty(),
        docstring,
        parameters: None,
        node_type: Some(comp_type.to_string()),
        base_classes: None,
        class_name: None,
        display_name: Some(format!("{} {}", comp_type, name)),
        component_id: Some(component_id),
    };
    ctx.nodes.push(type_node);
}

fn visit_function(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("anonymous")
        .to_string();

    // Skip test functions
    if name.starts_with("Test") || name.starts_with("Benchmark") || name.starts_with("Example") {
        return;
    }

    if ctx.current_function.is_some() {
        if let Some(body) = node.child_by_field_name("body") {
            visit_children(body, ctx);
        }
        return;
    }

    let component_id = format!("{}.{}", ctx.module_path, name);
    let docstring = get_go_comment(node, ctx.content);

    let func_node = Node {
        id: component_id.clone(),
        name: name.clone(),
        component_type: "function".to_string(),
        file_path: ctx.relative_path.to_string(),
        relative_path: ctx.relative_path.to_string(),
        depends_on: HashSet::new(),
        source_code: Some(
            node.utf8_text(ctx.content.as_bytes())
                .unwrap_or("")
                .to_string(),
        ),
        start_line: node.start_position().row + 1,
        end_line: node.end_position().row + 1,
        has_docstring: !docstring.is_empty(),
        docstring,
        parameters: Some(extract_parameters(node, ctx.content)),
        node_type: Some("function".to_string()),
        base_classes: None,
        class_name: None,
        display_name: Some(format!("func {}", name)),
        component_id: Some(component_id.clone()),
    };
    ctx.nodes.push(func_node);

    let prev = ctx.current_function.take();
    ctx.current_function = Some(name);

    if let Some(body) = node.child_by_field_name("body") {
        visit_children(body, ctx);
    }

    ctx.current_function = prev;
}

fn visit_method(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("anonymous")
        .to_string();

    // Extract receiver type: func (r *Foo) Bar()
    let receiver_type = node.child_by_field_name("receiver").and_then(|r| {
        // receiver is a parameter_list, find the type inside
        for i in 0..r.child_count() {
            if let Some(param) = r.child(i) {
                if param.kind() == "parameter_declaration" {
                    if let Some(ty) = param.child_by_field_name("type") {
                        return extract_type_name(ty, ctx.content);
                    }
                }
            }
        }
        None
    });

    let struct_name = receiver_type.unwrap_or_else(|| "Unknown".to_string());
    let component_id = format!("{}.{}.{}", ctx.module_path, struct_name, name);
    let docstring = get_go_comment(node, ctx.content);

    let method_node = Node {
        id: component_id.clone(),
        name: name.clone(),
        component_type: "method".to_string(),
        file_path: ctx.relative_path.to_string(),
        relative_path: ctx.relative_path.to_string(),
        depends_on: HashSet::new(),
        source_code: Some(
            node.utf8_text(ctx.content.as_bytes())
                .unwrap_or("")
                .to_string(),
        ),
        start_line: node.start_position().row + 1,
        end_line: node.end_position().row + 1,
        has_docstring: !docstring.is_empty(),
        docstring,
        parameters: Some(extract_parameters(node, ctx.content)),
        node_type: Some("method".to_string()),
        base_classes: None,
        class_name: Some(struct_name.clone()),
        display_name: Some(format!("method {}.{}", struct_name, name)),
        component_id: Some(component_id.clone()),
    };
    ctx.nodes.push(method_node);

    let prev_func = ctx.current_function.take();
    let prev_type = ctx.current_type.take();
    ctx.current_function = Some(name);
    ctx.current_type = Some(struct_name);

    if let Some(body) = node.child_by_field_name("body") {
        visit_children(body, ctx);
    }

    ctx.current_function = prev_func;
    ctx.current_type = prev_type;
}

fn visit_call(node: TSNode, ctx: &mut Context) {
    if let Some(func_node) = node.child_by_field_name("function") {
        if let Some(call_name) = extract_call_name(func_node, ctx.content) {
            let builtins: HashSet<&str> = [
                "fmt", "Println", "Printf", "Sprintf", "Fprintf", "Errorf", "log", "Fatal",
                "Fatalf", "Panic", "Panicf", "make", "new", "len", "cap", "append", "copy",
                "delete", "close", "panic", "recover", "print", "println", "errors", "New", "As",
                "Is", "Unwrap", "strings", "bytes", "strconv", "Atoi", "Itoa",
            ]
            .into();

            if !builtins.contains(call_name.as_str()) {
                if let Some(caller_id) = build_caller_id(ctx) {
                    ctx.relationships.push(CallRelationship {
                        caller: caller_id,
                        callee: call_name,
                        call_line: Some(node.start_position().row + 1),
                        is_resolved: false,
                    });
                }
            }
        }
    }

    if let Some(args) = node.child_by_field_name("arguments") {
        visit_children(args, ctx);
    }
}

// ───────────────────────────── Helpers ─────────────────────────────

fn extract_parameters(node: TSNode, content: &str) -> Vec<String> {
    let mut params = Vec::new();
    if let Some(pn) = node.child_by_field_name("parameters") {
        for i in 0..pn.child_count() {
            if let Some(child) = pn.child(i) {
                if child.kind() == "parameter_declaration" {
                    if let Some(name_node) = child.child_by_field_name("name") {
                        let name = name_node
                            .utf8_text(content.as_bytes())
                            .unwrap_or("_")
                            .to_string();
                        if let Some(ty) = child.child_by_field_name("type") {
                            if let Ok(t) = ty.utf8_text(content.as_bytes()) {
                                params.push(format!("{} {}", name, t));
                                continue;
                            }
                        }
                        params.push(name);
                    }
                }
            }
        }
    }
    params
}

fn extract_type_name(node: TSNode, content: &str) -> Option<String> {
    match node.kind() {
        "type_identifier" => node
            .utf8_text(content.as_bytes())
            .ok()
            .map(|s| s.to_string()),
        "pointer_type" => {
            // *Foo → Foo
            for i in 0..node.child_count() {
                if let Some(child) = node.child(i) {
                    if child.kind() == "type_identifier" {
                        return child
                            .utf8_text(content.as_bytes())
                            .ok()
                            .map(|s| s.to_string());
                    }
                }
            }
            None
        }
        _ => node
            .utf8_text(content.as_bytes())
            .ok()
            .map(|s| s.to_string()),
    }
}

fn extract_call_name(node: TSNode, content: &str) -> Option<String> {
    match node.kind() {
        "identifier" => node
            .utf8_text(content.as_bytes())
            .ok()
            .map(|s| s.to_string()),
        "selector_expression" => node
            .child_by_field_name("field")
            .and_then(|f| f.utf8_text(content.as_bytes()).ok())
            .map(|s| s.to_string()),
        _ => None,
    }
}

fn get_go_comment(node: TSNode, content: &str) -> String {
    let mut comments = Vec::new();
    let mut sibling = node.prev_sibling();

    while let Some(prev) = sibling {
        if prev.kind() == "comment" {
            if let Ok(text) = prev.utf8_text(content.as_bytes()) {
                let cleaned = text.trim_start_matches("//").trim();
                if !cleaned.is_empty() {
                    comments.push(cleaned.to_string());
                }
            }
            sibling = prev.prev_sibling();
        } else {
            break;
        }
    }

    comments.reverse();
    comments.join("\n")
}

fn build_caller_id(ctx: &Context) -> Option<String> {
    if let Some(ref type_name) = ctx.current_type {
        if let Some(ref func_name) = ctx.current_function {
            Some(format!("{}.{}.{}", ctx.module_path, type_name, func_name))
        } else {
            Some(format!("{}.{}", ctx.module_path, type_name))
        }
    } else if let Some(ref func_name) = ctx.current_function {
        Some(format!("{}.{}", ctx.module_path, func_name))
    } else {
        None
    }
}
