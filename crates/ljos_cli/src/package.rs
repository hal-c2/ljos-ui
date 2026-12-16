//! `ljos package`: makes, reads and installs the zipped packages an
//! application takes while it runs (ljos_packages), as the application's
//! own installer would, so that an author or an agent can try one.

use std::path::{Path, PathBuf};

use anyhow::{Context, bail};
use clap::{Args, Subcommand};
use ljos_packages::{Error, Install, Manifest, Package, Policy, SourceCompiler, Store};

use crate::stdout::outln;

#[derive(Subcommand)]
pub enum PackageCommand {
    /// Make a package of a directory with `manifest.json` at its top.
    Pack {
        dir: PathBuf,
        /// The package to write; `<id>-<version>.zip` beside the directory
        /// without it.
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
    /// Read a package without installing it: what it is and what it asks
    /// for.
    Inspect {
        file: PathBuf,
        #[command(flatten)]
        policy: PolicyArgs,
    },
    /// Install a package and make it current. A package that asks for
    /// permissions installs only with `--yes`.
    Install {
        file: PathBuf,
        #[command(flatten)]
        store: StoreArgs,
        #[command(flatten)]
        policy: PolicyArgs,
        /// Grant what the package asks for.
        #[arg(long)]
        yes: bool,
        /// Install a version older than the current.
        #[arg(long)]
        downgrade: bool,
        /// Refuse a package that carries source, as an application that
        /// links no compiler does; without it source is compiled.
        #[arg(long)]
        no_source: bool,
    },
    /// The packages installed, with each one's current version and the one
    /// before.
    List {
        #[command(flatten)]
        store: StoreArgs,
    },
    /// Make the version before current again.
    Rollback {
        kind: String,
        id: String,
        #[command(flatten)]
        store: StoreArgs,
    },
    /// Remove every version of a package.
    Remove {
        kind: String,
        id: String,
        #[command(flatten)]
        store: StoreArgs,
    },
}

#[derive(Args)]
#[group(required = true, multiple = false)]
pub struct StoreArgs {
    /// The application whose data directory holds the packages.
    #[arg(long)]
    app: Option<String>,
    /// The folder that holds the packages by kind, in place of an
    /// application's data directory.
    #[arg(long)]
    root: Option<PathBuf>,
}

impl StoreArgs {
    fn store(&self) -> anyhow::Result<Store> {
        match (&self.root, &self.app) {
            (Some(root), _) => Ok(Store::new(root)),
            (None, Some(app)) => {
                if !ljos_packages::is_app_name(app) {
                    bail!("the application {app:?} is not a folder's name");
                }
                Store::for_app(app).context("this system has no data directory for applications")
            }
            (None, None) => bail!("name --app or --root"),
        }
    }
}

#[derive(Args)]
pub struct PolicyArgs {
    /// A kind the application takes and the extension of its files,
    /// `shell=.ljshell`; repeated, or comma separated. Without any, every
    /// kind in a file of any extension.
    #[arg(long = "kind", value_name = "KIND=.EXT", value_delimiter = ',')]
    kinds: Vec<String>,
    /// The most bytes a package, and what it unpacks to, may have.
    #[arg(long)]
    max_bytes: Option<u64>,
    /// The most entries a package may hold.
    #[arg(long)]
    max_entries: Option<usize>,
}

impl PolicyArgs {
    fn policy(&self) -> anyhow::Result<Policy> {
        let mut policy = Policy::new();
        for kind in &self.kinds {
            let Some((name, ext)) = kind.split_once('=') else {
                bail!("--kind {kind:?} is not KIND=.EXT");
            };
            policy = policy.kind(name, ext);
        }
        if let Some(bytes) = self.max_bytes {
            policy = policy.max_bytes(bytes);
        }
        if let Some(entries) = self.max_entries {
            policy = policy.max_entries(entries);
        }
        Ok(policy)
    }
}

pub fn run(command: PackageCommand) -> anyhow::Result<()> {
    match command {
        PackageCommand::Pack { dir, out } => pack(&dir, out),
        PackageCommand::Inspect { file, policy } => {
            let package = open(&file, &policy.policy()?)?;
            describe(package.manifest());
            Ok(())
        }
        PackageCommand::Install {
            file,
            store,
            policy,
            yes,
            downgrade,
            no_source,
        } => {
            let package = open(&file, &policy.policy()?)?;
            let store = store.store()?;
            let m = package.manifest();
            let asked = store.to_grant(&package)?;
            if !asked.is_empty() {
                outln!("{} {} asks to be granted:", m.id, m.version);
                for line in asked.describe() {
                    outln!("  {line}");
                }
            }
            let compiler = Compiler;
            let how = Install {
                consent: yes,
                allow_downgrade: downgrade,
                compiler: (!no_source).then_some(&compiler as &dyn SourceCompiler),
            };
            let installed = match store.install(&package, how) {
                Err(Error::NeedsConsent { .. }) => {
                    bail!(
                        "{} is not installed: run again with --yes to grant them",
                        m.id
                    )
                }
                other => other?,
            };
            if let Some(compiled) = &installed.compiled {
                outln!("{compiled}");
            }
            let previous = installed
                .previous
                .as_ref()
                .map(|p| format!(" (before: {p})"))
                .unwrap_or_default();
            outln!(
                "installed {} {} {}{previous} at {}",
                m.kind,
                m.id,
                m.version,
                installed.dir.display()
            );
            Ok(())
        }
        PackageCommand::List { store } => {
            for installed in store.store()?.list()? {
                let m = &installed.manifest;
                let previous = installed
                    .previous
                    .as_ref()
                    .map(|p| format!(" (before: {p})"))
                    .unwrap_or_default();
                outln!("{} {} {}{previous}", m.kind, m.id, m.version);
            }
            Ok(())
        }
        PackageCommand::Rollback { kind, id, store } => {
            let installed = store.store()?.rollback(&kind, &id)?;
            outln!("{} {} is back at {}", kind, id, installed.manifest.version);
            Ok(())
        }
        PackageCommand::Remove { kind, id, store } => {
            let removed = store.store()?.remove(&kind, &id)?;
            outln!("removed {kind} {id}");
            if let Some(why) = removed.leftover {
                crate::stderr::line(&format!("ljos: what was {id} is left in the store: {why}"));
            }
            Ok(())
        }
    }
}

fn open(file: &Path, policy: &Policy) -> anyhow::Result<Package> {
    Package::open(file, policy).with_context(|| format!("{}", file.display()))
}

fn describe(m: &Manifest) {
    outln!("{} {} {}", m.kind, m.id, m.version);
    outln!("entry: {}", m.entry);
    outln!("ljos: {}", m.ljos);
    if let Some(url) = &m.update_url {
        outln!("updates from: {url}");
    }
    if m.signature.is_some() {
        outln!("signed (the signature is not checked yet)");
    }
    let asks = m.permissions.describe();
    if asks.is_empty() {
        outln!("asks for no permissions");
    } else {
        outln!("asks for:");
        for line in asks {
            outln!("  {line}");
        }
    }
}

fn pack(dir: &Path, out: Option<PathBuf>) -> anyhow::Result<()> {
    let bytes = ljos_packages::pack(dir)?;
    // What is packed must read back as a package, or it is not written.
    let package = Package::from_bytes(bytes.clone(), None, &Policy::new())
        .with_context(|| format!("{} is not a package", dir.display()))?;
    let m = package.manifest();
    let out = match out {
        Some(out) => out,
        None => {
            // Resolved first: `.` has no parent to put the package beside,
            // and one written inside the directory would be packed next time.
            let dir = std::fs::canonicalize(dir).with_context(|| format!("{}", dir.display()))?;
            let name = format!("{}-{}.zip", m.id, m.version);
            dir.parent().unwrap_or(&dir).join(name)
        }
    };
    std::fs::write(&out, bytes).with_context(|| format!("writing {}", out.display()))?;
    outln!(
        "packed {} {} {} into {}",
        m.kind,
        m.id,
        m.version,
        out.display()
    );
    Ok(())
}

/// The source a package carries, compiled as `ljos run` compiles it,
/// into `qml.pack` beside it: what the application loads in place of the
/// source, so that it needs no compiler of its own to run the package.
pub(crate) struct Compiler;

impl SourceCompiler for Compiler {
    fn compile(&self, dir: &Path, _: &Manifest) -> Result<String, String> {
        let options = ljos::build::Options::new();
        let source = options.compile_source(&[dir]).map_err(|e| e.to_string())?;
        let bytes = options.pack(&source, &[dir]).map_err(|e| e.to_string())?;
        std::fs::write(dir.join("qml.pack"), bytes).map_err(|e| e.to_string())?;
        let files = sources(dir);
        let s = if files == 1 { "" } else { "s" };
        Ok(format!("compiled {files} file{s} into qml.pack"))
    }
}

/// The source files under `dir`, which holds only what a package unpacked.
fn sources(dir: &Path) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| {
            let path = entry.path();
            match entry.file_type() {
                Ok(t) if t.is_dir() => sources(&path),
                Ok(t) if t.is_file() => {
                    usize::from(ljos_packages::is_source(&path.to_string_lossy()))
                }
                _ => 0,
            }
        })
        .sum()
}
