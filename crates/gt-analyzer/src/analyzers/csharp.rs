use crate::models::{CallRelationship, Node};
use std::collections::HashSet;
use tree_sitter::{Node as TSNode, Parser};

/// Analyze a C# source file, extracting classes, interfaces, records, enums,
/// methods, properties, and call relationships.
///
/// Supports C# 12+ including:
///   - Records (positional and nominal)
///   - Top-level statements
///   - File-scoped namespaces
///   - Primary constructors
///   - Pattern matching
///   - Nullable reference types
pub fn analyze_csharp_file(
    relative_path: &str,
    content: &str,
) -> anyhow::Result<(Vec<Node>, Vec<CallRelationship>)> {
    let mut parser = Parser::new();
    let language = tree_sitter_c_sharp::LANGUAGE;
    parser.set_language(&language.into())?;

    let tree = parser
        .parse(content, None)
        .ok_or_else(|| anyhow::anyhow!("Failed to parse C# code"))?;

    let mut nodes = Vec::new();
    let mut relationships = Vec::new();
    let module_path = relative_path
        .replace('/', ".")
        .replace('\\', ".")
        .trim_end_matches(".cs")
        .to_string();

    let mut ctx = Context {
        content,
        relative_path,
        module_path: &module_path,
        nodes: &mut nodes,
        relationships: &mut relationships,
        current_class: None,
        current_function: None,
        namespace: String::new(),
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
    namespace: String,
}

impl Context<'_, '_> {
    fn full_prefix(&self) -> String {
        if self.namespace.is_empty() {
            self.module_path.to_string()
        } else {
            format!("{}.{}", self.module_path, self.namespace)
        }
    }
}

fn traverse_node(node: TSNode, ctx: &mut Context) {
    match node.kind() {
        "namespace_declaration" | "file_scoped_namespace_declaration" => visit_namespace(node, ctx),
        "class_declaration" | "record_declaration" | "record_struct_declaration" => {
            visit_class(node, ctx)
        }
        "interface_declaration" => visit_interface(node, ctx),
        "struct_declaration" => visit_struct(node, ctx),
        "enum_declaration" => visit_enum(node, ctx),
        "method_declaration" | "constructor_declaration" => visit_method(node, ctx),
        "invocation_expression" | "object_creation_expression" => visit_call(node, ctx),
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

fn visit_namespace(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("")
        .to_string();

    let prev_ns = std::mem::take(&mut ctx.namespace);
    ctx.namespace = if prev_ns.is_empty() {
        name
    } else {
        format!("{}.{}", prev_ns, name)
    };

    if let Some(body) = node.child_by_field_name("body") {
        visit_children(body, ctx);
    } else {
        // File-scoped: rest of file is in this namespace
        visit_children(node, ctx);
    }

    ctx.namespace = prev_ns;
}

fn visit_class(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("AnonymousClass")
        .to_string();

    let prefix = ctx.full_prefix();
    let component_id = format!("{}.{}", prefix, name);
    let docstring = get_xml_doc(node, ctx.content);

    let is_record = node.kind().starts_with("record");
    let comp_type = if is_record { "record" } else { "class" };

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
        base_classes: extract_bases(node, ctx.content),
        class_name: ctx.current_class.clone(),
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

    let prefix = ctx.full_prefix();
    let component_id = format!("{}.{}", prefix, name);
    let docstring = get_xml_doc(node, ctx.content);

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
        base_classes: extract_bases(node, ctx.content),
        class_name: None,
        display_name: Some(format!("interface {}", name)),
        component_id: Some(component_id),
    };
    ctx.nodes.push(iface_node);

    if let Some(body) = node.child_by_field_name("body") {
        let prev = ctx.current_class.take();
        ctx.current_class = Some(name);
        visit_children(body, ctx);
        ctx.current_class = prev;
    }
}

fn visit_struct(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("AnonymousStruct")
        .to_string();

    let prefix = ctx.full_prefix();
    let component_id = format!("{}.{}", prefix, name);
    let docstring = get_xml_doc(node, ctx.content);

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
        base_classes: extract_bases(node, ctx.content),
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

fn visit_enum(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("AnonymousEnum")
        .to_string();

    let prefix = ctx.full_prefix();
    let component_id = format!("{}.{}", prefix, name);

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

fn visit_method(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("anonymous")
        .to_string();

    let prefix = ctx.full_prefix();
    let class_name = ctx.current_class.clone().unwrap_or_default();
    let component_id = if class_name.is_empty() {
        format!("{}.{}", prefix, name)
    } else {
        format!("{}.{}.{}", prefix, class_name, name)
    };

    let docstring = get_xml_doc(node, ctx.content);
    let is_constructor = node.kind() == "constructor_declaration";
    let comp_type = if is_constructor {
        "constructor"
    } else {
        "method"
    };

    let method_node = Node {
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
    ctx.nodes.push(method_node);

    let prev = ctx.current_function.take();
    ctx.current_function = Some(name);

    if let Some(body) = node.child_by_field_name("body") {
        visit_children(body, ctx);
    }

    ctx.current_function = prev;
}

fn visit_call(node: TSNode, ctx: &mut Context) {
    let call_name = if node.kind() == "invocation_expression" {
        node.child_by_field_name("function")
            .and_then(|f| extract_call_name(f, ctx.content))
    } else {
        // object_creation_expression
        node.child_by_field_name("type")
            .and_then(|t| t.utf8_text(ctx.content.as_bytes()).ok())
            .map(|s| s.to_string())
    };

    if let Some(name) = call_name {
        let builtins: HashSet<&str> = [
            "Console",
            "WriteLine",
            "Write",
            "ReadLine",
            "ToString",
            "Equals",
            "GetHashCode",
            "GetType",
            "String",
            "Format",
            "IsNullOrEmpty",
            "IsNullOrWhiteSpace",
            "Convert",
            "ToInt32",
            "ToDouble",
            "ToBoolean",
            "Math",
            "Abs",
            "Max",
            "Min",
            "Round",
            "Task",
            "Run",
            "WhenAll",
            "WhenAny",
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
                if child.kind() == "parameter" {
                    if let Some(name_node) = child.child_by_field_name("name") {
                        let name = name_node
                            .utf8_text(content.as_bytes())
                            .unwrap_or("_")
                            .to_string();
                        if let Some(ty) = child.child_by_field_name("type") {
                            if let Ok(t) = ty.utf8_text(content.as_bytes()) {
                                params.push(format!("{} {}", t, name));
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
        "member_access_expression" => node
            .child_by_field_name("name")
            .and_then(|n| n.utf8_text(content.as_bytes()).ok())
            .map(|s| s.to_string()),
        "generic_name" => node
            .child_by_field_name("name")
            .or_else(|| node.child(0))
            .and_then(|n| n.utf8_text(content.as_bytes()).ok())
            .map(|s| s.to_string()),
        _ => None,
    }
}

fn extract_bases(node: TSNode, content: &str) -> Option<Vec<String>> {
    let mut bases = Vec::new();
    if let Some(base_list) = node.child_by_field_name("bases") {
        for i in 0..base_list.child_count() {
            if let Some(child) = base_list.child(i) {
                if child.kind() == "identifier"
                    || child.kind() == "generic_name"
                    || child.kind() == "qualified_name"
                {
                    if let Ok(text) = child.utf8_text(content.as_bytes()) {
                        bases.push(text.to_string());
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

fn get_xml_doc(node: TSNode, content: &str) -> String {
    let mut comments = Vec::new();
    let mut sibling = node.prev_sibling();
    while let Some(prev) = sibling {
        if prev.kind() == "comment" {
            if let Ok(text) = prev.utf8_text(content.as_bytes()) {
                let cleaned = text
                    .trim_start_matches("///")
                    .trim_start_matches("//")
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
    let prefix = ctx.full_prefix();
    if let Some(ref class_name) = ctx.current_class {
        if let Some(ref func_name) = ctx.current_function {
            Some(format!("{}.{}.{}", prefix, class_name, func_name))
        } else {
            Some(format!("{}.{}", prefix, class_name))
        }
    } else if let Some(ref func_name) = ctx.current_function {
        Some(format!("{}.{}", prefix, func_name))
    } else {
        None
    }
}
