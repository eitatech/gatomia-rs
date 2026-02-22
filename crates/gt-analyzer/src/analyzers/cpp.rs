use crate::models::{CallRelationship, Node};
use std::collections::HashSet;
use tree_sitter::{Node as TSNode, Parser};

/// Analyze a C++ source file, extracting classes, structs, namespaces,
/// functions, methods, and call relationships.
///
/// Supports C++23 including:
///   - Classes with access specifiers (public/private/protected)
///   - Namespaces (including nested)
///   - Templates
///   - Constructors, destructors, operator overloads
///   - Virtual and override methods
///   - Lambda expressions
pub fn analyze_cpp_file(
    relative_path: &str,
    content: &str,
) -> anyhow::Result<(Vec<Node>, Vec<CallRelationship>)> {
    let mut parser = Parser::new();
    let language = tree_sitter_cpp::LANGUAGE;
    parser.set_language(&language.into())?;

    let tree = parser
        .parse(content, None)
        .ok_or_else(|| anyhow::anyhow!("Failed to parse C++ code"))?;

    let mut nodes = Vec::new();
    let mut relationships = Vec::new();
    let module_path = relative_path
        .replace('/', "::")
        .replace('\\', "::")
        .trim_end_matches(".cpp")
        .trim_end_matches(".cc")
        .trim_end_matches(".hpp")
        .trim_end_matches(".h")
        .to_string();

    let mut ctx = Context {
        content,
        relative_path,
        module_path: &module_path,
        nodes: &mut nodes,
        relationships: &mut relationships,
        current_class: None,
        current_function: None,
        namespace_stack: Vec::new(),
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
    current_class: Option<String>,
    current_function: Option<String>,
    namespace_stack: Vec<String>,
}

impl Context<'_, '_> {
    fn full_prefix(&self) -> String {
        let mut prefix = self.module_path.to_string();
        for ns in &self.namespace_stack {
            prefix = format!("{}::{}", prefix, ns);
        }
        prefix
    }
}

fn traverse_node(node: TSNode, ctx: &mut Context) {
    match node.kind() {
        "class_specifier" => visit_class(node, ctx),
        "struct_specifier" => visit_struct(node, ctx),
        "namespace_definition" => visit_namespace(node, ctx),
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

fn visit_class(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("anonymous")
        .to_string();

    if name == "anonymous" {
        return;
    }

    let prefix = ctx.full_prefix();
    let component_id = format!("{}::{}", prefix, name);
    let docstring = get_comment(node, ctx.content);
    let bases = extract_base_classes(node, ctx.content);

    let class_node = Node {
        id: component_id.clone(),
        name: name.clone(),
        component_type: "class".to_string(),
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
        node_type: Some("class".to_string()),
        base_classes: bases,
        class_name: ctx.current_class.clone(),
        display_name: Some(format!("class {}", name)),
        component_id: Some(component_id),
    };
    ctx.nodes.push(class_node);

    let prev = ctx.current_class.take();
    ctx.current_class = Some(name);

    if let Some(body) = node.child_by_field_name("body") {
        visit_children(body, ctx);
    }

    ctx.current_class = prev;
}

fn visit_struct(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("anonymous")
        .to_string();

    if name == "anonymous" {
        return;
    }

    let prefix = ctx.full_prefix();
    let component_id = format!("{}::{}", prefix, name);
    let docstring = get_comment(node, ctx.content);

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
        base_classes: extract_base_classes(node, ctx.content),
        class_name: ctx.current_class.clone(),
        display_name: Some(format!("struct {}", name)),
        component_id: Some(component_id),
    };
    ctx.nodes.push(struct_node);

    let prev = ctx.current_class.take();
    ctx.current_class = Some(name);

    if let Some(body) = node.child_by_field_name("body") {
        visit_children(body, ctx);
    }

    ctx.current_class = prev;
}

fn visit_namespace(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("anonymous")
        .to_string();

    ctx.namespace_stack.push(name);

    if let Some(body) = node.child_by_field_name("body") {
        visit_children(body, ctx);
    }

    ctx.namespace_stack.pop();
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

    let prefix = ctx.full_prefix();
    let is_method = ctx.current_class.is_some();
    let component_id = if let Some(ref class_name) = ctx.current_class {
        format!("{}::{}::{}", prefix, class_name, name)
    } else {
        format!("{}::{}", prefix, name)
    };

    let docstring = get_comment(node, ctx.content);
    let is_destructor = name.starts_with('~');
    let is_constructor = ctx.current_class.as_ref().map_or(false, |c| c == &name);

    let comp_type = if is_destructor {
        "destructor"
    } else if is_constructor {
        "constructor"
    } else if is_method {
        "method"
    } else {
        "function"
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
        class_name: ctx.current_class.clone(),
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
                "std",
                "cout",
                "cerr",
                "endl",
                "printf",
                "fprintf",
                "sprintf",
                "malloc",
                "free",
                "new",
                "delete",
                "sizeof",
                "typeid",
                "dynamic_cast",
                "static_cast",
                "make_shared",
                "make_unique",
                "move",
                "forward",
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
        "identifier" | "field_identifier" | "destructor_name" => node
            .utf8_text(content.as_bytes())
            .ok()
            .map(|s| s.to_string()),
        "function_declarator" => node
            .child_by_field_name("declarator")
            .and_then(|d| extract_function_name(d, content)),
        "qualified_identifier" | "scoped_identifier" => {
            // Namespace::Class::method → method
            let last = (0..node.child_count()).rev().find_map(|i| {
                node.child(i)
                    .filter(|c| c.kind() == "identifier" || c.kind() == "destructor_name")
            });
            last.and_then(|n| n.utf8_text(content.as_bytes()).ok())
                .map(|s| s.to_string())
        }
        "reference_declarator" | "pointer_declarator" => node
            .child_by_field_name("declarator")
            .and_then(|d| extract_function_name(d, content)),
        "operator_name" => node
            .utf8_text(content.as_bytes())
            .ok()
            .map(|s| s.to_string()),
        _ => None,
    }
}

fn extract_parameters(node: TSNode, content: &str) -> Vec<String> {
    let mut params = Vec::new();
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
                    if child.kind() == "parameter_declaration"
                        || child.kind() == "optional_parameter_declaration"
                    {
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

fn extract_call_name(node: TSNode, content: &str) -> Option<String> {
    match node.kind() {
        "identifier" | "field_identifier" => node
            .utf8_text(content.as_bytes())
            .ok()
            .map(|s| s.to_string()),
        "field_expression" => node
            .child_by_field_name("field")
            .and_then(|f| f.utf8_text(content.as_bytes()).ok())
            .map(|s| s.to_string()),
        "qualified_identifier" | "scoped_identifier" => {
            let last = (0..node.child_count())
                .rev()
                .find_map(|i| node.child(i).filter(|c| c.kind() == "identifier"));
            last.and_then(|n| n.utf8_text(content.as_bytes()).ok())
                .map(|s| s.to_string())
        }
        _ => None,
    }
}

fn extract_base_classes(node: TSNode, content: &str) -> Option<Vec<String>> {
    let mut bases = Vec::new();
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if child.kind() == "base_class_clause" {
                for j in 0..child.child_count() {
                    if let Some(base) = child.child(j) {
                        if base.kind() == "type_identifier" || base.kind() == "qualified_identifier"
                        {
                            if let Ok(text) = base.utf8_text(content.as_bytes()) {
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

fn get_comment(node: TSNode, content: &str) -> String {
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
    let prefix = ctx.full_prefix();
    if let Some(ref class_name) = ctx.current_class {
        if let Some(ref func_name) = ctx.current_function {
            Some(format!("{}::{}::{}", prefix, class_name, func_name))
        } else {
            Some(format!("{}::{}", prefix, class_name))
        }
    } else if let Some(ref func_name) = ctx.current_function {
        Some(format!("{}::{}", prefix, func_name))
    } else {
        None
    }
}
