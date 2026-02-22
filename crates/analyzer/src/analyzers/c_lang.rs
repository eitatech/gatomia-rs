use crate::models::{CallRelationship, Node};
use std::collections::HashSet;
use tree_sitter::{Node as TSNode, Parser};

/// Analyze a C source file, extracting structs, functions, and call relationships.
///
/// Supports C23 (latest ISO C) including:
///   - Struct / union / enum declarations
///   - Function definitions and prototypes
///   - Function pointers
///   - Preprocessor macros (as identifiers)
///   - Static and inline functions
pub fn analyze_c_file(
    relative_path: &str,
    content: &str,
) -> anyhow::Result<(Vec<Node>, Vec<CallRelationship>)> {
    let mut parser = Parser::new();
    let language = tree_sitter_c::LANGUAGE;
    parser.set_language(&language.into())?;

    let tree = parser
        .parse(content, None)
        .ok_or_else(|| anyhow::anyhow!("Failed to parse C code"))?;

    let mut nodes = Vec::new();
    let mut relationships = Vec::new();
    let module_path = relative_path
        .replace('/', ".")
        .replace('\\', ".")
        .trim_end_matches(".c")
        .trim_end_matches(".h")
        .to_string();

    let mut ctx = Context {
        content,
        relative_path,
        module_path: &module_path,
        nodes: &mut nodes,
        relationships: &mut relationships,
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
    current_function: Option<String>,
}

fn traverse_node(node: TSNode, ctx: &mut Context) {
    match node.kind() {
        "struct_specifier" | "union_specifier" => visit_struct(node, ctx),
        "enum_specifier" => visit_enum(node, ctx),
        "function_definition" => visit_function(node, ctx),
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

fn visit_struct(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("anonymous")
        .to_string();

    if name == "anonymous" {
        return; // Skip anonymous structs
    }

    let is_union = node.kind() == "union_specifier";
    let comp_type = if is_union { "union" } else { "struct" };
    let component_id = format!("{}.{}", ctx.module_path, name);
    let docstring = get_c_comment(node, ctx.content);

    let struct_node = Node {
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
    ctx.nodes.push(struct_node);
}

fn visit_enum(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("anonymous")
        .to_string();

    if name == "anonymous" {
        return;
    }

    let component_id = format!("{}.{}", ctx.module_path, name);
    let docstring = get_c_comment(node, ctx.content);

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

fn visit_function(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("declarator")
        .and_then(|d| extract_function_name(d, ctx.content))
        .unwrap_or_else(|| "anonymous".to_string());

    if ctx.current_function.is_some() {
        if let Some(body) = node.child_by_field_name("body") {
            visit_children(body, ctx);
        }
        return;
    }

    let component_id = format!("{}.{}", ctx.module_path, name);
    let docstring = get_c_comment(node, ctx.content);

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
        display_name: Some(format!("function {}", name)),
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
        if let Some(call_name) = extract_call_name_from_expr(func_node, ctx.content) {
            let builtins: HashSet<&str> = [
                "printf", "fprintf", "sprintf", "snprintf", "scanf", "fscanf", "sscanf", "malloc",
                "calloc", "realloc", "free", "memcpy", "memmove", "memset", "memcmp", "strlen",
                "strcpy", "strncpy", "strcat", "strncat", "strcmp", "strncmp", "fopen", "fclose",
                "fread", "fwrite", "fgets", "fputs", "exit", "abort", "atexit", "assert", "sizeof",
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

fn extract_function_name(node: TSNode, content: &str) -> Option<String> {
    match node.kind() {
        "identifier" => node
            .utf8_text(content.as_bytes())
            .ok()
            .map(|s| s.to_string()),
        "function_declarator" => node
            .child_by_field_name("declarator")
            .and_then(|d| extract_function_name(d, content)),
        "pointer_declarator" => node
            .child_by_field_name("declarator")
            .and_then(|d| extract_function_name(d, content)),
        "parenthesized_declarator" => (0..node.child_count()).find_map(|i| {
            node.child(i)
                .and_then(|c| extract_function_name(c, content))
        }),
        _ => None,
    }
}

fn extract_parameters(node: TSNode, content: &str) -> Vec<String> {
    let mut params = Vec::new();
    // Navigate: function_definition → declarator → function_declarator → parameters
    if let Some(decl) = node.child_by_field_name("declarator") {
        find_and_extract_params(decl, content, &mut params);
    }
    params
}

fn find_and_extract_params(node: TSNode, content: &str, params: &mut Vec<String>) {
    if node.kind() == "function_declarator" {
        if let Some(pn) = node.child_by_field_name("parameters") {
            for i in 0..pn.child_count() {
                if let Some(child) = pn.child(i) {
                    if child.kind() == "parameter_declaration" {
                        if let Ok(text) = child.utf8_text(content.as_bytes()) {
                            params.push(text.trim().to_string());
                        }
                    }
                }
            }
        }
    } else {
        for i in 0..node.child_count() {
            if let Some(child) = node.child(i) {
                find_and_extract_params(child, content, params);
            }
        }
    }
}

fn extract_call_name_from_expr(node: TSNode, content: &str) -> Option<String> {
    match node.kind() {
        "identifier" => node
            .utf8_text(content.as_bytes())
            .ok()
            .map(|s| s.to_string()),
        "field_expression" => node
            .child_by_field_name("field")
            .and_then(|f| f.utf8_text(content.as_bytes()).ok())
            .map(|s| s.to_string()),
        _ => None,
    }
}

fn get_c_comment(node: TSNode, content: &str) -> String {
    if let Some(prev) = node.prev_sibling() {
        if prev.kind() == "comment" {
            if let Ok(text) = prev.utf8_text(content.as_bytes()) {
                return text
                    .trim_start_matches("/**")
                    .trim_start_matches("/*")
                    .trim_start_matches("//")
                    .trim_end_matches("*/")
                    .trim()
                    .to_string();
            }
        }
    }
    String::new()
}

fn build_caller_id(ctx: &Context) -> Option<String> {
    ctx.current_function
        .as_ref()
        .map(|f| format!("{}.{}", ctx.module_path, f))
}
