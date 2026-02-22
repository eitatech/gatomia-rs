use gatomia_analyzer::analyzers::*;
use gatomia_analyzer::models::Node;

fn assert_contains_node(nodes: &[Node], name: &str, component_type: &str) {
    assert!(
        nodes
            .iter()
            .any(|n| n.name == name && n.component_type == component_type),
        "Node '{}' of type '{}' not found in {:?}",
        name,
        component_type,
        nodes
            .iter()
            .map(|n| format!("{}:{}", n.name, n.component_type))
            .collect::<Vec<_>>()
    );
}

#[test]
fn test_python_analyzer() {
    let code = include_str!("fixtures/python.py");
    let (nodes, _) = analyze_python_file("test.py", code).unwrap();
    assert_contains_node(&nodes, "UserManager", "class");
    assert_contains_node(&nodes, "get_name", "method");
    assert_contains_node(&nodes, "main", "function");
}

#[test]
fn test_javascript_analyzer() {
    let code = include_str!("fixtures/javascript.js");
    let (nodes, rels) = analyze_javascript_file("test.js", code).unwrap();
    assert_contains_node(&nodes, "HttpClient", "class");
    assert_contains_node(&nodes, "get", "method");
    assert_contains_node(&nodes, "init", "function");
    assert!(!rels.is_empty());
}

#[test]
fn test_typescript_analyzer() {
    let code = include_str!("fixtures/typescript.ts");
    let (nodes, _) = analyze_typescript_file("test.ts", code).unwrap();
    assert_contains_node(&nodes, "User", "interface");
    assert_contains_node(&nodes, "AuthService", "class");
    assert_contains_node(&nodes, "login", "method");
}

#[test]
fn test_java_analyzer() {
    let code = include_str!("fixtures/java.java");
    let (nodes, _) = analyze_java_file("Main.java", code).unwrap();
    assert_contains_node(&nodes, "Database", "class");
    assert_contains_node(&nodes, "connect", "method");
    assert_contains_node(&nodes, "query", "method");
    assert_contains_node(&nodes, "App", "class");
    assert_contains_node(&nodes, "main", "method");
}

#[test]
fn test_rust_analyzer() {
    let code = include_str!("fixtures/rust.rs");
    let (nodes, _) = analyze_rust_file("lib.rs", code).unwrap();
    assert_contains_node(&nodes, "Worker", "struct");
    assert_contains_node(&nodes, "perform_task", "method");
    assert_contains_node(&nodes, "run_worker", "function");
    assert_contains_node(&nodes, "main", "function");
}

#[test]
fn test_go_analyzer() {
    let code = include_str!("fixtures/go.go");
    let (nodes, _) = analyze_go_file("main.go", code).unwrap();
    assert_contains_node(&nodes, "Server", "struct");
    assert_contains_node(&nodes, "Start", "method");
    assert_contains_node(&nodes, "main", "function");
}

#[test]
fn test_c_analyzer() {
    let code = include_str!("fixtures/c.c");
    let (nodes, rels) = analyze_c_file("test.c", code).unwrap();
    assert_contains_node(&nodes, "helper", "function");
    assert_contains_node(&nodes, "main", "function");
    assert!(!rels.is_empty());
}

#[test]
fn test_cpp_analyzer() {
    let code = include_str!("fixtures/cpp.cpp");
    let (nodes, _) = analyze_cpp_file("test.cpp", code).unwrap();
    assert_contains_node(&nodes, "Logger", "class");
    assert_contains_node(&nodes, "log", "method");
    assert_contains_node(&nodes, "main", "function");
}

#[test]
fn test_csharp_analyzer() {
    let code = include_str!("fixtures/csharp.cs");
    let (nodes, _) = analyze_csharp_file("test.cs", code).unwrap();
    assert_contains_node(&nodes, "Processor", "class");
    assert_contains_node(&nodes, "Process", "method");
    assert_contains_node(&nodes, "Program", "class");
    assert_contains_node(&nodes, "Main", "method");
}

#[test]
fn test_swift_analyzer() {
    let code = include_str!("fixtures/swift.swift");
    let (nodes, _) = analyze_swift_file("test.swift", code).unwrap();
    assert_contains_node(&nodes, "DatabaseActor", "actor");
    assert_contains_node(&nodes, "saveData", "method");
    assert_contains_node(&nodes, "start", "function");
}

#[test]
fn test_objc_analyzer() {
    let code = include_str!("fixtures/objc.m");
    let (nodes, _) = analyze_objc_file("test.m", code).unwrap();
    assert_contains_node(&nodes, "Calculator", "class");
    assert_contains_node(&nodes, "add:and:", "method");
    assert_contains_node(&nodes, "main", "function");
}

#[test]
fn test_cobol_analyzer() {
    let code = include_str!("fixtures/cobol.cbl");
    let (nodes, rels) = analyze_cobol_file("test.cbl", code).unwrap();
    assert_contains_node(&nodes, "HELLO-WORLD", "program");
    assert_contains_node(&nodes, "MAIN-SECTION", "section");
    assert_contains_node(&nodes, "SUB-PARA", "paragraph");
    assert!(!rels.is_empty());
}
