use crate::models::{CallRelationship, Node};
use std::collections::HashSet;
use tree_sitter::{Node as TSNode, Parser};

/// Analyze a COBOL source file, extracting programs, sections, paragraphs,
/// and PERFORM/CALL relationships.
///
/// Supports COBOL 2014+ including:
///   - IDENTIFICATION DIVISION (program-id)
///   - PROCEDURE DIVISION sections and paragraphs
///   - PERFORM statements (paragraph calls)
///   - CALL statements (external program calls)
///   - COPY statements (copybook references)
pub fn analyze_cobol_file(
    relative_path: &str,
    content: &str,
) -> anyhow::Result<(Vec<Node>, Vec<CallRelationship>)> {
    let mut parser = Parser::new();
    let language = tree_sitter_COBOL::language();
    // Safety: Both are wrappers around *const ffi::TSLanguage
    let language = unsafe { std::mem::transmute(language) };
    parser.set_language(&language)?;

    let tree = parser
        .parse(content, None)
        .ok_or_else(|| anyhow::anyhow!("Failed to parse COBOL code"))?;

    let mut nodes = Vec::new();
    let mut relationships = Vec::new();
    let module_path = relative_path
        .replace('/', ".")
        .replace('\\', ".")
        .trim_end_matches(".cob")
        .trim_end_matches(".cbl")
        .trim_end_matches(".COB")
        .trim_end_matches(".CBL")
        .to_string();

    let mut ctx = Ctx {
        content,
        relative_path,
        module_path: &module_path,
        nodes: &mut nodes,
        relationships: &mut relationships,
        current_program: None,
        current_section: None,
        current_paragraph: None,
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
    current_program: Option<String>,
    current_section: Option<String>,
    current_paragraph: Option<String>,
}

fn traverse(node: TSNode, ctx: &mut Ctx) {
    match node.kind() {
        "program_definition" | "program_id" => visit_program(node, ctx),
        "section_header" | "section" | "paragraph" | "paragraph_header" => {
            let text = node
                .utf8_text(ctx.content.as_bytes())
                .unwrap_or("")
                .to_uppercase();
            if text.contains("SECTION") {
                visit_section(node, ctx);
            } else {
                visit_paragraph(node, ctx);
            }
        }
        k if k.starts_with("perform_statement") => visit_perform(node, ctx),
        k if k.starts_with("call_statement") => visit_call(node, ctx),
        _ => {
            for i in 0..node.child_count() {
                if let Some(c) = node.child(i) {
                    traverse(c, ctx);
                }
            }
        }
    }
}

fn visit_program(node: TSNode, ctx: &mut Ctx) {
    // Try to extract PROGRAM-ID
    let mut name =
        find_program_id(node, ctx.content).unwrap_or_else(|| "UNKNOWN-PROGRAM".to_string());
    // println!("Found program name: {}", name);
    if name == "PROGRAM-ID" || name.is_empty() {
        name = "UNKNOWN-PROGRAM".to_string();
    }

    let id = format!("{}.{}", ctx.module_path, name);
    ctx.nodes.push(Node {
        id: id.clone(),
        name: name.clone(),
        component_type: "program".into(),
        file_path: ctx.relative_path.into(),
        relative_path: ctx.relative_path.into(),
        depends_on: HashSet::new(),
        source_code: None, // COBOL programs can be very large
        start_line: node.start_position().row + 1,
        end_line: node.end_position().row + 1,
        has_docstring: false,
        docstring: String::new(),
        parameters: None,
        node_type: Some("program".into()),
        base_classes: None,
        class_name: None,
        display_name: Some(format!("PROGRAM-ID {}", name)),
        component_id: Some(id),
    });

    let prev = ctx.current_program.take();
    ctx.current_program = Some(name);
    for i in 0..node.child_count() {
        if let Some(c) = node.child(i) {
            traverse(c, ctx);
        }
    }
    ctx.current_program = prev;
}

fn visit_section(node: TSNode, ctx: &mut Ctx) {
    let name = extract_name_from_header(node, ctx.content)
        .unwrap_or_else(|| "UNKNOWN-SECTION".to_string());

    let prog = ctx.current_program.clone().unwrap_or_default();
    let id = if prog.is_empty() {
        format!("{}.{}", ctx.module_path, name)
    } else {
        format!("{}.{}.{}", ctx.module_path, prog, name)
    };

    ctx.nodes.push(Node {
        id: id.clone(),
        name: name.clone(),
        component_type: "section".into(),
        file_path: ctx.relative_path.into(),
        relative_path: ctx.relative_path.into(),
        depends_on: HashSet::new(),
        source_code: Some(node.utf8_text(ctx.content.as_bytes()).unwrap_or("").into()),
        start_line: node.start_position().row + 1,
        end_line: node.end_position().row + 1,
        has_docstring: false,
        docstring: String::new(),
        parameters: None,
        node_type: Some("section".into()),
        base_classes: None,
        class_name: ctx.current_program.clone(),
        display_name: Some(format!("{} SECTION", name)),
        component_id: Some(id),
    });

    let prev = ctx.current_section.take();
    ctx.current_section = Some(name);
    for i in 0..node.child_count() {
        if let Some(c) = node.child(i) {
            traverse(c, ctx);
        }
    }
    ctx.current_section = prev;
}

fn visit_paragraph(node: TSNode, ctx: &mut Ctx) {
    let name =
        extract_name_from_header(node, ctx.content).unwrap_or_else(|| "UNKNOWN-PARA".to_string());
    if name == "PROCEDURE" || name == "DIVISION" || name == "IDENTIFICATION" {
        return;
    }

    let prog = ctx.current_program.clone().unwrap_or_default();
    let sec = ctx.current_section.clone().unwrap_or_default();
    let id = format!("{}.{}.{}.{}", ctx.module_path, prog, sec, name).replace("..", ".");

    ctx.nodes.push(Node {
        id: id.clone(),
        name: name.clone(),
        component_type: "paragraph".into(),
        file_path: ctx.relative_path.into(),
        relative_path: ctx.relative_path.into(),
        depends_on: HashSet::new(),
        source_code: Some(node.utf8_text(ctx.content.as_bytes()).unwrap_or("").into()),
        start_line: node.start_position().row + 1,
        end_line: node.end_position().row + 1,
        has_docstring: false,
        docstring: String::new(),
        parameters: None,
        node_type: Some("paragraph".into()),
        base_classes: None,
        class_name: ctx.current_program.clone(),
        display_name: Some(format!("paragraph {}", name)),
        component_id: Some(id),
    });

    let prev = ctx.current_paragraph.take();
    ctx.current_paragraph = Some(name);
    for i in 0..node.child_count() {
        if let Some(c) = node.child(i) {
            traverse(c, ctx);
        }
    }
    ctx.current_paragraph = prev;
}

fn visit_perform(node: TSNode, ctx: &mut Ctx) {
    // PERFORM paragraph-name or PERFORM section-name
    if let Some(target) = find_perform_target(node, ctx.content) {
        if let Some(caller) = caller_id(ctx) {
            ctx.relationships.push(CallRelationship {
                caller,
                callee: target,
                call_line: Some(node.start_position().row + 1),
                is_resolved: false,
            });
        }
    }
    for i in 0..node.child_count() {
        if let Some(c) = node.child(i) {
            traverse(c, ctx);
        }
    }
}

fn visit_call(node: TSNode, ctx: &mut Ctx) {
    // CALL 'PROGRAM-NAME' or CALL identifier
    if let Some(target) = find_call_target(node, ctx.content) {
        if let Some(caller) = caller_id(ctx) {
            ctx.relationships.push(CallRelationship {
                caller,
                callee: target,
                call_line: Some(node.start_position().row + 1),
                is_resolved: false,
            });
        }
    }
    for i in 0..node.child_count() {
        if let Some(c) = node.child(i) {
            traverse(c, ctx);
        }
    }
}

// ───────── Helpers ─────────

fn find_program_id(node: TSNode, content: &str) -> Option<String> {
    let kind = node.kind();
    if kind == "program_id"
        || kind == "program_id_paragraph"
        || kind.contains("program_id")
        || kind == "identification_division"
        || kind == "program_definition"
    {
        for i in 0..node.child_count() {
            if let Some(child) = node.child(i) {
                let ck = child.kind();
                if ck == "program_name"
                    || ck == "identifier"
                    || ck == "word"
                    || ck == "user_defined_word"
                    || ck == "WORD"
                {
                    if let Ok(text) = child.utf8_text(content.as_bytes()) {
                        let t = text.trim().trim_end_matches('.');
                        if !t.eq_ignore_ascii_case("PROGRAM-ID")
                            && !t.eq_ignore_ascii_case("IDENTIFICATION")
                            && !t.eq_ignore_ascii_case("DIVISION")
                            && !t.is_empty()
                        {
                            return Some(t.to_uppercase());
                        }
                    }
                }
                if let Some(name) = find_program_id(child, content) {
                    return Some(name);
                }
            }
        }
    }
    for i in 0..node.child_count() {
        if let Some(c) = node.child(i) {
            if let Some(name) = find_program_id(c, content) {
                return Some(name);
            }
        }
    }
    None
}

fn extract_name_from_header(node: TSNode, content: &str) -> Option<String> {
    if let Ok(text) = node.utf8_text(content.as_bytes()) {
        let trimmed = text.trim().trim_end_matches('.').trim();
        if !trimmed.is_empty() {
            let first_word = trimmed.split_whitespace().next().unwrap_or(trimmed);
            if !first_word.eq_ignore_ascii_case("SECTION")
                && !first_word.eq_ignore_ascii_case("DIVISION")
                && !first_word.eq_ignore_ascii_case("PROCEDURE")
                && !first_word.eq_ignore_ascii_case("IDENTIFICATION")
                && !first_word.eq_ignore_ascii_case("PROGRAM-ID")
            {
                return Some(first_word.to_uppercase());
            }
        }
    }
    for i in 0..node.child_count() {
        if let Some(c) = node.child(i) {
            if let Some(name) = extract_name_from_header(c, content) {
                return Some(name);
            }
        }
    }
    None
}

fn find_perform_target(node: TSNode, content: &str) -> Option<String> {
    let kind = node.kind();
    if kind == "identifier"
        || kind == "word"
        || kind == "WORD"
        || kind == "user_defined_word"
        || kind == "label"
    {
        if let Ok(text) = node.utf8_text(content.as_bytes()) {
            let t = text.trim().trim_end_matches('.');
            if !t.is_empty() {
                return Some(t.to_uppercase());
            }
        }
    }
    for i in 0..node.child_count() {
        if let Some(c) = node.child(i) {
            if let Some(res) = find_perform_target(c, content) {
                return Some(res);
            }
        }
    }
    None
}

fn find_call_target(node: TSNode, content: &str) -> Option<String> {
    for i in 0..node.child_count() {
        if let Some(c) = node.child(i) {
            match c.kind() {
                "string" | "alphanumeric_literal" => {
                    return c
                        .utf8_text(content.as_bytes())
                        .ok()
                        .map(|s| s.trim_matches('\'').trim_matches('"').to_uppercase());
                }
                "identifier" | "word" | "WORD" => {
                    return c
                        .utf8_text(content.as_bytes())
                        .ok()
                        .map(|s| s.trim_end_matches('.').to_uppercase());
                }
                _ => {}
            }
        }
    }
    None
}

fn caller_id(ctx: &Ctx) -> Option<String> {
    let prog = ctx.current_program.as_deref().unwrap_or("");
    if let Some(ref para) = ctx.current_paragraph {
        Some(format!("{}.{}.{}", ctx.module_path, prog, para).replace("..", "."))
    } else if let Some(ref sec) = ctx.current_section {
        Some(format!("{}.{}.{}", ctx.module_path, prog, sec).replace("..", "."))
    } else if !prog.is_empty() {
        Some(format!("{}.{}", ctx.module_path, prog))
    } else {
        None
    }
}
