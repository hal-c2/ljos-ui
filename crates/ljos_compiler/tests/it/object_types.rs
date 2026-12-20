//! How the checker compares a value with a TypeScript object type by its
//! members, where only a test can say how much work that is.

use crate::oracle;

use ljos_compiler::{Diagnostic, Project, Severity, compile_file};
use oracle::Runtime;

fn errors(project: &Project<Runtime>, key: &str) -> Vec<Diagnostic> {
    let said = match compile_file(project, key) {
        Ok(compiled) => compiled.diagnostics,
        Err(diagnostics) => diagnostics,
    };
    said.into_iter()
        .filter(|d| d.severity == Severity::Error)
        .collect()
}

/// Object types that name the one before them twice, thirty deep: an
/// empty array meets each by its `toString` and `toLocaleString`, which
/// give the same function, so each pair of object type and value is
/// compared once, not once for each way down to it (2^30). The chain whose
/// bottom wants a `length` that is a string is still refused.
#[test]
fn a_member_met_again_is_compared_once() {
    const DEPTH: usize = 30;
    let mut source = String::from("type R0 = {}\ntype Bad0 = { toString: { length: string } }\n");
    for n in 1..=DEPTH {
        let before = n - 1;
        source.push_str(&format!(
            "type R{n} = {{ toString: R{before}; toLocaleString: R{before} }}\n\
             type Bad{n} = {{ toString: Bad{before}; toLocaleString: Bad{before} }}\n"
        ));
    }
    source.push_str(&format!(
        "export const deep: R{DEPTH} = []\nexport const bad: Bad{DEPTH} = []\n"
    ));
    let mut project = Project::new(Runtime::new());
    project.add_script("nested.ts", &source);
    project.add_ljos("Main", "import \"nested.ts\" as Nested\nItem { }\n");
    let said = errors(&project, "Main");
    assert_eq!(said.len(), 1, "only `bad` is refused: {said:#?}");
    assert!(
        said[0].message.starts_with("`bad` is an object"),
        "{said:#?}"
    );
}
