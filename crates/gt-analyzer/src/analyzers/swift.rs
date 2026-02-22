use crate::models::{CallRelationship, Node};
use std::collections::HashSet;
use tree_sitter::{Node as TSNode, Parser};

/// Analyze a Swift source file, extracting classes, structs, enums, protocols,
/// extensions, functions, methods, and call relationships.
///
/// Supports Swift 6.0+ including:
///   - Actors
///   - Protocols with associated types
///   - Extensions
///   - Property wrappers
///   - Async/await
///   - Result builders
///   - Macros
pub fn analyze_swift_file(
    relative_path: &str,
    content: &str,
) -> anyhow::Result<(Vec<Node>, Vec<CallRelationship>)> {
    let mut parser = Parser::new();
    let language = tree_sitter_swift::LANGUAGE;
    parser.set_language(&language.into())?;

    let tree = parser
        .parse(content, None)
        .ok_or_else(|| anyhow::anyhow!("Failed to parse Swift code"))?;

    let mut nodes = Vec::new();
    let mut relationships = Vec::new();
    let module_path = relative_path
        .replace('/', ".")
        .replace('\\', ".")
        .trim_end_matches(".swift")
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
        "class_declaration"
        | "struct_declaration"
        | "enum_declaration"
        | "protocol_declaration"
        | "actor_declaration" => visit_type(node, ctx),
        "extension_declaration" => visit_extension(node, ctx),
        "function_declaration" | "init_declaration" | "deinit_declaration" => {
            visit_function(node, ctx)
        }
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

fn visit_type(node: TSNode, ctx: &mut Context) {
    let mut comp_type = "class";
    let mut name = "Anonymous".to_string();

    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            match child.kind() {
                "class" => comp_type = "class",
                "struct" => comp_type = "struct",
                "enum" => comp_type = "enum",
                "protocol" => comp_type = "protocol",
                "actor" => comp_type = "actor",
                "type_identifier" | "simple_identifier" | "identifier" => {
                    if let Ok(text) = child.utf8_text(ctx.content.as_bytes()) {
                        name = text.to_string();
                    }
                }
                _ => {
                    // Check if it has a "name" field as fallback
                    if child.kind()
                        == node
                            .child_by_field_name("name")
                            .map(|n| n.kind())
                            .unwrap_or("")
                    {
                        if let Ok(text) = child.utf8_text(ctx.content.as_bytes()) {
                            name = text.to_string();
                        }
                    }
                }
            }
        }
    }

    let component_id = if let Some(ref outer) = ctx.current_type {
        format!("{}.{}.{}", ctx.module_path, outer, name)
    } else {
        format!("{}.{}", ctx.module_path, name)
    };
    let docstring = get_swift_doc(node, ctx.content);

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
        base_classes: extract_inheritance(node, ctx.content),
        class_name: ctx.current_type.clone(),
        display_name: Some(format!("{} {}", comp_type, name)),
        component_id: Some(component_id),
    };
    ctx.nodes.push(type_node);

    let prev = ctx.current_type.take();
    ctx.current_type = Some(name);

    if let Some(body) = node.child_by_field_name("body") {
        visit_children(body, ctx);
    }

    ctx.current_type = prev;
}

fn visit_extension(node: TSNode, ctx: &mut Context) {
    // extension Foo { ... }
    let type_name = (0..node.child_count())
        .find_map(|i| {
            let child = node.child(i)?;
            if child.kind() == "user_type" || child.kind() == "type_identifier" {
                child
                    .utf8_text(ctx.content.as_bytes())
                    .ok()
                    .map(|s| s.to_string())
            } else {
                None
            }
        })
        .unwrap_or_else(|| "Unknown".to_string());

    let prev = ctx.current_type.take();
    ctx.current_type = Some(type_name);

    if let Some(body) = node.child_by_field_name("body") {
        visit_children(body, ctx);
    }

    ctx.current_type = prev;
}

fn visit_function(node: TSNode, ctx: &mut Context) {
    let name = match node.kind() {
        "init_declaration" => "init".to_string(),
        "deinit_declaration" => "deinit".to_string(),
        _ => node
            .child_by_field_name("name")
            .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
            .unwrap_or("anonymous")
            .to_string(),
    };

    if ctx.current_function.is_some() {
        if let Some(body) = node.child_by_field_name("body") {
            visit_children(body, ctx);
        }
        return;
    }

    let component_id = if let Some(ref type_name) = ctx.current_type {
        format!("{}.{}.{}", ctx.module_path, type_name, name)
    } else {
        format!("{}.{}", ctx.module_path, name)
    };

    let docstring = get_swift_doc(node, ctx.content);
    let is_method = ctx.current_type.is_some();
    let comp_type = match node.kind() {
        "init_declaration" => "initializer",
        "deinit_declaration" => "deinitializer",
        _ if is_method => "method",
        _ => "function",
    };

    let func_node = Node {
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
        parameters: Some(extract_parameters(node, ctx.content)),
        node_type: Some(comp_type.to_string()),
        base_classes: None,
        class_name: ctx.current_type.clone(),
        display_name: Some(format!("{} {}", comp_type, name)),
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

fn visit_call(node: TSNode, ctx: &mut Context) {
    if let Some(func_node) = node.child_by_field_name("function") {
        if let Some(call_name) = extract_call_name(func_node, ctx.content) {
            let builtins: HashSet<&str> = [
                "print",
                "debugPrint",
                "dump",
                "fatalError",
                "preconditionFailure",
                "assert",
                "precondition",
                "assertionFailure",
                "min",
                "max",
                "abs",
                "stride",
                "type",
                "withUnsafePointer",
                "withUnsafeMutablePointer",
                "DispatchQueue",
                "Task",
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

    visit_children(node, ctx);
}

// ───────────────────────────── Helpers ─────────────────────────────

fn extract_parameters(node: TSNode, content: &str) -> Vec<String> {
    let mut params = Vec::new();
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if child.kind() == "parameter" || child.kind() == "simple_parameter" {
                if let Ok(text) = child.utf8_text(content.as_bytes()) {
                    params.push(text.trim().to_string());
                }
            } else if child.kind() == "parameter_clause" {
                for j in 0..child.child_count() {
                    if let Some(param) = child.child(j) {
                        if param.kind() == "parameter" || param.kind() == "simple_parameter" {
                            if let Ok(text) = param.utf8_text(content.as_bytes()) {
                                params.push(text.trim().to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    params
}

fn extract_call_name(node: TSNode, content: &str) -> Option<String> {
    match node.kind() {
        "simple_identifier" | "identifier" => node
            .utf8_text(content.as_bytes())
            .ok()
            .map(|s| s.to_string()),
        "navigation_expression" => {
            // foo.bar → bar
            let last = (0..node.child_count()).rev().find_map(|i| {
                node.child(i)
                    .filter(|c| c.kind() == "simple_identifier" || c.kind() == "navigation_suffix")
            });
            last.and_then(|n| {
                if n.kind() == "navigation_suffix" {
                    n.child(n.child_count().saturating_sub(1))
                        .and_then(|c| c.utf8_text(content.as_bytes()).ok())
                        .map(|s| s.to_string())
                } else {
                    n.utf8_text(content.as_bytes()).ok().map(|s| s.to_string())
                }
            })
        }
        _ => None,
    }
}

fn extract_inheritance(node: TSNode, content: &str) -> Option<Vec<String>> {
    let mut bases = Vec::new();
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if child.kind() == "inheritance_specifier" || child.kind() == "type_inheritance_clause"
            {
                for j in 0..child.child_count() {
                    if let Some(type_node) = child.child(j) {
                        if type_node.kind() == "user_type" || type_node.kind() == "type_identifier"
                        {
                            if let Ok(text) = type_node.utf8_text(content.as_bytes()) {
                                bases.push(text.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    if bases.is_empty() {
        None
    } else {
        Some(bases)
    }
}

fn get_swift_doc(node: TSNode, content: &str) -> String {
    let mut comments = Vec::new();
    let mut sibling = node.prev_sibling();
    while let Some(prev) = sibling {
        if prev.kind() == "comment" || prev.kind() == "multiline_comment" {
            if let Ok(text) = prev.utf8_text(content.as_bytes()) {
                let cleaned = text
                    .trim_start_matches("///")
                    .trim_start_matches("/**")
                    .trim_start_matches("//")
                    .trim_end_matches("*/")
                    .trim();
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
