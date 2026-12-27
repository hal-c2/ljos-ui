//! `ljos update`: an update of an installed program's QML, made for that
//! program and checked against what it kept (docs/research/14-tree-shaking.md
//! §7, S9).
//!
//! A shaken program links only what its QML reached when it was built.
//! This compiles a directory of QML as the program's own build would
//! (its shake, root, keep patterns, styles, locales and fonts, read from
//! its kept set), writes what the update reaches into the pack, and says
//! up front whether the program takes it: `fits` and the pack written, or
//! what the program lacks and nothing written, exit status 2 (1 is an
//! update that does not compile). The
//! program checks again before it runs the pack (`ljos::App::update`), so
//! an update made some other way is refused there all the same.
//!
//! The QML is compiled against the toolkit's modules; a program whose
//! build registers native types of its own makes its updates with
//! `ljos::build::Options::write_update`, which takes its `register`.
//!
//! A program built with an update key takes only updates signed with it
//! (ARCHITECTURE §12.2): `--new-key` makes a key, `--sign` signs with it,
//! and an update for such a program that is not given its key is refused
//! up front, exit status 2, before anything is compiled.

use std::path::{Path, PathBuf};

use anyhow::{Context as _, bail};
use ljos::build::{BuildError, EngineOracle, Installed, Options};
use ljos::update::signed;

use crate::stdout::outln;

#[derive(clap::Args)]
pub struct Update {
    /// The directory of the update's QML, with the program's root file
    /// (`Main.qml`).
    #[arg(required_unless_present = "new_key")]
    dir: Option<PathBuf>,
    /// The installed program the update is for: its binary, which carries
    /// what it kept, or the `kept.json` its build wrote beside its pack.
    #[arg(
        long = "for",
        value_name = "PROGRAM",
        required_unless_present = "new_key"
    )]
    program: Option<PathBuf>,
    /// Where to write the update's pack when the program takes it;
    /// without it, only say whether it does.
    #[arg(long, value_name = "FILE")]
    out: Option<PathBuf>,
    /// Sign the update with the key in this file (`--new-key` makes one):
    /// a program built with an update key takes only updates signed with
    /// it.
    #[arg(long, value_name = "KEYFILE")]
    sign: Option<PathBuf>,
    /// Make a key to sign updates with: its secret half into this file
    /// (mode 0600, never written over), its public half into the file of
    /// this name and `.pub`, which a program is built with
    /// (`ljos bundle --update-key`, `ljos check --kept --update-key`).
    #[arg(
        long,
        value_name = "KEYFILE",
        conflicts_with_all = ["dir", "program", "out", "sign"]
    )]
    new_key: Option<PathBuf>,
}

impl Update {
    /// The update of `dir` for `program`, written to `out` if there is one.
    pub fn of(dir: PathBuf, program: PathBuf, out: Option<PathBuf>, sign: Option<PathBuf>) -> Self {
        Self {
            dir: Some(dir),
            program: Some(program),
            out,
            sign,
            new_key: None,
        }
    }

    /// 0 when the program takes the update, 2 when it does not.
    pub fn run(self) -> anyhow::Result<u8> {
        if let Some(file) = &self.new_key {
            new_key(file)?;
            return Ok(0);
        }
        let (Some(dir), Some(program)) = (&self.dir, &self.program) else {
            bail!("ljos update needs a directory and --for, or --new-key");
        };
        if !dir.is_dir() {
            bail!("{} is not a directory", dir.display());
        }
        let installed = installed(program)?;
        // Up front, before anything is compiled: an update the program
        // refuses for its signature is no use however well it fits.
        let seed = match &self.sign {
            Some(file) => Some(read_seed(file)?),
            None => None,
        };
        let public = seed.map(|seed| signed::to_hex(&signed::public_key(&seed)));
        if let Some(key) = &installed.update_key {
            match (&self.sign, &public) {
                (Some(file), Some(found)) if found != key => {
                    outln!(
                        "{}'s key {found} is not the key {} takes updates signed with ({key}): sign with the key file the program was built for",
                        file.display(),
                        program.display()
                    );
                    return Ok(2);
                }
                (None, _) => {
                    outln!(
                        "{} takes only updates signed with its key {key}: sign this one with --sign and the program's key file",
                        program.display()
                    );
                    return Ok(2);
                }
                _ => {}
            }
        }
        let options = Options::for_installed(&installed);
        let dirs = [dir.as_path()];
        let engine = ljos::engine();
        let source = ljos::dev::compile(dir, Some(&engine), ljos::dev::OnError::Fail)
            .with_context(|| format!("{} does not compile", dir.display()))?;
        let oracle = EngineOracle::from_engine(&engine);
        let (pack, wants) = match options.update_pack(&source, &dirs, &engine, &oracle) {
            Ok(made) => made,
            Err(BuildError::Unresolved { names }) => bail!(
                "{}\nnot found, so the update cannot say what it needs of the program",
                names.join("\n")
            ),
            Err(e) => bail!("the update could not be packed: {e}"),
        };
        if let Err(missing) = installed.takes(&wants) {
            outln!("does not fit {}: {missing}", program.display());
            return Ok(2);
        }
        let modules: Vec<&str> = wants.types.keys().map(String::as_str).collect();
        let shaken = if installed.is_shaken() {
            format!("shaken as {}", installed.shake)
        } else {
            "which keeps everything".to_owned()
        };
        outln!(
            "fits {} ({shaken}): reaches {}",
            program.display(),
            if modules.is_empty() {
                "no module".to_owned()
            } else {
                modules.join(", ")
            }
        );
        let signing = seed.zip(public);
        match (&self.out, signing) {
            (Some(out), signing) => {
                let bytes = match &signing {
                    Some((seed, _)) => signed::sign(seed, &pack),
                    None => pack,
                };
                std::fs::write(out, &bytes)
                    .with_context(|| format!("cannot write {}", out.display()))?;
                match signing {
                    Some((_, key)) => outln!(
                        "wrote {} ({} bytes), signed with the key {key}",
                        out.display(),
                        bytes.len()
                    ),
                    None => outln!("wrote {} ({} bytes)", out.display(), bytes.len()),
                }
            }
            (None, Some((_, key))) => outln!("would be signed with the key {key}"),
            (None, None) => {}
        }
        Ok(0)
    }
}

/// Makes a key: its seed into `file` as hex, readable by its owner alone
/// and never written over, and its public half into `file.pub`.
fn new_key(file: &Path) -> anyhow::Result<()> {
    let public_file = public_path(file);
    for path in [file, public_file.as_path()] {
        if path.exists() {
            bail!(
                "{} already exists: a key is never written over, as updates signed with it would no longer be taken",
                path.display()
            );
        }
    }
    let mut seed = [0; signed::SEED_LEN];
    getrandom::fill(&mut seed).map_err(|e| anyhow::anyhow!("no randomness for a key: {e}"))?;
    let public = signed::to_hex(&signed::public_key(&seed));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut out = options
        .open(file)
        .with_context(|| format!("cannot write {}", file.display()))?;
    let wrote =
        std::io::Write::write_all(&mut out, format!("{}\n", signed::to_hex(&seed)).as_bytes());
    // Closed first: an open file cannot be removed on Windows. A seed this
    // call made and could not fill goes, or the next `--new-key` of the same
    // path would be refused for a key no one has.
    drop(out);
    if let Err(e) = wrote {
        let _ = std::fs::remove_file(file);
        return Err(e).with_context(|| format!("cannot write {}", file.display()));
    }
    // Its public half fails closed too, and one that cannot be written
    // takes the seed just written with it, so the next `--new-key` of the
    // same path is not refused for a key no one has the public half of.
    let wrote_public = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&public_file)
    {
        // One this call made and could not fill goes too, as a half-written
        // public half would refuse the next `--new-key` as well; one it did
        // not make is someone else's and stays.
        Ok(mut out) => {
            let wrote = std::io::Write::write_all(&mut out, format!("{public}\n").as_bytes());
            // Closed first: an open file cannot be removed on Windows.
            drop(out);
            if wrote.is_err() {
                let _ = std::fs::remove_file(&public_file);
            }
            wrote
        }
        Err(e) => Err(e),
    };
    if let Err(e) = wrote_public {
        let _ = std::fs::remove_file(file);
        return Err(e).with_context(|| format!("cannot write {}", public_file.display()));
    }
    outln!("wrote {} and {}", file.display(), public_file.display());
    outln!("public key: {public}");
    Ok(())
}

/// The file beside `file` its public half goes into: its name and `.pub`.
fn public_path(file: &Path) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(".pub");
    PathBuf::from(name)
}

/// The seed a key file of [`new_key`]'s holds.
fn read_seed(file: &Path) -> anyhow::Result<[u8; signed::SEED_LEN]> {
    let text = std::fs::read_to_string(file)
        .with_context(|| format!("cannot read the key {}", file.display()))?;
    signed::from_hex(&text).with_context(|| {
        format!(
            "{} is not a key file of `ljos update --new-key` (64 hex digits)",
            file.display()
        )
    })
}

/// The public key `key` is: a `.pub` file of [`new_key`]'s, or the hex
/// itself, as lower-case hex.
pub fn public_key(key: &str) -> anyhow::Result<String> {
    let path = Path::new(key);
    let text = if path.is_file() {
        std::fs::read_to_string(path).with_context(|| format!("cannot read {key}"))?
    } else {
        key.to_owned()
    };
    let bytes = signed::from_hex(&text).with_context(|| {
        format!("{key} is neither a .pub file of `ljos update --new-key` nor 64 hex digits")
    })?;
    Ok(signed::to_hex(&bytes))
}

/// What the program at `path` kept: read out of its binary, or from the
/// `kept.json` its build wrote (`Installed::read` tells which by how the
/// file begins).
fn installed(path: &Path) -> anyhow::Result<Installed> {
    let bytes = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    Installed::read(&bytes).with_context(|| format!("{} is not a kept set", path.display()))
}
