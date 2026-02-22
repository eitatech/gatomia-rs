use crate::models::{CallRelationship, Node};
use std::collections::HashSet;
use tree_sitter::{Node as TSNode, Parser};

/// Analyze a Rust source file, extracting structs, enums, traits, impl blocks,
/// functions, methods, and call relationships.
///
/// Supports Rust 2024 edition including:
///   - Structs, enums (with variants), traits
///   - Impl blocks (inherent + trait)
///   - Async functions, const functions
///   - Closures assigned to variables
///   - Modules (inline)
///   - Pattern matching (for call extraction)
///   - Doc comments (/// and //!)
pub fn analyze_rust_file(
    relative_path: &str,
    content: &str,
) -> anyhow::Result<(Vec<Node>, Vec<CallRelationship>)> {
    let mut parser = Parser::new();
    let language = tree_sitter_rust::LANGUAGE;
    parser.set_language(&language.into())?;

    let tree = parser
        .parse(content, None)
        .ok_or_else(|| anyhow::anyhow!("Failed to parse Rust code"))?;

    let mut nodes = Vec::new();
    let mut relationships = Vec::new();
    let module_path = relative_path
        .replace('/', "::")
        .replace('\\', "::")
        .trim_end_matches(".rs")
        .to_string();

    let mut ctx = Context {
        content,
        relative_path,
        module_path: &module_path,
        nodes: &mut nodes,
        relationships: &mut relationships,
        current_struct: None,
        current_function: None,
        current_impl: None,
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
    current_struct: Option<String>,
    current_function: Option<String>,
    current_impl: Option<String>,
}

fn traverse_node(node: TSNode, ctx: &mut Context) {
    match node.kind() {
        "struct_item" => visit_struct(node, ctx),
        "enum_item" => visit_enum(node, ctx),
        "trait_item" => visit_trait(node, ctx),
        "impl_item" => visit_impl(node, ctx),
        "function_item" => visit_function(node, ctx),
        "call_expression" | "method_call_expression" => visit_call(node, ctx),
        "mod_item" => visit_mod(node, ctx),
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

fn visit_struct(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("AnonymousStruct")
        .to_string();

    let component_id = format!("{}::{}", ctx.module_path, name);
    let docstring = get_doc_comment(node, ctx.content);

    let struct_node = Node {
        id: component_id.clone(),
        name: name.clone(),
        component_type: "struct".to_string(),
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
        node_type: Some("struct".to_string()),
        base_classes: None,
        class_name: None,
        display_name: Some(format!("struct {}", name)),
        component_id: Some(component_id),
    };
    ctx.nodes.push(struct_node);
}

fn visit_enum(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("AnonymousEnum")
        .to_string();

    let component_id = format!("{}::{}", ctx.module_path, name);
    let docstring = get_doc_comment(node, ctx.content);

    let enum_node = Node {
        id: component_id.clone(),
        name: name.clone(),
        component_type: "enum".to_string(),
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
        node_type: Some("enum".to_string()),
        base_classes: None,
        class_name: None,
        display_name: Some(format!("enum {}", name)),
        component_id: Some(component_id),
    };
    ctx.nodes.push(enum_node);
}

fn visit_trait(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("AnonymousTrait")
        .to_string();

    let component_id = format!("{}::{}", ctx.module_path, name);
    let docstring = get_doc_comment(node, ctx.content);

    let trait_node = Node {
        id: component_id.clone(),
        name: name.clone(),
        component_type: "trait".to_string(),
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
        node_type: Some("trait".to_string()),
        base_classes: extract_trait_bounds(node, ctx.content),
        class_name: None,
        display_name: Some(format!("trait {}", name)),
        component_id: Some(component_id),
    };
    ctx.nodes.push(trait_node);

    // Traverse trait body for default method implementations
    if let Some(body) = node.child_by_field_name("body") {
        let prev = ctx.current_struct.take();
        ctx.current_struct = Some(name);
        visit_children(body, ctx);
        ctx.current_struct = prev;
    }
}

fn visit_impl(node: TSNode, ctx: &mut Context) {
    // impl Foo { ... } or impl Trait for Foo { ... }
    let type_name = node
        .child_by_field_name("type")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("Unknown")
        .to_string();

    let trait_name = node
        .child_by_field_name("trait")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .map(|s| s.to_string());

    let prev_struct = ctx.current_struct.take();
    let prev_impl = ctx.current_impl.take();
    ctx.current_struct = Some(type_name.clone());
    ctx.current_impl = trait_name;

    if let Some(body) = node.child_by_field_name("body") {
        visit_children(body, ctx);
    }

    ctx.current_struct = prev_struct;
    ctx.current_impl = prev_impl;
}

fn visit_function(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("anonymous")
        .to_string();

    // Skip test functions
    if name.starts_with("test_") && has_test_attribute(node, ctx.content) {
        return;
    }

    if ctx.current_function.is_some() {
        // Nested function: just traverse body
        if let Some(body) = node.child_by_field_name("body") {
            visit_children(body, ctx);
        }
        return;
    }

    let component_id = if let Some(ref struct_name) = ctx.current_struct {
        format!("{}::{}::{}", ctx.module_path, struct_name, name)
    } else {
        format!("{}::{}", ctx.module_path, name)
    };

    let docstring = get_doc_comment(node, ctx.content);
    let is_method = ctx.current_struct.is_some();
    let comp_type = if is_method { "method" } else { "function" };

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
        class_name: ctx.current_struct.clone(),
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

fn visit_mod(node: TSNode, ctx: &mut Context) {
    // Only traverse inline mod blocks
    if let Some(body) = node.child_by_field_name("body") {
        visit_children(body, ctx);
    }
}

fn visit_call(node: TSNode, ctx: &mut Context) {
    let call_name = if node.kind() == "call_expression" {
        node.child_by_field_name("function")
            .and_then(|f| extract_call_name(f, ctx.content))
    } else {
        // method_call_expression: foo.bar()
        node.child_by_field_name("name")
            .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
            .map(|s| s.to_string())
    };

    if let Some(name) = call_name {
        let builtins: HashSet<&str> = [
            "println",
            "print",
            "eprintln",
            "eprint",
            "dbg",
            "format",
            "write",
            "writeln",
            "todo",
            "unimplemented",
            "panic",
            "unreachable",
            "assert",
            "assert_eq",
            "assert_ne",
            "vec",
            "Box",
            "Arc",
            "Rc",
            "Some",
            "None",
            "Ok",
            "Err",
            "clone",
            "to_string",
            "to_owned",
            "into",
            "from",
            "unwrap",
            "expect",
            "unwrap_or",
            "unwrap_or_else",
            "map",
            "and_then",
            "or_else",
            "filter",
            "collect",
            "iter",
            "into_iter",
            "len",
            "is_empty",
            "push",
            "pop",
        ]
        .into();

        if !builtins.contains(name.as_str()) {
            if let Some(caller_id) = build_caller_id(ctx) {
                ctx.relationships.push(CallRelationship {
                    caller: caller_id,
                    callee: name,
                    call_line: Some(node.start_position().row + 1),
                    is_resolved: false,
                });
            }
        }
    }

    // Continue traversal for arguments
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
                if child.kind() == "parameter" || child.kind() == "self_parameter" {
                    if child.kind() == "self_parameter" {
                        if let Ok(text) = child.utf8_text(content.as_bytes()) {
                            params.push(text.to_string());
                        }
                    } else if let Some(pat) = child.child_by_field_name("pattern") {
                        let name = pat.utf8_text(content.as_bytes()).unwrap_or("_").to_string();
                        // Include type if present
                        if let Some(ty) = child.child_by_field_name("type") {
                            if let Ok(t) = ty.utf8_text(content.as_bytes()) {
                                params.push(format!("{}: {}", name, t));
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

fn extract_call_name(node: TSNode, content: &str) -> Option<String> {
    match node.kind() {
        "identifier" => node
            .utf8_text(content.as_bytes())
            .ok()
            .map(|s| s.to_string()),
        "scoped_identifier" | "field_expression" => {
            // Foo::bar() → "bar" or self.bar → "bar"
            let last = (0..node.child_count()).rev().find_map(|i| {
                node.child(i)
                    .filter(|c| c.kind() == "identifier" || c.kind() == "field_identifier")
            });
            last.and_then(|n| n.utf8_text(content.as_bytes()).ok())
                .map(|s| s.to_string())
        }
        _ => None,
    }
}

fn extract_trait_bounds(node: TSNode, content: &str) -> Option<Vec<String>> {
    let mut bounds = Vec::new();
    // Look for type_bound_list
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if child.kind() == "trait_bounds" || child.kind() == "type_bound_list" {
                for j in 0..child.child_count() {
                    if let Some(bound) = child.child(j) {
                        if bound.kind() == "type_identifier"
                            || bound.kind() == "scoped_type_identifier"
                        {
                            if let Ok(text) = bound.utf8_text(content.as_bytes()) {
                                bounds.push(text.to_string());
                            }
                        }
                    }
                }
            }
        }
    }
    if bounds.is_empty() {
        None
    } else {
        Some(bounds)
    }
}

fn get_doc_comment(node: TSNode, content: &str) -> String {
    let mut comments = Vec::new();
    let mut sibling = node.prev_sibling();

    while let Some(prev) = sibling {
        if prev.kind() == "line_comment" || prev.kind() == "block_comment" {
            if let Ok(text) = prev.utf8_text(content.as_bytes()) {
                let cleaned = text
                    .trim_start_matches("///")
                    .trim_start_matches("//!")
                    .trim_start_matches("//")
                    .trim_start_matches("/**")
                    .trim_start_matches("/*")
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

fn has_test_attribute(node: TSNode, content: &str) -> bool {
    if let Some(prev) = node.prev_sibling() {
        if prev.kind() == "attribute_item" {
            if let Ok(text) = prev.utf8_text(content.as_bytes()) {
                return text.contains("test");
            }
        }
    }
    false
}

fn build_caller_id(ctx: &Context) -> Option<String> {
    if let Some(ref struct_name) = ctx.current_struct {
        if let Some(ref func_name) = ctx.current_function {
            Some(format!(
                "{}::{}::{}",
                ctx.module_path, struct_name, func_name
            ))
        } else {
            Some(format!("{}::{}", ctx.module_path, struct_name))
        }
    } else if let Some(ref func_name) = ctx.current_function {
        Some(format!("{}::{}", ctx.module_path, func_name))
    } else {
        None
    }
}
