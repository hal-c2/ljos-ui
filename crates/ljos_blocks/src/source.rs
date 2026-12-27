//! Blocks written in QML, read from their files, and a project's registry
//! read from its directory.

use std::path::{Path, PathBuf};

use ljos_ir::files::Dialect;
use ljos_syntax::ast::{LjosBindingValue, LjosMember, LjosObject, LjosTypeName};
use ljos_syntax::js::{Expression, FormalParameters, TSType, TSTypeAnnotation, TSTypeName};
use ljos_syntax::{Allocator, GetSpan, JsText as _, Scripts, text};

use crate::{
    ActionEntry, BlockContract, BlockDecl, BlockRegistry, BlocksError, CONTRIBUTION, EventEntry,
    Origin, Param, ResourceEntry, SlotEntry, StateEntry, ToolEntry, read_qmldir,
};

/// The types whose objects a block offers to agents (`Ljos.Mcp`), by name
/// alone, as a slot's `Contribution` is.
const TOOL: &str = "McpTool";
const RESOURCE: &str = "McpResource";

/// Something in a block's file that does not stop it having a contract,
/// with its 1-based line.
pub(crate) type Noted = Vec<(u32, String)>;

/// The contract of the block `decl` of `module`, from its file's `source`;
/// `file` is what [`Origin::Qml`] says, and its extension says how its
/// scripts are read. `Err` says why a file that does
/// not parse has none: a contract read from a damaged file would be
/// missing the members that failed.
pub fn qml_contract(
    module: &str,
    decl: &BlockDecl,
    file: &str,
    source: &str,
) -> Result<BlockContract, String> {
    read_contract(module, decl, file, source).map(|(contract, _)| contract)
}

/// [`qml_contract`], with what the file says that the contract cannot
/// hold: a tool or resource whose name only running it tells.
pub(crate) fn read_contract(
    module: &str,
    decl: &BlockDecl,
    file: &str,
    source: &str,
) -> Result<(BlockContract, Noted), String> {
    let allocator = Allocator::default();
    let scripts = Scripts::of(Dialect::of(file) == Some(Dialect::Ljos));
    let parsed = ljos_syntax::parse_as(&allocator, source, scripts);
    if let Some(d) = parsed.diagnostics.first() {
        let (line, column) = d.position(source);
        return Err(format!("{file}:{line}:{column}: {}", d.message));
    }
    let mut contract = BlockContract {
        module: module.to_string(),
        name: decl.name.clone(),
        version: decl.version,
        origin: Origin::Qml {
            file: file.to_string(),
        },
        category: decl.category.clone(),
        summary: decl.summary.clone(),
        state: Vec::new(),
        inputs: Vec::new(),
        actions: Vec::new(),
        events: Vec::new(),
        slots: Vec::new(),
        tools: Vec::new(),
        resources: Vec::new(),
    };
    let mut noted = Noted::new();
    offered(
        &parsed.document.root,
        &decl.name,
        source,
        &mut contract,
        &mut noted,
    );
    let ty = |t: &LjosTypeName<'_>| text(source, t.span).to_string();
    for member in &parsed.document.root.members {
        match member {
            LjosMember::Property(p) => {
                let name = p.name.name.to_string();
                if let Some(t) = &p.type_name
                    && t.is_list
                    && t.name.last() == CONTRIBUTION
                {
                    contract.slots.push(SlotEntry {
                        name,
                        accepts: CONTRIBUTION.to_string(),
                    });
                    continue;
                }
                let entry = StateEntry {
                    notify: Some(format!("{name}Changed")),
                    name,
                    ty: p.type_name.as_ref().map_or_else(|| "var".to_string(), ty),
                };
                if p.is_readonly {
                    contract.state.push(entry);
                } else {
                    contract.inputs.push(entry);
                }
            }
            LjosMember::Signal(s) => contract.events.push(EventEntry {
                name: s.name.name.to_string(),
                params: s
                    .params
                    .iter()
                    .map(|p| Param {
                        name: p.name.name.to_string(),
                        ty: p.type_name.as_ref().map(ty),
                    })
                    .collect(),
            }),
            LjosMember::Function(f) => {
                let Some(id) = &f.id else { continue };
                let annotation = |a: &ljos_syntax::js::TSTypeAnnotation<'_>| {
                    text(source, a.type_annotation.span()).to_string()
                };
                contract.actions.push(ActionEntry {
                    name: id.name.to_string(),
                    params: f
                        .params
                        .items
                        .iter()
                        .map(|p| Param {
                            name: p.pattern.get_identifier_name().map_or_else(
                                || text(source, p.pattern.span()).to_string(),
                                |n| n.to_string(),
                            ),
                            ty: p.type_annotation.as_deref().map(annotation),
                        })
                        .collect(),
                    returns: f
                        .return_type
                        .as_deref()
                        .map(annotation)
                        .filter(|r| r != "void"),
                });
            }
            _ => {}
        }
    }
    Ok((contract, noted))
}

/// The tools and resources of `object` and every object under it, in the
/// order they are written. An inline component is a type of its own, and
/// what it declares is offered only where it is made, so it is not
/// walked.
fn offered(
    object: &LjosObject<'_>,
    block: &str,
    source: &str,
    contract: &mut BlockContract,
    noted: &mut Noted,
) {
    let kind = object.type_name.last();
    if object.on.is_none() && (kind == TOOL || kind == RESOURCE) {
        let key = if kind == TOOL { "name" } else { "uri" };
        match literal(object, key) {
            Literal::Text(key) if kind == TOOL => {
                let call = arrow(object, "call");
                contract.tools.push(ToolEntry {
                    name: key,
                    description: literal(object, "description").text(),
                    takes: call.and_then(|(params, _)| {
                        let first = params.items.first()?;
                        Some(annotation(source, first.type_annotation.as_deref()?))
                    }),
                    gives: call.and_then(|(_, returns)| {
                        Some(promised(source, returns?)).filter(|t| t != "void")
                    }),
                });
            }
            Literal::Text(key) => contract.resources.push(ResourceEntry {
                uri: key,
                name: literal(object, "name").text(),
                description: literal(object, "description").text(),
                mime_type: literal(object, "mimeType").text(),
            }),
            Literal::Other(line) => {
                let what = if kind == TOOL {
                    "an McpTool whose name is not a string is offered under a name"
                } else {
                    "an McpResource whose uri is not a string is offered at a uri"
                };
                noted.push((
                    line_of(source, line),
                    format!("block {block}: {what} only known when it runs"),
                ));
            }
            // Without one the tool is never offered.
            Literal::Missing => {}
        }
    }
    for member in &object.members {
        match member {
            LjosMember::Object(child) => offered(child, block, source, contract, noted),
            LjosMember::Binding(b) => objects(&b.value, block, source, contract, noted),
            LjosMember::Property(p) => {
                if let Some(value) = &p.value {
                    objects(value, block, source, contract, noted);
                }
            }
            _ => {}
        }
    }
}

fn objects(
    value: &LjosBindingValue<'_>,
    block: &str,
    source: &str,
    contract: &mut BlockContract,
    noted: &mut Noted,
) {
    match value {
        LjosBindingValue::Object(o) => offered(o, block, source, contract, noted),
        LjosBindingValue::Objects(os) => {
            for o in os {
                offered(o, block, source, contract, noted);
            }
        }
        _ => {}
    }
}

/// What a binding of an object is written as, where only a literal is
/// known without running it.
enum Literal {
    Text(String),
    /// Some other expression, at this byte offset.
    Other(u32),
    Missing,
}

impl Literal {
    fn text(self) -> Option<String> {
        match self {
            Literal::Text(t) => Some(t),
            _ => None,
        }
    }
}

/// The expression bound to `name` in `object`'s own members.
fn bound<'s, 'a>(object: &'s LjosObject<'a>, name: &str) -> Option<&'s Expression<'a>> {
    object.members.iter().find_map(|member| match member {
        LjosMember::Binding(b) if b.name.as_simple() == Some(name) => match &b.value {
            LjosBindingValue::Expression(e) => Some(e),
            _ => None,
        },
        _ => None,
    })
}

fn literal(object: &LjosObject<'_>, name: &str) -> Literal {
    let Some(expression) = bound(object, name) else {
        return Literal::Missing;
    };
    match expression.without_parentheses() {
        Expression::StringLiteral(s) => Literal::Text(s.value.text().into_owned()),
        Expression::TemplateLiteral(t) if t.expressions.is_empty() => {
            match t.quasis.first().and_then(|q| q.value.cooked) {
                Some(cooked) => Literal::Text(cooked.text().into_owned()),
                None => Literal::Other(expression.span().start),
            }
        }
        other => Literal::Other(other.span().start),
    }
}

/// The parameters and return type of the function bound to `name`.
fn arrow<'s, 'a>(
    object: &'s LjosObject<'a>,
    name: &str,
) -> Option<(&'s FormalParameters<'a>, Option<&'s TSTypeAnnotation<'a>>)> {
    match bound(object, name)?.without_parentheses() {
        Expression::ArrowFunctionExpression(f) => Some((&f.params, f.return_type.as_deref())),
        Expression::FunctionExpression(f) => Some((&f.params, f.return_type.as_deref())),
        _ => None,
    }
}

fn annotation(source: &str, a: &TSTypeAnnotation<'_>) -> String {
    text(source, a.type_annotation.span()).to_string()
}

/// The type a function's answer has once it settles: `T` of `Promise<T>`,
/// as an agent is given what the promise gives.
fn promised(source: &str, a: &TSTypeAnnotation<'_>) -> String {
    if let TSType::TSTypeReference(r) = &a.type_annotation
        && let TSTypeName::IdentifierReference(id) = &r.type_name
        && id.name == "Promise"
        && let Some(args) = &r.type_arguments
        && let [value] = args.params.as_slice()
    {
        return text(source, value.span()).to_string();
    }
    annotation(source, a)
}

/// The 1-based line of the byte `offset` of `source`.
fn line_of(source: &str, offset: u32) -> u32 {
    let end = (offset as usize).min(source.len());
    source.as_bytes()[..end]
        .iter()
        .filter(|&&b| b == b'\n')
        .count() as u32
        + 1
}

/// Directories no project keeps its QML in.
fn skipped(name: &str) -> bool {
    name.starts_with('.') || matches!(name, "target" | "node_modules" | "build")
}

/// `path` relative to `root`, with `/`.
fn relative(root: &Path, path: &Path) -> String {
    let rel = path.strip_prefix(root).unwrap_or(path);
    rel.components()
        .map(|c| c.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

fn io(path: &Path, source: std::io::Error) -> BlocksError {
    BlocksError::Io {
        path: path.display().to_string(),
        source,
    }
}

/// The project's `qmldir` and `ljostypes.json` files, each list sorted.
fn project_files(root: &Path) -> Result<(Vec<PathBuf>, Vec<PathBuf>), BlocksError> {
    let mut dirs = vec![root.to_path_buf()];
    let mut qmldirs = Vec::new();
    let mut dumps = Vec::new();
    while let Some(dir) = dirs.pop() {
        let mut entries: Vec<_> = std::fs::read_dir(&dir)
            .map_err(|e| io(&dir, e))?
            .filter_map(Result::ok)
            .collect();
        entries.sort_by_key(|e| e.file_name());
        for entry in entries {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if !skipped(&name) {
                    dirs.push(path);
                }
            } else if !kind.is_file() {
                // A link is not followed out of the project.
            } else if name == "qmldir" {
                qmldirs.push(path);
            } else if name == "ljostypes.json" {
                dumps.push(path);
            }
        }
    }
    qmldirs.sort();
    dumps.sort();
    Ok((qmldirs, dumps))
}

impl crate::DumpedTypes {
    /// What the `ljostypes.json` files of the project at `root` describe,
    /// found as [`BlockRegistry::from_project`] finds them. A file that
    /// cannot be read adds nothing: the registry's problems say why.
    pub fn from_project(root: &Path) -> Result<Self, BlocksError> {
        let root = root.canonicalize().map_err(|e| io(root, e))?;
        let mut types = Self::default();
        for path in project_files(&root)?.1 {
            if let Ok(text) = std::fs::read_to_string(&path) {
                let _ = types.add_dump(&text);
            }
        }
        Ok(types)
    }
}

pub(crate) fn from_project(root: &Path) -> Result<BlockRegistry, BlocksError> {
    // Canonical, so that a file a link or a `..` takes out of the project
    // is seen to be outside it: a tool confined to the project reads
    // nothing else through a block.
    let root = &root.canonicalize().map_err(|e| io(root, e))?;
    let mut registry = BlockRegistry::new();
    let (qmldirs, dumps) = project_files(root)?;
    for path in &dumps {
        let file = relative(root, path);
        let text = std::fs::read_to_string(path).map_err(|e| io(path, e))?;
        if let Err(e) = registry.add_type_dump(&text, &file) {
            registry.problem(&file, None, e.to_string());
        }
    }
    for path in &qmldirs {
        let file = relative(root, path);
        let text = std::fs::read_to_string(path).map_err(|e| io(path, e))?;
        let read = read_qmldir(&text);
        for e in &read.errors {
            registry.problem(&file, Some(e.line), e.message.clone());
        }
        if read.blocks.is_empty() {
            continue;
        }
        let Some(module) = &read.module else {
            registry.problem(
                &file,
                None,
                "blocks of a qmldir without a `module` line belong to no module",
            );
            continue;
        };
        let dir = path.parent().unwrap_or(root);
        for (line, decl) in &read.blocks {
            let qml = dir.join(&decl.file);
            let qml_file = relative(root, &qml);
            let read = qml.canonicalize().and_then(|real| {
                if real.starts_with(root) {
                    std::fs::read_to_string(real).map(Some)
                } else {
                    Ok(None)
                }
            });
            match read {
                Ok(None) => registry.problem(
                    &file,
                    Some(*line),
                    format!("block {}: {qml_file} is outside the project", decl.name),
                ),
                Ok(Some(source)) => match read_contract(module, decl, &qml_file, &source) {
                    Ok((contract, noted)) => {
                        for (at, message) in noted {
                            registry.problem(&qml_file, Some(at), message);
                        }
                        registry.insert(contract, &file, Some(*line));
                    }
                    Err(message) => registry.problem(&file, Some(*line), message),
                },
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => registry.problem(
                    &file,
                    Some(*line),
                    format!("block {}: {qml_file} does not exist", decl.name),
                ),
                Err(e) => registry.problem(
                    &file,
                    Some(*line),
                    format!("block {}: {qml_file}: {e}", decl.name),
                ),
            }
        }
    }
    Ok(registry)
}
