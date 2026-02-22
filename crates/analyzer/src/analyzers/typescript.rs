use crate::models::{CallRelationship, Node};
use std::collections::HashSet;
use tree_sitter::{Node as TSNode, Parser};

/// Analyze a TypeScript / TSX file, extracting classes, interfaces, functions,
/// methods, and call relationships.
///
/// Supports modern TypeScript including:
///   - TypeScript 5.x+ syntax (via tree-sitter-typescript grammar)
///   - Interfaces, type aliases, enums
///   - Decorators (Angular, NestJS)
///   - Generic type parameters
///   - Abstract classes and methods
///   - Module declarations / namespaces
pub fn analyze_typescript_file(
    relative_path: &str,
    content: &str,
) -> anyhow::Result<(Vec<Node>, Vec<CallRelationship>)> {
    let mut parser = Parser::new();
    let language = if relative_path.ends_with(".tsx") {
        tree_sitter_typescript::LANGUAGE_TSX
    } else {
        tree_sitter_typescript::LANGUAGE_TYPESCRIPT
    };
    parser.set_language(&language.into())?;

    let tree = parser
        .parse(content, None)
        .ok_or_else(|| anyhow::anyhow!("Failed to parse TypeScript code"))?;

    let mut nodes = Vec::new();
    let mut relationships = Vec::new();
    let module_path = strip_extension(relative_path);

    let mut ctx = Context {
        content,
        relative_path,
        module_path: &module_path,
        nodes: &mut nodes,
        relationships: &mut relationships,
        current_class: None,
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
    current_class: Option<String>,
    current_function: Option<String>,
}

fn strip_extension(path: &str) -> String {
    let mut module = path.replace('/', ".").replace('\\', ".");
    for ext in &[".ts", ".tsx", ".d.ts"] {
        if module.ends_with(ext) {
            module = module[..module.len() - ext.len()].to_string();
            break;
        }
    }
    module
}

fn traverse_node(node: TSNode, ctx: &mut Context) {
    match node.kind() {
        "class_declaration" | "abstract_class_declaration" => visit_class(node, ctx),
        "interface_declaration" => visit_interface(node, ctx),
        "function_declaration" | "generator_function_declaration" => visit_function(node, ctx),
        "method_definition" | "public_field_definition" => visit_method(node, ctx),
        "lexical_declaration" | "variable_declaration" => visit_variable_declaration(node, ctx),
        "export_statement" => visit_children(node, ctx),
        "enum_declaration" => visit_enum(node, ctx),
        "type_alias_declaration" => { /* skip type-only declarations */ }
        "call_expression" | "new_expression" => visit_call(node, ctx),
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
        .unwrap_or("AnonymousClass")
        .to_string();

    let component_id = format!("{}.{}", ctx.module_path, name);
    let docstring = get_preceding_comment(node, ctx.content);
    let is_abstract = node.kind() == "abstract_class_declaration";

    let comp_type = if is_abstract {
        "abstract_class"
    } else {
        "class"
    };

    let class_node = Node {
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
        base_classes: extract_heritage(node, ctx.content),
        class_name: None,
        display_name: Some(format!("{} {}", comp_type, name)),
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

fn visit_interface(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("AnonymousInterface")
        .to_string();

    let component_id = format!("{}.{}", ctx.module_path, name);
    let docstring = get_preceding_comment(node, ctx.content);

    let iface_node = Node {
        id: component_id.clone(),
        name: name.clone(),
        component_type: "interface".to_string(),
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
        node_type: Some("interface".to_string()),
        base_classes: extract_heritage(node, ctx.content),
        class_name: None,
        display_name: Some(format!("interface {}", name)),
        component_id: Some(component_id),
    };
    ctx.nodes.push(iface_node);
}

fn visit_enum(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("AnonymousEnum")
        .to_string();

    let component_id = format!("{}.{}", ctx.module_path, name);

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
        has_docstring: false,
        docstring: String::new(),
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
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("anonymous")
        .to_string();

    if ctx.current_function.is_some() {
        if let Some(body) = node.child_by_field_name("body") {
            visit_children(body, ctx);
        }
        return;
    }

    let component_id = format!("{}.{}", ctx.module_path, name);
    let docstring = get_preceding_comment(node, ctx.content);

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

fn visit_method(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("anonymous")
        .to_string();

    let class_name = ctx.current_class.clone().unwrap_or_default();
    let component_id = if class_name.is_empty() {
        format!("{}.{}", ctx.module_path, name)
    } else {
        format!("{}.{}.{}", ctx.module_path, class_name, name)
    };

    let docstring = get_preceding_comment(node, ctx.content);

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
        class_name: ctx.current_class.clone(),
        display_name: Some(format!("method {}", name)),
        component_id: Some(component_id.clone()),
    };
    ctx.nodes.push(method_node);

    let prev = ctx.current_function.take();
    ctx.current_function = Some(name);

    if let Some(body) = node.child_by_field_name("body") {
        visit_children(body, ctx);
    }

    ctx.current_function = prev;
}

fn visit_variable_declaration(node: TSNode, ctx: &mut Context) {
    for i in 0..node.child_count() {
        if let Some(declarator) = node.child(i) {
            if declarator.kind() == "variable_declarator" {
                let name = declarator
                    .child_by_field_name("name")
                    .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
                    .unwrap_or("")
                    .to_string();

                let value = declarator.child_by_field_name("value");
                if let Some(val) = value {
                    if (val.kind() == "arrow_function" || val.kind() == "function")
                        && ctx.current_function.is_none()
                        && !name.is_empty()
                    {
                        let component_id = format!("{}.{}", ctx.module_path, name);
                        let docstring = get_preceding_comment(node, ctx.content);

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
                            parameters: Some(extract_parameters(val, ctx.content)),
                            node_type: Some("function".to_string()),
                            base_classes: None,
                            class_name: None,
                            display_name: Some(format!("function {}", name)),
                            component_id: Some(component_id.clone()),
                        };
                        ctx.nodes.push(func_node);

                        let prev = ctx.current_function.take();
                        ctx.current_function = Some(name);

                        if let Some(body) = val.child_by_field_name("body") {
                            visit_children(body, ctx);
                        }

                        ctx.current_function = prev;
                        return;
                    }
                }
            }
        }
    }

    visit_children(node, ctx);
}

fn visit_call(node: TSNode, ctx: &mut Context) {
    if let Some(func_node) = node.child_by_field_name("function") {
        if let Some(call_name) = extract_call_name(func_node, ctx.content) {
            let builtins: HashSet<&str> = [
                "console",
                "log",
                "warn",
                "error",
                "info",
                "parseInt",
                "parseFloat",
                "isNaN",
                "setTimeout",
                "setInterval",
                "clearTimeout",
                "clearInterval",
                "JSON",
                "parse",
                "stringify",
                "Math",
                "Date",
                "Object",
                "Array",
                "String",
                "Number",
                "Boolean",
                "Map",
                "Set",
                "WeakMap",
                "WeakSet",
                "Promise",
                "Symbol",
                "require",
                "import",
                "fetch",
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
    let params_node = node.child_by_field_name("parameters").or_else(|| {
        (0..node.child_count())
            .find_map(|i| node.child(i).filter(|c| c.kind() == "formal_parameters"))
    });

    if let Some(pn) = params_node {
        for i in 0..pn.child_count() {
            if let Some(child) = pn.child(i) {
                match child.kind() {
                    "identifier" | "required_parameter" | "optional_parameter" => {
                        // For typed params, extract just the name
                        let name_node = child
                            .child_by_field_name("pattern")
                            .or_else(|| child.child_by_field_name("name"))
                            .unwrap_or(child);
                        if let Ok(text) = name_node.utf8_text(content.as_bytes()) {
                            params.push(text.to_string());
                        }
                    }
                    "rest_pattern" => {
                        if let Some(inner) = child.child(1) {
                            if let Ok(text) = inner.utf8_text(content.as_bytes()) {
                                params.push(format!("...{}", text));
                            }
                        }
                    }
                    _ => {}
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
        "member_expression" | "property_access_expression" => node
            .child_by_field_name("property")
            .or_else(|| node.child_by_field_name("name"))
            .and_then(|p| p.utf8_text(content.as_bytes()).ok())
            .map(|s| s.to_string()),
        _ => None,
    }
}

fn extract_heritage(node: TSNode, content: &str) -> Option<Vec<String>> {
    let mut bases = Vec::new();
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if child.kind() == "class_heritage"
                || child.kind() == "extends_clause"
                || child.kind() == "implements_clause"
                || child.kind() == "extends_type_clause"
            {
                for j in 0..child.child_count() {
                    if let Some(type_node) = child.child(j) {
                        if type_node.kind() == "identifier" || type_node.kind() == "type_identifier"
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

fn get_preceding_comment(node: TSNode, content: &str) -> String {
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
    if let Some(ref class_name) = ctx.current_class {
        if let Some(ref func_name) = ctx.current_function {
            Some(format!("{}.{}.{}", ctx.module_path, class_name, func_name))
        } else {
            Some(format!("{}.{}", ctx.module_path, class_name))
        }
    } else if let Some(ref func_name) = ctx.current_function {
        Some(format!("{}.{}", ctx.module_path, func_name))
    } else {
        None
    }
}
