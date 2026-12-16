//! Read-only grammar introspection probe; not the proposed source-to-RDF CLI.
use serde_json::{json, Value};

fn inspect(language: tree_sitter::Language, node_types: &str, sample: &str) -> Value {
    let mut parser = tree_sitter::Parser::new();
    parser.set_language(&language).unwrap();
    let tree = parser.parse(sample, None).unwrap();
    assert!(!tree.root_node().has_error(), "probe sample must parse");
    let mut stack = vec![tree.root_node()];
    let mut sample_nodes = Vec::new();
    while let Some(node) = stack.pop() {
        let mut roles = Vec::new();
        for i in 0..node.child_count() {
            if let Some(field) = node.field_name_for_child(i as u32) {
                roles.push(field.to_string());
            }
        }
        sample_nodes.push(json!({"kind":node.kind(),"named":node.is_named(),"fields":roles}));
        for i in (0..node.child_count()).rev() { stack.push(node.child(i).unwrap()); }
    }
    let nodes: Vec<Value> = (0..language.node_kind_count())
        .map(|id| json!({"id":id,"name":language.node_kind_for_id(id as u16),
            "named":language.node_kind_is_named(id as u16),
            "visible":language.node_kind_is_visible(id as u16),
            "supertype":language.node_kind_is_supertype(id as u16)})).collect();
    let fields: Vec<Value> = (1..=language.field_count())
        .map(|id| json!({"id":id,"name":language.field_name_for_id(id as u16)})).collect();
    json!({"abi":language.abi_version(),"nodes":nodes,"fields":fields,
        "sample":sample,"sample_nodes":sample_nodes,"sample_has_error":tree.root_node().has_error(),
        "node_types":serde_json::from_str::<Value>(node_types).unwrap()})
}

fn main() {
    println!("{}", json!({
        "typescript":inspect(tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),tree_sitter_typescript::TYPESCRIPT_NODE_TYPES,"// λ\nexport interface Loan { applicantId: string }\nexport function approve(loan: Loan): boolean { return loan.applicantId.length > 0; }\n"),
        "go":inspect(tree_sitter_go::LANGUAGE.into(),tree_sitter_go::NODE_TYPES,"package loans\n// λ\ntype Loan struct { ApplicantID string }\nfunc Approve(loan Loan) bool { return len(loan.ApplicantID) > 0 }\n")
    }));
}
