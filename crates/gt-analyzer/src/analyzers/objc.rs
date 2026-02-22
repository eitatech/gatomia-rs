use crate::models::{CallRelationship, Node};
use std::collections::HashSet;
use tree_sitter::{Node as TSNode, Parser};

/// Objective-C analyzer: @interface/@implementation, @protocol, categories,
/// instance/class methods (+/-), message sending, C functions.
pub fn analyze_objc_file(
    relative_path: &str,
    content: &str,
) -> anyhow::Result<(Vec<Node>, Vec<CallRelationship>)> {
    let mut parser = Parser::new();
    let language = tree_sitter_objc::LANGUAGE;
    parser.set_language(&language.into())?;

    let tree = parser
        .parse(content, None)
        .ok_or_else(|| anyhow::anyhow!("Failed to parse Objective-C code"))?;

    let mut nodes = Vec::new();
    let mut relationships = Vec::new();
    let module_path = relative_path
        .replace('/', ".")
        .replace('\\', ".")
        .trim_end_matches(".m")
        .trim_end_matches(".h")
        .to_string();

    let mut ctx = Ctx {
        content,
        relative_path,
        module_path: &module_path,
        nodes: &mut nodes,
        relationships: &mut relationships,
        current_class: None,
        current_function: None,
    };
    traverse(tree.root_node(), &mut ctx);
    Ok((nodes, relationships))
}

struct Ctx<'a, 'b> {
    content: &'a str,
    relative_path: &'a str,
    module_path: &'a str,
    nodes: &'b mut Vec<Node>,
    relationships: &'b mut Vec<CallRelationship>,
    current_class: Option<String>,
    current_function: Option<String>,
}

fn traverse(node: TSNode, ctx: &mut Ctx) {
    match node.kind() {
        "class_interface" | "class_implementation" => visit_class(node, ctx),
        "protocol_declaration" => visit_protocol(node, ctx),
        "category_interface" | "category_implementation" => visit_category(node, ctx),
        "method_definition" | "method_declaration" => visit_method(node, ctx),
        "function_definition" => visit_func(node, ctx),
        "message_expression" => visit_msg(node, ctx),
        "call_expression" => visit_call(node, ctx),
        _ => children(node, ctx),
    }
}

fn children(node: TSNode, ctx: &mut Ctx) {
    for i in 0..node.child_count() {
        if let Some(c) = node.child(i) {
            traverse(c, ctx);
        }
    }
}

fn visit_class(node: TSNode, ctx: &mut Ctx) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .or_else(|| {
            // Fallback: search for first identifier
            for i in 0..node.child_count() {
                let c = node.child(i)?;
                if c.kind() == "identifier" {
                    return c.utf8_text(ctx.content.as_bytes()).ok();
                }
            }
            None
        })
        .unwrap_or("Anon")
        .to_string();
    let id = format!("{}.{}", ctx.module_path, name);
    let doc = get_comment(node, ctx.content);
    let sc = node
        .child_by_field_name("superclass")
        .and_then(|s| s.utf8_text(ctx.content.as_bytes()).ok())
        .map(|s| vec![s.to_string()]);

    if node.kind() == "class_interface" {
        ctx.nodes.push(Node {
            id: id.clone(),
            name: name.clone(),
            component_type: "class".into(),
            file_path: ctx.relative_path.into(),
            relative_path: ctx.relative_path.into(),
            depends_on: HashSet::new(),
            source_code: Some(node.utf8_text(ctx.content.as_bytes()).unwrap_or("").into()),
            start_line: node.start_position().row + 1,
            end_line: node.end_position().row + 1,
            has_docstring: !doc.is_empty(),
            docstring: doc,
            parameters: None,
            node_type: Some("class".into()),
            base_classes: sc,
            class_name: None,
            display_name: Some(format!("@interface {}", name)),
            component_id: Some(id),
        });
    }
    let prev = ctx.current_class.take();
    ctx.current_class = Some(name);
    children(node, ctx);
    ctx.current_class = prev;
}

fn visit_protocol(node: TSNode, ctx: &mut Ctx) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .or_else(|| {
            for i in 0..node.child_count() {
                let c = node.child(i)?;
                if c.kind() == "identifier" {
                    return c.utf8_text(ctx.content.as_bytes()).ok();
                }
            }
            None
        })
        .unwrap_or("Anon")
        .to_string();
    let id = format!("{}.{}", ctx.module_path, name);
    let doc = get_comment(node, ctx.content);
    ctx.nodes.push(Node {
        id: id.clone(),
        name: name.clone(),
        component_type: "protocol".into(),
        file_path: ctx.relative_path.into(),
        relative_path: ctx.relative_path.into(),
        depends_on: HashSet::new(),
        source_code: Some(node.utf8_text(ctx.content.as_bytes()).unwrap_or("").into()),
        start_line: node.start_position().row + 1,
        end_line: node.end_position().row + 1,
        has_docstring: !doc.is_empty(),
        docstring: doc,
        parameters: None,
        node_type: Some("protocol".into()),
        base_classes: None,
        class_name: None,
        display_name: Some(format!("@protocol {}", name)),
        component_id: Some(id),
    });
    let prev = ctx.current_class.take();
    ctx.current_class = Some(name);
    children(node, ctx);
    ctx.current_class = prev;
}

fn visit_category(node: TSNode, ctx: &mut Ctx) {
    let cls = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("Unknown")
        .to_string();
    let prev = ctx.current_class.take();
    ctx.current_class = Some(cls);
    children(node, ctx);
    ctx.current_class = prev;
}

fn visit_method(node: TSNode, ctx: &mut Ctx) {
    let mut full_sel = String::new();
    for i in 0..node.child_count() {
        if let Some(c) = node.child(i) {
            let k = c.kind();
            if k == "identifier" || k == "selector_part" {
                if let Ok(text) = c.utf8_text(ctx.content.as_bytes()) {
                    full_sel.push_str(text.trim());
                }
            } else if k == "method_parameter" || k == ":" {
                full_sel.push(':');
            }
        }
    }

    let sel = if !full_sel.is_empty() {
        full_sel
    } else {
        node.child_by_field_name("selector")
            .and_then(|s| {
                s.utf8_text(ctx.content.as_bytes())
                    .ok()
                    .map(|s| s.to_string())
            })
            .or_else(|| {
                // Last resort traversal
                fn find_sel(n: TSNode, content: &str) -> Option<String> {
                    let k = n.kind();
                    if k == "selector" || k == "selector_part" || k == "identifier" {
                        if let Ok(t) = n.utf8_text(content.as_bytes()) {
                            let trimmed = t.trim();
                            if !trimmed.is_empty()
                                && trimmed != ":"
                                && trimmed != "-"
                                && trimmed != "+"
                            {
                                return Some(trimmed.to_string());
                            }
                        }
                    }
                    for i in 0..n.child_count() {
                        if let Some(c) = n.child(i) {
                            if let Some(res) = find_sel(c, content) {
                                return Some(res);
                            }
                        }
                    }
                    None
                }
                find_sel(node, ctx.content)
            })
            .unwrap_or_else(|| "unknown".to_string())
    };

    let name = sel.clone();
    let cls = ctx.current_class.clone().unwrap_or_default();
    let id = if cls.is_empty() {
        format!("{}.{}", ctx.module_path, name)
    } else {
        format!("{}.{}.{}", ctx.module_path, cls, name)
    };
    let doc = get_comment(node, ctx.content);
    let is_class = node
        .utf8_text(ctx.content.as_bytes())
        .map(|s| s.trim_start().starts_with('+'))
        .unwrap_or(false);
    let ct = if is_class { "class_method" } else { "method" };

    ctx.nodes.push(Node {
        id: id.clone(),
        name: name.clone(),
        component_type: ct.into(),
        file_path: ctx.relative_path.into(),
        relative_path: ctx.relative_path.into(),
        depends_on: HashSet::new(),
        source_code: Some(node.utf8_text(ctx.content.as_bytes()).unwrap_or("").into()),
        start_line: node.start_position().row + 1,
        end_line: node.end_position().row + 1,
        has_docstring: !doc.is_empty(),
        docstring: doc,
        parameters: None,
        node_type: Some(ct.into()),
        base_classes: None,
        class_name: ctx.current_class.clone(),
        display_name: Some(format!("{} {}", if is_class { "+" } else { "-" }, sel)),
        component_id: Some(id),
    });
    let prev = ctx.current_function.take();
    ctx.current_function = Some(name);
    children(node, ctx);
    ctx.current_function = prev;
}

fn visit_func(node: TSNode, ctx: &mut Ctx) {
    let name = node
        .child_by_field_name("declarator")
        .and_then(|d| get_func_name(d, ctx.content))
        .unwrap_or_else(|| "anonymous".into());
    let id = format!("{}.{}", ctx.module_path, name);
    let doc = get_comment(node, ctx.content);
    ctx.nodes.push(Node {
        id: id.clone(),
        name: name.clone(),
        component_type: "function".into(),
        file_path: ctx.relative_path.into(),
        relative_path: ctx.relative_path.into(),
        depends_on: HashSet::new(),
        source_code: Some(node.utf8_text(ctx.content.as_bytes()).unwrap_or("").into()),
        start_line: node.start_position().row + 1,
        end_line: node.end_position().row + 1,
        has_docstring: !doc.is_empty(),
        docstring: doc,
        parameters: None,
        node_type: Some("function".into()),
        base_classes: None,
        class_name: None,
        display_name: Some(format!("function {}", name)),
        component_id: Some(id),
    });
    let prev = ctx.current_function.take();
    ctx.current_function = Some(name);
    if let Some(body) = node.child_by_field_name("body") {
        children(body, ctx);
    }
    ctx.current_function = prev;
}

fn visit_msg(node: TSNode, ctx: &mut Ctx) {
    if let Some(sel) = node.child_by_field_name("selector") {
        if let Ok(n) = sel.utf8_text(ctx.content.as_bytes()) {
            let call = n.trim_end_matches(':').to_string();
            let skip: HashSet<&str> = [
                "alloc",
                "init",
                "new",
                "copy",
                "retain",
                "release",
                "autorelease",
                "dealloc",
                "description",
                "class",
                "superclass",
                "NSLog",
            ]
            .into();
            if !skip.contains(call.as_str()) {
                if let Some(caller) = caller_id(ctx) {
                    ctx.relationships.push(CallRelationship {
                        caller,
                        callee: call,
                        call_line: Some(node.start_position().row + 1),
                        is_resolved: false,
                    });
                }
            }
        }
    }
    children(node, ctx);
}

fn visit_call(node: TSNode, ctx: &mut Ctx) {
    if let Some(f) = node.child_by_field_name("function") {
        if let Some(name) = get_func_name(f, ctx.content) {
            if let Some(caller) = caller_id(ctx) {
                ctx.relationships.push(CallRelationship {
                    caller,
                    callee: name,
                    call_line: Some(node.start_position().row + 1),
                    is_resolved: false,
                });
            }
        }
    }
    children(node, ctx);
}

fn get_func_name(node: TSNode, content: &str) -> Option<String> {
    match node.kind() {
        "identifier" => node
            .utf8_text(content.as_bytes())
            .ok()
            .map(|s| s.to_string()),
        "function_declarator" => node
            .child_by_field_name("declarator")
            .and_then(|d| get_func_name(d, content)),
        _ => None,
    }
}

fn get_comment(node: TSNode, content: &str) -> String {
    node.prev_sibling()
        .filter(|p| p.kind() == "comment")
        .and_then(|p| p.utf8_text(content.as_bytes()).ok())
        .map(|t| {
            t.trim_start_matches("/**")
                .trim_start_matches("/*")
                .trim_start_matches("//")
                .trim_end_matches("*/")
                .trim()
                .to_string()
        })
        .unwrap_or_default()
}

fn caller_id(ctx: &Ctx) -> Option<String> {
    if let Some(ref cls) = ctx.current_class {
        if let Some(ref f) = ctx.current_function {
            Some(format!("{}.{}.{}", ctx.module_path, cls, f))
        } else {
            Some(format!("{}.{}", ctx.module_path, cls))
        }
    } else {
        ctx.current_function
            .as_ref()
            .map(|f| format!("{}.{}", ctx.module_path, f))
    }
}
