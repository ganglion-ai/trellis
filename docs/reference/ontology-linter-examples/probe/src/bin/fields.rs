//! Inspect field children for the field-literal policy discussion; not emitter code.
use serde_json::json;
fn inspect(lang: tree_sitter::Language, source: &str) -> serde_json::Value {
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&lang).unwrap();
    let tree = parser.parse(source, None).unwrap();
    assert!(!tree.root_node().has_error());
    let mut stack = vec![tree.root_node()];
    let mut rows = vec![];
    while let Some(parent) = stack.pop() {
        for i in 0..parent.child_count() {
            let child = parent.child(i).unwrap();
            if let Some(field) = parent.field_name_for_child(i as u32) {
                rows.push(json!({"parent":parent.kind(),"field":field,"child":child.kind(),
                    "named":child.is_named(),"children":child.child_count(),"named_children":child.named_child_count(),
                    "text":child.utf8_text(source.as_bytes()).unwrap()}));
            }
            stack.push(child);
        }
    }
    json!({"source":source,"fields":rows})
}
fn main() {
    println!("{}", json!({
        "typescript":inspect(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),"const config = { status: \"approved\", count: 42, total: base + 1 };\nfunction approve() { return true; }\n"),
        "go":inspect(tree_sitter_go::LANGUAGE.into(),"package loans\nimport \"fmt\"\nfunc Approve() { amount := 42; total := amount + 1; fmt.Println(\"approved\", total) }\n")
    }));
}
