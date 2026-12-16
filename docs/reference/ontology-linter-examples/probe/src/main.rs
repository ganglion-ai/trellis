//! Observe actual CSTs for documentation examples; not a production RDF emitter.
use serde_json::{json, Value};
fn observe(language: tree_sitter::Language, source: &str) -> Value {
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&language).unwrap();
    let tree = parser.parse(source, None).unwrap();
    assert!(!tree.root_node().has_error());
    let mut stack = vec![(tree.root_node(), Vec::<usize>::new(), None::<Vec<usize>>, None::<String>)];
    let mut nodes = vec![];
    while let Some((n, path, parent, field)) = stack.pop() {
        assert!(!n.is_missing() && !n.is_error());
        nodes.push(json!({"path":path,"parent":parent,"field":field,"kind":n.kind(),
          "named":n.is_named(),"child_count":n.child_count(),
          "start_byte":n.start_byte(),"end_byte":n.end_byte(),
          "start_row":n.start_position().row,"start_column":n.start_position().column,
          "end_row":n.end_position().row,"end_column":n.end_position().column,
          "text":n.utf8_text(source.as_bytes()).unwrap()}));
        for i in (0..n.child_count()).rev() {
            let mut child_path = path.clone(); child_path.push(i);
            stack.push((n.child(i).unwrap(), child_path, Some(path.clone()), n.field_name_for_child(i as u32).map(str::to_string)));
        }
    }
    json!({"source":source,"nodes":nodes})
}
fn main() {
    println!("{}",json!({
      "typescript":observe(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),"function approve(): boolean { return true; }\n"),
      "go":observe(tree_sitter_go::LANGUAGE.into(),"package loans\nfunc Approve() bool { return true }\n")
    }));
}
