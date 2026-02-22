use crate::models::{CallRelationship, Node};
use std::collections::HashSet;
use tree_sitter::{Node as TSNode, Parser};

/// Analyze a JavaScript / JSX file, extracting classes, functions, arrow functions,
/// methods, and call relationships.
///
/// Supports modern JS including:
///   - ES2024+ syntax (via tree-sitter-javascript grammar)
///   - Classes with methods, getters, setters, static methods
///   - Arrow functions, async functions, generators
///   - Export default / named exports
///   - JSX components (function-based)
///   - Destructured parameters
pub fn analyze_javascript_file(
    relative_path: &str,
    content: &str,
) -> anyhow::Result<(Vec<Node>, Vec<CallRelationship>)> {
    let mut parser = Parser::new();
    let language = tree_sitter_javascript::LANGUAGE;
    parser.set_language(&language.into())?;

    let tree = parser
        .parse(content, None)
        .ok_or_else(|| anyhow::anyhow!("Failed to parse JavaScript code"))?;

    let mut ctx = Context {
        content,
        relative_path,
        module_path: &strip_extension(relative_path, &["js", "jsx", "mjs", "cjs"]),
        nodes: &mut Vec::new(),
        relationships: &mut Vec::new(),
        current_class: None,
        current_function: None,
    };

    traverse_node(tree.root_node(), &mut ctx);

    Ok((ctx.nodes.clone(), ctx.relationships.clone()))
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

fn strip_extension(path: &str, extensions: &[&str]) -> String {
    let mut module = path.replace('/', ".").replace('\\', ".");
    for ext in extensions {
        let suffix = format!(".{}", ext);
        if module.ends_with(&suffix) {
            module = module[..module.len() - suffix.len()].to_string();
            break;
        }
    }
    module
}

fn traverse_node(node: TSNode, ctx: &mut Context) {
    match node.kind() {
        // Classes
        "class_declaration" | "class" => visit_class(node, ctx),
        // Functions
        "function_declaration" | "generator_function_declaration" => visit_function(node, ctx),
        // Methods inside classes
        "method_definition" => visit_method(node, ctx),
        // Arrow functions assigned to variables
        "lexical_declaration" | "variable_declaration" => visit_variable_declaration(node, ctx),
        // Exported declarations
        "export_statement" => visit_export(node, ctx),
        // Call expressions
        "call_expression" | "new_expression" => visit_call(node, ctx),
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
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("AnonymousClass")
        .to_string();

    let component_id = format!("{}.{}", ctx.module_path, name);

    // Extract JSDoc comment above (if any)
    let docstring = get_preceding_comment(node, ctx.content);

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
        base_classes: extract_superclass(node, ctx.content),
        class_name: None,
        display_name: Some(format!("class {}", name)),
        component_id: Some(component_id),
    };
    ctx.nodes.push(class_node);

    let prev_class = ctx.current_class.take();
    ctx.current_class = Some(name);

    // Traverse class body
    if let Some(body) = node.child_by_field_name("body") {
        for i in 0..body.child_count() {
            if let Some(child) = body.child(i) {
                traverse_node(child, ctx);
            }
        }
    }

    ctx.current_class = prev_class;
}

fn visit_function(node: TSNode, ctx: &mut Context) {
    let name = node
        .child_by_field_name("name")
        .and_then(|n| n.utf8_text(ctx.content.as_bytes()).ok())
        .unwrap_or("anonymous")
        .to_string();

    if ctx.current_function.is_some() {
        // Skip nested function declarations, just traverse body for calls
        if let Some(body) = node.child_by_field_name("body") {
            for i in 0..body.child_count() {
                if let Some(child) = body.child(i) {
                    traverse_node(child, ctx);
                }
            }
        }
        return;
    }

    let component_id = format!("{}.{}", ctx.module_path, name);
    let docstring = get_preceding_comment(node, ctx.content);
    let is_async = node_has_keyword(node, "async", ctx.content);
    let is_generator = node.kind() == "generator_function_declaration";

    let comp_type = if is_async {
        "async_function"
    } else if is_generator {
        "generator_function"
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
        class_name: None,
        display_name: Some(format!("function {}", name)),
        component_id: Some(component_id.clone()),
    };
    ctx.nodes.push(func_node);

    let prev = ctx.current_function.take();
    ctx.current_function = Some(name);

    if let Some(body) = node.child_by_field_name("body") {
        for i in 0..body.child_count() {
            if let Some(child) = body.child(i) {
                traverse_node(child, ctx);
            }
        }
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
        for i in 0..body.child_count() {
            if let Some(child) = body.child(i) {
                traverse_node(child, ctx);
            }
        }
    }

    ctx.current_function = prev;
}

fn visit_variable_declaration(node: TSNode, ctx: &mut Context) {
    // Look for: const foo = () => { ... }  or  const Foo = (props) => <div/>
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
                    if val.kind() == "arrow_function" || val.kind() == "function" {
                        if ctx.current_function.is_none() && !name.is_empty() {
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
                                for j in 0..body.child_count() {
                                    if let Some(child) = body.child(j) {
                                        traverse_node(child, ctx);
                                    }
                                }
                            }

                            ctx.current_function = prev;
                            return;
                        }
                    }
                }
            }
        }
    }

    // Fall through: traverse children for calls
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            traverse_node(child, ctx);
        }
    }
}

fn visit_export(node: TSNode, ctx: &mut Context) {
    // export default function ... / export class ...
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            traverse_node(child, ctx);
        }
    }
}

fn visit_call(node: TSNode, ctx: &mut Context) {
    if let Some(func_node) = node.child_by_field_name("function") {
        if let Some(call_name) = extract_call_name(func_node, ctx.content) {
            let js_builtins: HashSet<&str> = [
                "console",
                "log",
                "warn",
                "error",
                "info",
                "debug",
                "parseInt",
                "parseFloat",
                "isNaN",
                "isFinite",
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
                "encodeURI",
                "decodeURI",
                "encodeURIComponent",
                "decodeURIComponent",
                "alert",
                "confirm",
                "prompt",
            ]
            .into();

            if !js_builtins.contains(call_name.as_str()) {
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

    // Continue traversal inside the call's arguments
    if let Some(args) = node.child_by_field_name("arguments") {
        for i in 0..args.child_count() {
            if let Some(child) = args.child(i) {
                traverse_node(child, ctx);
            }
        }
    }
}

// ───────────────────────────────────────────────────────────────────
// Helpers
// ───────────────────────────────────────────────────────────────────

fn extract_parameters(node: TSNode, content: &str) -> Vec<String> {
    let mut params = Vec::new();
    // tree-sitter-javascript: "formal_parameters" or "parameters"
    let params_node = node.child_by_field_name("parameters").or_else(|| {
        // Search for formal_parameters child
        (0..node.child_count())
            .find_map(|i| node.child(i).filter(|c| c.kind() == "formal_parameters"))
    });

    if let Some(pn) = params_node {
        for i in 0..pn.child_count() {
            if let Some(child) = pn.child(i) {
                match child.kind() {
                    "identifier" | "shorthand_property_identifier_pattern" => {
                        if let Ok(text) = child.utf8_text(content.as_bytes()) {
                            params.push(text.to_string());
                        }
                    }
                    "assignment_pattern" => {
                        if let Some(left) = child.child_by_field_name("left") {
                            if let Ok(text) = left.utf8_text(content.as_bytes()) {
                                params.push(text.to_string());
                            }
                        }
                    }
                    "rest_pattern" => {
                        if let Some(inner) = child.child(1) {
                            if let Ok(text) = inner.utf8_text(content.as_bytes()) {
                                params.push(format!("...{}", text));
                            }
                        }
                    }
                    "object_pattern" | "array_pattern" => {
                        if let Ok(text) = child.utf8_text(content.as_bytes()) {
                            params.push(text.to_string());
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
        "member_expression" => {
            // e.g. foo.bar() → "bar"
            node.child_by_field_name("property")
                .and_then(|p| p.utf8_text(content.as_bytes()).ok())
                .map(|s| s.to_string())
        }
        _ => None,
    }
}

fn extract_superclass(node: TSNode, content: &str) -> Option<Vec<String>> {
    // class Foo extends Bar
    node.child_by_field_name("heritage")
        .or_else(|| {
            (0..node.child_count())
                .find_map(|i| node.child(i).filter(|c| c.kind() == "class_heritage"))
        })
        .map(|heritage| {
            let mut bases = Vec::new();
            for i in 0..heritage.child_count() {
                if let Some(child) = heritage.child(i) {
                    if child.kind() == "identifier" {
                        if let Ok(text) = child.utf8_text(content.as_bytes()) {
                            bases.push(text.to_string());
                        }
                    }
                }
            }
            bases
        })
        .filter(|v| !v.is_empty())
}

fn get_preceding_comment(node: TSNode, content: &str) -> String {
    if let Some(prev) = node.prev_sibling() {
        if prev.kind() == "comment" {
            if let Ok(text) = prev.utf8_text(content.as_bytes()) {
                let cleaned = text
                    .trim_start_matches("/**")
                    .trim_start_matches("/*")
                    .trim_start_matches("//")
                    .trim_end_matches("*/")
                    .trim();
                return cleaned.to_string();
            }
        }
    }
    String::new()
}

fn node_has_keyword(node: TSNode, keyword: &str, content: &str) -> bool {
    for i in 0..node.child_count() {
        if let Some(child) = node.child(i) {
            if let Ok(text) = child.utf8_text(content.as_bytes()) {
                if text == keyword {
                    return true;
                }
            }
        }
    }
    false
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
