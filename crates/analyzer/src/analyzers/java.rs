use crate::models::{CallRelationship, Node};
use std::collections::HashSet;
use tree_sitter::{Node as TSNode, Parser};

/// Analyze a Java source file, extracting classes, interfaces, enums,
/// methods, constructors, and call relationships.
///
/// Supports Java 21+ syntax including:
///   - Records, sealed classes
///   - Annotations
///   - Generics
///   - Inner / nested classes
///   - Static and instance methods
///   - Lambda expressions
pub fn analyze_java_file(
    relative_path: &str,
    content: &str,
) -> anyhow::Result<(Vec<Node>, Vec<CallRelationship>)> {
    let mut parser = Parser::new();
    let language = tree_sitter_java::LANGUAGE;
    parser.set_language(&language.into())?;

    let tree = parser
        .parse(content, None)
        .ok_or_else(|| anyhow::anyhow!("Failed to parse Java code"))?;

    let mut nodes = Vec::new();
    let mut relationships = Vec::new();
    let module_path = relative_path
        .replace('/', ".")
        .replace('\\', ".")
        .trim_end_matches(".java")
        .to_string();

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

fn traverse_node(node: TSNode, ctx: &mut Context) {
    match node.kind() {
        "class_declaration" | "record_declaration" => visit_class(node, ctx),
        "interface_declaration" => visit_interface(node, ctx),
        "enum_declaration" => visit_enum(node, ctx),
        "method_declaration" | "constructor_declaration" => visit_method(node, ctx),
        "method_invocation" | "object_creation_expression" => visit_call(node, ctx),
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

    let component_id = if let Some(ref outer) = ctx.current_class {
        format!("{}.{}.{}", ctx.module_path, outer, name)
    } else {
        format!("{}.{}", ctx.module_path, name)
    };

    let docstring = get_javadoc(node, ctx.content);
    let is_record = node.kind() == "record_declaration";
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
        base_classes: extract_supertypes(node, ctx.content),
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

    let component_id = format!("{}.{}", ctx.module_path, name);
    let docstring = get_javadoc(node, ctx.content);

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
        base_classes: extract_supertypes(node, ctx.content),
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

fn visit_enum(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("AnonymousEnum")
        .to_string();

    let component_id = format!("{}.{}", ctx.module_path, name);
    let docstring = get_javadoc(node, ctx.content);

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

    if let Some(body) = node.child_by_field_name("body") {
        let prev = ctx.current_class.take();
        ctx.current_class = Some(name);
        visit_children(body, ctx);
        ctx.current_class = prev;
    }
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

    let docstring = get_javadoc(node, ctx.content);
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
    let call_name = if node.kind() == "method_invocation" {
        node.child_by_field_name("name")
            .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
            .map(|s| s.to_string())
    } else {
        // object_creation_expression: new Foo()
        node.child_by_field_name("type")
            .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
            .map(|s| s.to_string())
    };

    if let Some(name) = call_name {
        let builtins: HashSet<&str> = [
            "println",
            "print",
            "printf",
            "toString",
            "equals",
            "hashCode",
            "getClass",
            "notify",
            "notifyAll",
            "wait",
            "clone",
            "finalize",
            "valueOf",
            "format",
            "compareTo",
            "length",
            "size",
            "isEmpty",
            "get",
            "set",
            "add",
            "remove",
            "contains",
            "put",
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
    // Also traverse object (receiver) for chained calls
    if let Some(obj) = node.child_by_field_name("object") {
        traverse_node(obj, ctx);
    }
}

// ───────────────────────────── Helpers ─────────────────────────────

fn extract_parameters(node: TSNode, content: &str) -> Vec<String> {
    let mut params = Vec::new();
    if let Some(pn) = node.child_by_field_name("parameters") {
        for i in 0..pn.child_count() {
            if let Some(child) = pn.child(i) {
                if child.kind() == "formal_parameter" || child.kind() == "spread_parameter" {
                    if let Some(name_node) = child.child_by_field_name("name") {
                        if let Ok(text) = name_node.utf8_text(content.as_bytes()) {
                            // Include type annotation
                            if let Some(type_node) = child.child_by_field_name("type") {
                                if let Ok(t) = type_node.utf8_text(content.as_bytes()) {
                                    params.push(format!("{} {}", t, text));
                                    continue;
                                }
                            }
                            params.push(text.to_string());
                        }
                    }
                }
            }
        }
    }
    params
}

fn extract_supertypes(node: TSNode, content: &str) -> Option<Vec<String>> {
    let mut bases = Vec::new();
    if let Some(sc) = node.child_by_field_name("superclass") {
        if let Ok(text) = sc.utf8_text(content.as_bytes()) {
            bases.push(text.to_string());
        }
    }
    // interfaces
    if let Some(interfaces) = node.child_by_field_name("interfaces") {
        for i in 0..interfaces.child_count() {
            if let Some(child) = interfaces.child(i) {
                if child.kind() == "type_identifier" || child.kind() == "generic_type" {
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

fn get_javadoc(node: TSNode, content: &str) -> String {
    if let Some(prev) = node.prev_sibling() {
        if prev.kind() == "block_comment" || prev.kind() == "line_comment" {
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
