use crate::models::{CallRelationship, Node};
use std::collections::HashSet;
use tree_sitter::{Node as TSNode, Parser};

pub fn analyze_python_file(
    relative_path: &str,
    content: &str,
) -> anyhow::Result<(Vec<Node>, Vec<CallRelationship>)> {
    let mut parser = Parser::new();
    let language = tree_sitter_python::LANGUAGE;
    parser.set_language(&language.into())?;

    let tree = parser
        .parse(content, None)
        .ok_or_else(|| anyhow::anyhow!("Failed to parse Python code"))?;
    let root_node = tree.root_node();

    let mut nodes = Vec::new();
    let mut relationships = Vec::new();
    let mut module_path = relative_path.replace('/', ".").replace('\\', ".");
    if module_path.ends_with(".py") {
        module_path = module_path[..module_path.len() - 3].to_string();
    }

    let mut ctx = Context {
        content,
        relative_path,
        module_path: &module_path,
        nodes: &mut nodes,
        relationships: &mut relationships,
        current_class: None,
        current_function: None,
    };

    traverse_node(root_node, &mut ctx);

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
        "class_definition" => visit_class(node, ctx),
        "function_definition" | "async_function_definition" => visit_function(node, ctx),
        "call" => visit_call(node, ctx),
        _ => {
            for i in 0..node.child_count() {
                if let Some(child) = node.child(i) {
                    traverse_node(child, ctx);
                }
            }
        }
    }
}

fn visit_class(node: TSNode, ctx: &mut Context) {
    let name_node = node.child_by_field_name("name");
    let name = name_node
        .map(|n| n.utf8_text(ctx.content.as_bytes()).unwrap().to_string())
        .unwrap_or_else(|| "UnknownClass".to_string());

    let component_id = format!("{}.{}", ctx.module_path, name);

    let mut docstring = String::new();
    let body = node.child_by_field_name("body");
    if let Some(body_node) = body {
        if let Some(first_stmt) = body_node.child(0) {
            if first_stmt.kind() == "expression_statement" {
                if let Some(string_node) = first_stmt.child(0) {
                    if string_node.kind() == "string" {
                        docstring = string_node
                            .utf8_text(ctx.content.as_bytes())
                            .unwrap()
                            .to_string();
                        // Truncate quotes
                        if docstring.starts_with("\"\"\"") || docstring.starts_with("'''") {
                            docstring = docstring[3..docstring.len() - 3].to_string();
                        } else if docstring.starts_with('"') || docstring.starts_with('\'') {
                            docstring = docstring[1..docstring.len() - 1].to_string();
                        }
                    }
                }
            }
        }
    }

    let class_node = Node {
        id: component_id.clone(),
        name: name.clone(),
        component_type: "class".to_string(),
        file_path: ctx.relative_path.to_string(), // In context we just store relative_path here to avoid absolute local paths
        relative_path: ctx.relative_path.to_string(),
        depends_on: HashSet::new(),
        source_code: Some(node.utf8_text(ctx.content.as_bytes()).unwrap().to_string()),
        start_line: node.start_position().row + 1,
        end_line: node.end_position().row + 1,
        has_docstring: !docstring.is_empty(),
        docstring,
        parameters: None,
        node_type: Some("class".to_string()),
        base_classes: None,
        class_name: None,
        display_name: Some(format!("class {}", name)),
        component_id: Some(component_id),
    };

    ctx.nodes.push(class_node);

    let prev_class = ctx.current_class.take();
    ctx.current_class = Some(name);

    if let Some(body_node) = body {
        for i in 0..body_node.child_count() {
            if let Some(child) = body_node.child(i) {
                traverse_node(child, ctx);
            }
        }
    }

    ctx.current_class = prev_class;
}

fn visit_function(node: TSNode, ctx: &mut Context) {
    let name_node = node.child_by_field_name("name");
    let name = name_node
        .map(|n| n.utf8_text(ctx.content.as_bytes()).unwrap().to_string())
        .unwrap_or_else(|| "UnknownFunction".to_string());

    if name.starts_with("_test_") {
        return;
    }

    let mut component_id = format!("{}.{}", ctx.module_path, name);
    if let Some(ref class_name) = ctx.current_class {
        component_id = format!("{}.{}.{}", ctx.module_path, class_name, name);
    }

    let mut docstring = String::new();
    let body = node.child_by_field_name("body");
    if let Some(body_node) = body {
        if let Some(first_stmt) = body_node.child(0) {
            if first_stmt.kind() == "expression_statement" {
                if let Some(string_node) = first_stmt.child(0) {
                    if string_node.kind() == "string" {
                        docstring = string_node
                            .utf8_text(ctx.content.as_bytes())
                            .unwrap()
                            .to_string();
                        if docstring.starts_with("\"\"\"") || docstring.starts_with("'''") {
                            docstring = docstring[3..docstring.len() - 3].to_string();
                        } else if docstring.starts_with('"') || docstring.starts_with('\'') {
                            docstring = docstring[1..docstring.len() - 1].to_string();
                        }
                    }
                }
            }
        }
    }

    // Only inject top-level functions or methods into Nodes.
    let is_top_level = ctx.current_function.is_none();

    if is_top_level {
        let func_node = Node {
            id: component_id.clone(),
            name: name.clone(),
            component_type: if ctx.current_class.is_some() {
                "method".to_string()
            } else {
                "function".to_string()
            },
            file_path: ctx.relative_path.to_string(),
            relative_path: ctx.relative_path.to_string(),
            depends_on: HashSet::new(),
            source_code: Some(node.utf8_text(ctx.content.as_bytes()).unwrap().to_string()),
            start_line: node.start_position().row + 1,
            end_line: node.end_position().row + 1,
            has_docstring: !docstring.is_empty(),
            docstring,
            parameters: Some(extract_parameters(node, ctx.content)),
            node_type: Some(if ctx.current_class.is_some() {
                "method".to_string()
            } else {
                "function".to_string()
            }),
            base_classes: None,
            class_name: ctx.current_class.clone(),
            display_name: Some(format!("function {}", name)),
            component_id: Some(component_id.clone()),
        };
        ctx.nodes.push(func_node);
    }

    let prev_function = ctx.current_function.take();
    if is_top_level {
        ctx.current_function = Some(name.clone());
    }

    if let Some(body_node) = body {
        for i in 0..body_node.child_count() {
            if let Some(child) = body_node.child(i) {
                traverse_node(child, ctx);
            }
        }
    }

    ctx.current_function = prev_function;
}

fn visit_call(node: TSNode, ctx: &mut Context) {
    let func_node = node.child_by_field_name("function");
    if let Some(f_node) = func_node {
        if let Some(call_name) = extract_call_name(f_node, ctx.content) {
            let builtins = [
                "print",
                "len",
                "str",
                "int",
                "float",
                "bool",
                "list",
                "dict",
                "tuple",
                "set",
                "range",
                "enumerate",
                "zip",
                "isinstance",
                "hasattr",
                "getattr",
                "setattr",
                "open",
                "super",
                "__import__",
                "type",
                "object",
                "Exception",
                "ValueError",
                "TypeError",
                "KeyError",
                "IndexError",
                "AttributeError",
                "ImportError",
                "max",
                "min",
                "sum",
                "abs",
                "round",
                "sorted",
                "reversed",
                "filter",
                "map",
                "any",
                "all",
                "next",
                "iter",
                "callable",
                "repr",
                "format",
                "exec",
                "eval",
            ];

            let mut is_builtin = false;
            for builtin in builtins.iter() {
                if call_name == *builtin {
                    is_builtin = true;
                    break;
                }
            }

            if !is_builtin {
                if ctx.current_class.is_some() || ctx.current_function.is_some() {
                    let caller_id = if let Some(ref class_name) = ctx.current_class {
                        if let Some(ref func_name) = ctx.current_function {
                            format!("{}.{}.{}", ctx.module_path, class_name, func_name)
                        } else {
                            format!("{}.{}", ctx.module_path, class_name)
                        }
                    } else if let Some(ref func_name) = ctx.current_function {
                        format!("{}.{}", ctx.module_path, func_name)
                    } else {
                        "".to_string()
                    };

                    if !caller_id.is_empty() {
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
    }

    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            traverse_node(child, ctx);
        }
    }
}

fn extract_parameters(node: TSNode, content: &str) -> Vec<String> {
    let mut params = Vec::new();
    if let Some(params_node) = node.child_by_field_name("parameters") {
        for i in 0..params_node.child_count() {
            if let Some(child) = params_node.child(i) {
                if child.kind() == "identifier"
                    || child.kind() == "typed_parameter"
                    || child.kind() == "default_parameter"
                {
                    let mut name_node = child;
                    if child.kind() == "typed_parameter" || child.kind() == "default_parameter" {
                        if let Some(id_node) = child.child_by_field_name("name") {
                            name_node = id_node;
                        }
                    }
                    if let Ok(text) = name_node.utf8_text(content.as_bytes()) {
                        params.push(text.to_string());
                    }
                }
            }
        }
    }
    params
}

fn extract_call_name(node: TSNode, content: &str) -> Option<String> {
    if node.kind() == "identifier" {
        return node
            .utf8_text(content.as_bytes())
            .ok()
            .map(|s| s.to_string());
    } else if node.kind() == "attribute" {
        if let Some(attr) = node.child_by_field_name("attribute") {
            return attr
                .utf8_text(content.as_bytes())
                .ok()
                .map(|s| s.to_string());
        }
    }
    None
}
