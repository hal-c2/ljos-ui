//! What a script's `fetch` does with a `file:` URL (docs/DIALECT.md §4.19,
//! `features/platform/fetch-file.feature`): `GET` and `HEAD` read the file,
//! `PUT` writes it whole (with `If-None-Match: *`, only where no file is)
//! and `DELETE` removes it, on a thread of the
//! platform, as a request to a server is sent.
//!
//! An application reads and writes only where it was let: whoever starts
//! it says where ([`Platform::allow_files`], `ljos run --allow-read` and
//! `--allow-write`). No desktop system guards a file from the programs its
//! user runs, and an application's code may be changed by its user or an
//! agent while it runs, so the one who starts it decides, as Deno's
//! `--allow-read` and `--allow-write` have it. The program's own files, which
//! it ships or mounts, it reads without being let.
//!
//! DECISION: a file that is not there is a `404 Not Found` response, as a
//! name a server does not have is, not a rejection: a status is a
//! response, `ok` or not. A file the application may not reach rejects, as
//! a server that cannot be reached does, and says what lets it.
//!
//! DECISION: the grant is checked on the path as it resolves when the
//! request is served, and the file is then read or written by that path.
//! It holds a script to its directories; it does not hold against another
//! process that swaps a directory under the grant for a link between the
//! check and the write, which would need every step opened relative to
//! the granted directory (`openat` with no links followed). A process that
//! can change the granted tree can already change the files in it.
//!
//! [`Platform::allow_files`]: crate::Platform::allow_files

use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Write as _};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::fetch::{Cancel, FetchError, Method, Request, Response};
use crate::paths::PathEnv;
use crate::platform::{Laid, LaidFile, Platform};

/// What a grant lets an application do with files.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FileAccess {
    /// Read them: `GET` and `HEAD`.
    Read,
    /// Write and remove them: `PUT` and `DELETE`.
    Write,
}

/// Where a grant lets an application read or write.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum FileScope {
    /// Any file the user may reach.
    Anywhere,
    /// The files under this directory, as the application names them (in a
    /// sandbox, its virtual path), and the directory itself.
    Under(PathBuf),
}

/// Where an application may read and write files: nowhere until it is let.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FileGrants {
    read: Vec<FileScope>,
    write: Vec<FileScope>,
}

impl FileGrants {
    pub fn allow(&mut self, access: FileAccess, scope: FileScope) {
        let list = match access {
            FileAccess::Read => &mut self.read,
            FileAccess::Write => &mut self.write,
        };
        if !list.contains(&scope) {
            list.push(scope);
        }
    }

    /// The scopes of `access`, in the order they were given.
    pub fn scopes(&self, access: FileAccess) -> &[FileScope] {
        match access {
            FileAccess::Read => &self.read,
            FileAccess::Write => &self.write,
        }
    }

    /// Whether `path`, a file named as the application names it, is under
    /// one of the scopes of `access`. Both are resolved as `env` sees them,
    /// links and `..` followed, so a name that climbs out of a scope or a
    /// link that leads out of one is not under it. On a thread of its
    /// own: it looks at the disk.
    pub fn lets(&self, access: FileAccess, env: &PathEnv, path: &Path) -> Option<PathBuf> {
        let real = resolve(env, path)?;
        let scopes = self.scopes(access);
        scopes
            .iter()
            .any(|scope| match scope {
                FileScope::Anywhere => true,
                FileScope::Under(dir) => resolve(env, dir).is_some_and(|dir| real.starts_with(dir)),
            })
            .then_some(real)
    }
}

/// `path` as the disk has it: in the sandbox `env` has, if any, with
/// every link and `..` of what is there followed. What is not there yet
/// is named after it, and may not climb. None for a path that names no
/// file of this run.
fn resolve(env: &PathEnv, path: &Path) -> Option<PathBuf> {
    let real = env.real(path).ok()?;
    if !real.is_absolute() {
        return None;
    }
    let mut ancestor = real.as_path();
    let mut missing = Vec::new();
    loop {
        match std::fs::symlink_metadata(ancestor) {
            Ok(_) => break,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                missing.push(ancestor.file_name()?);
                ancestor = ancestor.parent()?;
            }
            Err(_) => return None,
        }
    }
    // `file_name` is None for a path that ends in `..`, which is how a
    // missing name that climbs is refused: it cannot be resolved yet.
    let mut resolved = ancestor.canonicalize().ok()?;
    for name in missing.into_iter().rev() {
        if Path::new(name)
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        {
            return None;
        }
        resolved.push(name);
    }
    Some(resolved)
}

/// The local file a URL names, as the Engine thread finds it.
pub(crate) enum Target {
    /// One of the program's own files, held in memory.
    Bytes(Vec<u8>),
    /// One of the program's own files, on disk.
    Own(PathBuf),
    /// A file laid over one of the program's.
    Laid(LaidFile),
    /// What was laid over one of the program's files was refused.
    Refused,
    /// A path, as the application names it.
    Path(PathBuf),
}

/// What `url` names among the local files: the program's own files first,
/// then a `file:` URL's path. None for a URL a server answers.
pub(crate) fn target(platform: &Platform, url: &str) -> Option<Target> {
    match platform.laid_over(url) {
        Some(Laid::File(file)) => return Some(Target::Laid(file)),
        Some(Laid::Refused) => return Some(Target::Refused),
        None => {}
    }
    if let Some(bytes) = platform.resource(url) {
        return Some(Target::Bytes(bytes.to_vec()));
    }
    if let Some(path) = platform.own_mounted_file(url) {
        return Some(Target::Own(path));
    }
    let scheme = url.split_once(':').map(|(scheme, _)| scheme)?;
    if !scheme.eq_ignore_ascii_case("file") {
        return None;
    }
    // `file:` and `FILE:` are one scheme; the engine reads the lower case.
    let url = format!("file:{}", &url[scheme.len() + 1..]);
    Some(Target::Path(
        ljos_engine::url_path(&url).unwrap_or_default(),
    ))
}

/// Answers `request` for the file `target` names, with what `grants`
/// let, on a thread of its own. A write or removal stopped by `cancel`
/// before its last look at it, just before the rename or the unlink,
/// does not change the disk; one stopped after that is done, and only
/// its answer is dropped.
pub(crate) fn serve(
    request: &Request,
    target: Target,
    grants: &FileGrants,
    env: &PathEnv,
    cancel: &Cancel,
) -> Result<Response, FetchError> {
    let url = request.url.as_str();
    let access = match request.method {
        Method::Get | Method::Head => FileAccess::Read,
        Method::Put | Method::Delete => FileAccess::Write,
        other => {
            return Err(FetchError::Failed(format!(
                "a file: URL has no {other}: GET and HEAD read the file, PUT writes it and \
                 DELETE removes it"
            )));
        }
    };
    let head = request.method == Method::Head;
    let path = match target {
        Target::Bytes(bytes) if access == FileAccess::Read => {
            return Ok(file_response(url, bytes.len() as u64, bytes, head));
        }
        Target::Own(path) if access == FileAccess::Read => return read(url, &path, head),
        Target::Laid(file) if access == FileAccess::Read => {
            let bytes = file
                .read()
                .map_err(|err| FetchError::Failed(format!("{url} cannot be read: {err}")))?;
            return Ok(file_response(url, bytes.len() as u64, bytes, head));
        }
        Target::Refused if access == FileAccess::Read => {
            return Err(FetchError::Failed(format!("{url} was refused")));
        }
        Target::Path(path) => path,
        // The program's own files are what it ships: a script reads them
        // and changes them nowhere.
        _ => {
            return Err(FetchError::Failed(format!(
                "{url} is one of the program's own files, which a script reads and does not write"
            )));
        }
    };
    let Some(real) = grants.lets(access, env, &path) else {
        let (verb, flag) = match access {
            FileAccess::Read => ("read", "--allow-read"),
            FileAccess::Write => ("write", "--allow-write"),
        };
        return Err(FetchError::Failed(format!(
            "the application may not {verb} {url}: `ljos run {flag}=DIR` lets it {verb} the files under DIR"
        )));
    };
    if access == FileAccess::Write && cancel.is_cancelled() {
        return Err(Cancel::error(request));
    }
    match request.method {
        Method::Put if if_none_match_any(request) => make(request, &real, cancel),
        Method::Put => write(request, &real, cancel),
        Method::Delete => remove(request, &real, cancel),
        _ => read(url, &real, head),
    }
}

fn read(url: &str, path: &Path, head: bool) -> Result<Response, FetchError> {
    let failed = |err: io::Error| FetchError::Failed(format!("{url} cannot be read: {err}"));
    let meta = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(status(404)),
        Err(err) => return Err(failed(err)),
    };
    if meta.is_dir() {
        return Err(FetchError::Failed(format!(
            "{url} is a directory, not a file"
        )));
    }
    // A device is read without end and a pipe waits for a writer, on a
    // thread nothing can stop: neither is a file to answer with.
    if !meta.is_file() {
        return Err(FetchError::Failed(format!("{url} is not a regular file")));
    }
    if head {
        return Ok(file_response(url, meta.len(), Vec::new(), true));
    }
    let bytes = std::fs::read(path).map_err(failed)?;
    Ok(file_response(url, bytes.len() as u64, bytes, false))
}

/// The number of the next file a write makes beside the file it writes.
static NEXT: AtomicU64 = AtomicU64::new(0);

/// Writes `body` as the whole of the file at `path`: into a file beside
/// it, then over it, so a reader sees the old file or the new one and
/// never half of one.
fn write(request: &Request, path: &Path, cancel: &Cancel) -> Result<Response, FetchError> {
    let (url, body) = (request.url.as_str(), request.body.as_slice());
    let failed = |err: io::Error| FetchError::Failed(format!("{url} cannot be written: {err}"));
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(FetchError::Failed(format!("{url} names no file")));
    };
    if !dir.is_dir() {
        return Err(FetchError::Failed(format!(
            "{url} cannot be written: its directory is not there"
        )));
    }
    let old = match std::fs::metadata(path) {
        Ok(meta) if meta.is_dir() => {
            return Err(FetchError::Failed(format!(
                "{url} is a directory, not a file"
            )));
        }
        // A pipe or a device is no file to put a file over.
        Ok(meta) if !meta.is_file() => {
            return Err(FetchError::Failed(format!("{url} is not a regular file")));
        }
        Ok(meta) => Some(meta),
        Err(err) if err.kind() == io::ErrorKind::NotFound => None,
        Err(err) => return Err(failed(err)),
    };
    // A file replaced is no more readable while it is written than it was.
    let (beside, mut file) = create_beside(dir, name, old.is_some()).map_err(failed)?;
    let written = (|| {
        file.write_all(body)?;
        // What the file was let be (read by others, run) it stays.
        if let Some(old) = &old {
            file.set_permissions(old.permissions())?;
        }
        drop(file);
        // The last look at an abort: one after it is too late to stop the
        // rename, and only drops the answer.
        if cancel.is_cancelled() {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
        }
        std::fs::rename(&beside, path)
    })();
    if let Err(err) = written {
        // The half-made file is the write's own; it is all there is to undo.
        let _ = std::fs::remove_file(&beside);
        if cancel.is_cancelled() {
            return Err(Cancel::error(request));
        }
        return Err(failed(err));
    }
    // RFC 9110 §9.3.4: a new resource is Created, a replaced one has
    // nothing more to say.
    Ok(status(if old.is_some() { 204 } else { 201 }))
}

/// Whether `request` asks for `If-None-Match: *`: that it be served only
/// when no file is there (RFC 9110 §13.1.2). `*` is that only as the
/// whole field; a list of entity tags, one of them `*` or not, never
/// matches a file, which has none, so it asks for nothing.
fn if_none_match_any(request: &Request) -> bool {
    request
        .headers
        .iter()
        .any(|(name, value)| name.eq_ignore_ascii_case("if-none-match") && value.trim() == "*")
}

/// A `PUT` with `If-None-Match: *`: writes `body` as a new file at `path`,
/// or answers `412 Precondition Failed` when a file is there, a link too.
/// The file is written beside it and then linked into place, and the link
/// is refused where the name is taken, so of two writers only one makes
/// it, with no look first that another could pass between, and a reader
/// sees no file or the whole of one. Only write access is needed.
fn make(request: &Request, path: &Path, cancel: &Cancel) -> Result<Response, FetchError> {
    let (url, body) = (request.url.as_str(), request.body.as_slice());
    let failed = |err: io::Error| FetchError::Failed(format!("{url} cannot be written: {err}"));
    let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
        return Err(FetchError::Failed(format!("{url} names no file")));
    };
    if !dir.is_dir() {
        return Err(FetchError::Failed(format!(
            "{url} cannot be written: its directory is not there"
        )));
    }
    // A name that is taken is answered before anything is written; the
    // link below still decides, as another writer may come between.
    if std::fs::symlink_metadata(path).is_ok() {
        return Ok(status(412));
    }
    let (beside, mut file) = create_beside(dir, name, false).map_err(failed)?;
    let made = (|| {
        file.write_all(body)?;
        drop(file);
        if cancel.is_cancelled() {
            return Err(io::Error::new(io::ErrorKind::Interrupted, "cancelled"));
        }
        match std::fs::hard_link(&beside, path) {
            // A file system that makes no links (FAT, exFAT, some network
            // and FUSE ones) answers in its own ways; writing in place is
            // still create-new, and what really failed fails again there.
            Err(err) if err.kind() != io::ErrorKind::AlreadyExists => write_new(path, body),
            done => done,
        }
    })();
    // The file beside is the write's own: linked, the name holds it too;
    // not, it is all there is to undo.
    let _ = std::fs::remove_file(&beside);
    match made {
        Ok(()) => Ok(status(201)),
        Err(err) if err.kind() == io::ErrorKind::AlreadyExists => Ok(status(412)),
        Err(_) if cancel.is_cancelled() => Err(Cancel::error(request)),
        Err(err) => Err(failed(err)),
    }
}

/// Where the file system makes no links, the file is opened create-new at
/// its name and written there: still made by one writer alone, but a
/// reader may see it before the last of it is written.
fn write_new(path: &Path, body: &[u8]) -> io::Result<()> {
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    let written = file.write_all(body);
    if written.is_err() {
        drop(file);
        let _ = std::fs::remove_file(path);
    }
    written
}

/// A new file beside the one named `name` in `dir`, made by this write
/// alone: a name already taken, a link too, is passed over rather than
/// written through. `private`, only its owner may read it until it is
/// given the permissions of the file it replaces.
fn create_beside(dir: &Path, name: &OsStr, private: bool) -> io::Result<(PathBuf, File)> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    if private {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    #[cfg(not(unix))]
    let _ = private;
    let mut taken = None;
    for _ in 0..100 {
        let mut beside = name.to_owned();
        beside.push(format!(
            ".{}-{}.part",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let beside = dir.join(beside);
        match options.open(&beside) {
            Ok(file) => return Ok((beside, file)),
            Err(err) if err.kind() == io::ErrorKind::AlreadyExists => taken = Some(err),
            Err(err) => return Err(err),
        }
    }
    Err(taken.unwrap_or_else(|| io::Error::other("no name beside it is free")))
}

fn remove(request: &Request, path: &Path, cancel: &Cancel) -> Result<Response, FetchError> {
    let url = request.url.as_str();
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => Err(FetchError::Failed(format!(
            "{url} is a directory, not a file"
        ))),
        Ok(_) if cancel.is_cancelled() => Err(Cancel::error(request)),
        Ok(_) => match std::fs::remove_file(path) {
            Ok(()) => Ok(status(204)),
            Err(err) => Err(FetchError::Failed(format!(
                "{url} cannot be removed: {err}"
            ))),
        },
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(status(404)),
        Err(err) => Err(FetchError::Failed(format!(
            "{url} cannot be removed: {err}"
        ))),
    }
}

fn status(status: u16) -> Response {
    Response {
        status,
        headers: Vec::new(),
        body: Vec::new(),
        url: None,
    }
}

/// A file read: its length, and its type as its name says it, or
/// `application/octet-stream`, bytes of no type named (RFC 9110 §8.3).
/// `HEAD` has the headers alone.
fn file_response(url: &str, len: u64, body: Vec<u8>, head: bool) -> Response {
    let kind = content_type(url).unwrap_or("application/octet-stream");
    let headers = vec![
        ("content-length".to_owned(), len.to_string()),
        ("content-type".to_owned(), kind.to_owned()),
    ];
    Response {
        status: 200,
        headers,
        body: if head { Vec::new() } else { body },
        url: None,
    }
}

/// The media type a file's name says, for the kinds a script reads most;
/// None for others.
fn content_type(url: &str) -> Option<&'static str> {
    let name = url.rsplit('/').next()?;
    let (_, extension) = name.rsplit_once('.')?;
    Some(match extension.to_ascii_lowercase().as_str() {
        "json" => "application/json",
        "txt" | "text" | "log" => "text/plain",
        "md" => "text/markdown",
        "csv" => "text/csv",
        "html" | "htm" => "text/html",
        "css" => "text/css",
        "js" | "mjs" => "text/javascript",
        "xml" => "application/xml",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "pdf" => "application/pdf",
        "eml" => "message/rfc822",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ljos-file-access-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.canonicalize().unwrap()
    }

    fn get(url: &str) -> Request {
        Request::get(url)
    }

    #[test]
    fn a_read_outside_every_scope_is_refused_and_inside_one_is_read() {
        let root = dir("scopes");
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("docs/a.txt"), "a").unwrap();
        std::fs::write(root.join("b.txt"), "b").unwrap();
        let env = PathEnv::default();
        let mut grants = FileGrants::default();
        grants.allow(FileAccess::Read, FileScope::Under(root.join("docs")));
        let inside = serve(
            &get("file:///a.txt"),
            Target::Path(root.join("docs/a.txt")),
            &grants,
            &env,
            &Cancel::new(),
        )
        .unwrap();
        assert_eq!(inside.body, b"a");
        for path in [root.join("b.txt"), root.join("docs/../b.txt")] {
            let refused = serve(
                &get("file:///b.txt"),
                Target::Path(path),
                &grants,
                &env,
                &Cancel::new(),
            );
            assert!(
                matches!(&refused, Err(FetchError::Failed(m)) if m.contains("may not read")),
                "{refused:?}"
            );
        }
        // A scope to read is no scope to write.
        let put = Request::new(Method::Put, "file:///docs/c.txt").body("c");
        assert!(
            serve(
                &put,
                Target::Path(root.join("docs/c.txt")),
                &grants,
                &env,
                &Cancel::new()
            )
            .is_err()
        );
        assert!(!root.join("docs/c.txt").exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_link_out_of_a_scope_is_not_in_it() {
        let root = dir("link");
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::write(root.join("secret.txt"), "s").unwrap();
        std::os::unix::fs::symlink(root.join("secret.txt"), root.join("docs/s.txt")).unwrap();
        let mut grants = FileGrants::default();
        grants.allow(FileAccess::Read, FileScope::Under(root.join("docs")));
        let refused = serve(
            &get("file:///docs/s.txt"),
            Target::Path(root.join("docs/s.txt")),
            &grants,
            &PathEnv::default(),
            &Cancel::new(),
        );
        assert!(refused.is_err(), "{refused:?}");
    }

    #[test]
    fn a_write_replaces_the_whole_file_and_leaves_nothing_beside_it() {
        let root = dir("write");
        let mut grants = FileGrants::default();
        grants.allow(FileAccess::Write, FileScope::Anywhere);
        let env = PathEnv::default();
        let file = root.join("out.txt");
        let put = |body: &str| {
            let request = Request::new(Method::Put, "file:///out.txt").body(body);
            serve(
                &request,
                Target::Path(file.clone()),
                &grants,
                &env,
                &Cancel::new(),
            )
            .unwrap()
        };
        assert_eq!(put("a long first text").status, 201);
        assert_eq!(put("short").status, 204);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "short");
        let names: Vec<_> = std::fs::read_dir(&root).unwrap().collect();
        assert_eq!(names.len(), 1);
    }

    #[test]
    fn if_none_match_any_makes_the_file_only_where_none_is() {
        let root = dir("make");
        let mut grants = FileGrants::default();
        grants.allow(FileAccess::Write, FileScope::Anywhere);
        let env = PathEnv::default();
        let file = root.join("out.txt");
        let put = |if_none_match: &str, body: &str| {
            let request = Request::new(Method::Put, "file:///out.txt")
                .header("If-None-Match", if_none_match)
                .body(body);
            serve(
                &request,
                Target::Path(file.clone()),
                &grants,
                &env,
                &Cancel::new(),
            )
            .unwrap()
            .status
        };
        assert_eq!(put("*", "first"), 201);
        assert_eq!(put(" * ", "second"), 412);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "first");
        // A list of entity tags never matches a file, which has none.
        assert_eq!(put("\"abc\"", "third"), 204);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "third");
        // `*` is "any" only as the whole field; in a list it is a
        // malformed tag, which matches nothing either.
        assert_eq!(put("\"abc\", *", "fourth"), 204);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "fourth");
        let names: Vec<_> = std::fs::read_dir(&root).unwrap().collect();
        assert_eq!(names.len(), 1, "{names:?}");
    }

    /// A link at the name is a file there: a create-only write neither
    /// follows nor replaces it. One that leads nowhere is refused before
    /// that, as any write through it is, since where it leads cannot be
    /// told to be where the application may write.
    #[cfg(unix)]
    #[test]
    fn if_none_match_any_does_not_write_through_a_link() {
        let root = dir("make-link");
        let mut grants = FileGrants::default();
        grants.allow(FileAccess::Write, FileScope::Anywhere);
        let put = |link: &Path| {
            let request = Request::new(Method::Put, "file:///out.txt")
                .header("if-none-match", "*")
                .body("x");
            serve(
                &request,
                Target::Path(link.to_path_buf()),
                &grants,
                &PathEnv::default(),
                &Cancel::new(),
            )
        };
        std::fs::write(root.join("kept.txt"), "kept").unwrap();
        let link = root.join("out.txt");
        std::os::unix::fs::symlink(root.join("kept.txt"), &link).unwrap();
        assert_eq!(put(&link).unwrap().status, 412);
        assert_eq!(
            std::fs::read_to_string(root.join("kept.txt")).unwrap(),
            "kept"
        );
        let dangling = root.join("gone.txt");
        std::os::unix::fs::symlink(root.join("nowhere.txt"), &dangling).unwrap();
        assert!(put(&dangling).is_err());
        assert!(!root.join("nowhere.txt").exists());
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 3);
    }

    /// Another writer may take the name after `make`'s first look: what
    /// decides is the link, and the create-new write where there are no
    /// links, and both refuse a name that is taken.
    #[test]
    fn what_makes_the_file_refuses_a_name_another_writer_took() {
        let root = dir("make-race");
        let path = root.join("out.txt");
        std::fs::write(&path, "early").unwrap();
        let (beside, file) = create_beside(&root, OsStr::new("out.txt"), false).unwrap();
        drop(file);
        let linked = std::fs::hard_link(&beside, &path);
        std::fs::remove_file(&beside).unwrap();
        assert_eq!(linked.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        let written = write_new(&path, b"late");
        assert_eq!(written.unwrap_err().kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "early");
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
    }

    #[test]
    fn a_file_whose_name_says_no_type_is_octet_stream() {
        let root = dir("octet");
        let mut grants = FileGrants::default();
        grants.allow(FileAccess::Read, FileScope::Under(root.clone()));
        for name in ["data.bin", "README", "backup.tar.gz"] {
            std::fs::write(root.join(name), "x").unwrap();
            for method in [Method::Get, Method::Head] {
                let url = format!("file:///{name}");
                let reply = serve(
                    &Request::new(method, url.as_str()),
                    Target::Path(root.join(name)),
                    &grants,
                    &PathEnv::default(),
                    &Cancel::new(),
                )
                .unwrap();
                assert!(
                    reply.headers.contains(&(
                        "content-type".to_owned(),
                        "application/octet-stream".to_owned()
                    )),
                    "{method} {name}: {:?}",
                    reply.headers
                );
            }
        }
    }

    /// A device or a pipe is read without end or waited on forever.
    #[cfg(unix)]
    #[test]
    fn what_is_not_a_regular_file_is_not_read() {
        let mut grants = FileGrants::default();
        grants.allow(FileAccess::Read, FileScope::Anywhere);
        for method in [Method::Get, Method::Head] {
            let refused = serve(
                &Request::new(method, "file:///dev/zero"),
                Target::Path(PathBuf::from("/dev/zero")),
                &grants,
                &PathEnv::default(),
                &Cancel::new(),
            );
            assert!(
                matches!(&refused, Err(FetchError::Failed(m)) if m.contains("not a regular file")),
                "{refused:?}"
            );
        }
    }

    #[test]
    fn a_cancelled_write_or_removal_leaves_the_disk_as_it_was() {
        let root = dir("cancel");
        let mut grants = FileGrants::default();
        grants.allow(FileAccess::Write, FileScope::Anywhere);
        let cancel = Cancel::new();
        cancel.cancel();
        let file = root.join("kept.txt");
        std::fs::write(&file, "kept").unwrap();
        let put = Request::new(Method::Put, "file:///kept.txt").body("lost");
        let delete = Request::new(Method::Delete, "file:///kept.txt");
        for request in [put, delete] {
            let stopped = serve(
                &request,
                Target::Path(file.clone()),
                &grants,
                &PathEnv::default(),
                &cancel,
            );
            assert!(stopped.is_err(), "{stopped:?}");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), "kept");
        }
        let fresh = root.join("new.txt");
        let put = Request::new(Method::Put, "file:///new.txt").body("x");
        assert!(
            serve(
                &put,
                Target::Path(fresh.clone()),
                &grants,
                &PathEnv::default(),
                &cancel
            )
            .is_err()
        );
        assert!(!fresh.exists());
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
    }

    /// A link already at the name a write's own file takes is not followed
    /// out of the grant.
    #[cfg(unix)]
    #[test]
    fn a_write_does_not_follow_what_is_already_at_its_own_files_name() {
        let root = dir("part-link");
        std::fs::create_dir_all(root.join("docs")).unwrap();
        let outside = root.join("outside.txt");
        std::fs::write(&outside, "outside").unwrap();
        let first = NEXT.load(Ordering::Relaxed);
        for n in first..first + 64 {
            let part = root.join(format!("docs/out.txt.{}-{n}.part", std::process::id()));
            std::os::unix::fs::symlink(&outside, part).unwrap();
        }
        let mut grants = FileGrants::default();
        grants.allow(FileAccess::Write, FileScope::Under(root.join("docs")));
        let put = Request::new(Method::Put, "file:///docs/out.txt").body("inside");
        let written = serve(
            &put,
            Target::Path(root.join("docs/out.txt")),
            &grants,
            &PathEnv::default(),
            &Cancel::new(),
        );
        assert_eq!(std::fs::read_to_string(&outside).unwrap(), "outside");
        assert_eq!(written.map(|r| r.status), Ok(201));
        assert_eq!(
            std::fs::read_to_string(root.join("docs/out.txt")).unwrap(),
            "inside"
        );
        assert!(
            !std::fs::symlink_metadata(root.join("docs/out.txt"))
                .unwrap()
                .is_symlink()
        );
    }

    /// A pipe or a device at the name is not replaced by a file.
    #[cfg(unix)]
    #[test]
    fn a_write_over_what_is_not_a_regular_file_is_refused() {
        let root = dir("put-fifo");
        let fifo = root.join("pipe");
        // The call, not the `mkfifo` program: iOS has no programs to run.
        let path = std::ffi::CString::new(fifo.as_os_str().as_encoded_bytes()).unwrap();
        // SAFETY: `path` is a C string that outlives the call.
        assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
        let mut grants = FileGrants::default();
        grants.allow(FileAccess::Write, FileScope::Anywhere);
        let put = Request::new(Method::Put, "file:///pipe").body("x");
        let refused = serve(
            &put,
            Target::Path(fifo.clone()),
            &grants,
            &PathEnv::default(),
            &Cancel::new(),
        );
        assert!(
            matches!(&refused, Err(FetchError::Failed(m)) if m.contains("not a regular file")),
            "{refused:?}"
        );
        use std::os::unix::fs::FileTypeExt as _;
        assert!(
            std::fs::symlink_metadata(&fifo)
                .unwrap()
                .file_type()
                .is_fifo()
        );
    }

    #[test]
    fn a_removal_stopped_after_its_file_is_found_leaves_it() {
        let root = dir("remove-cancel");
        let file = root.join("kept.txt");
        std::fs::write(&file, "kept").unwrap();
        let cancel = Cancel::new();
        cancel.cancel();
        let delete = Request::new(Method::Delete, "file:///kept.txt");
        assert!(remove(&delete, &file, &cancel).is_err());
        assert!(file.exists());
    }

    /// The bytes that replace a file others may not read are not open to
    /// them while they are written.
    #[cfg(unix)]
    #[test]
    fn the_file_beside_one_it_replaces_is_its_owners_alone() {
        use std::os::unix::fs::PermissionsExt as _;
        let root = dir("private-part");
        let (part, _file) = create_beside(&root, OsStr::new("secret.txt"), true).unwrap();
        let mode = std::fs::metadata(&part).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    #[test]
    fn a_method_a_file_has_not_is_refused_before_anything_is_looked_at() {
        let request = Request::new(Method::Post, "file:///x");
        let refused = serve(
            &request,
            Target::Path(PathBuf::from("/x")),
            &FileGrants::default(),
            &PathEnv::default(),
            &Cancel::new(),
        );
        assert!(matches!(refused, Err(FetchError::Failed(m)) if m.contains("has no POST")));
    }

    #[test]
    fn the_programs_own_files_are_read_without_a_grant_and_never_written() {
        let grants = FileGrants::default();
        let env = PathEnv::default();
        let read = serve(
            &get("file:///own.json"),
            Target::Bytes(b"{}".to_vec()),
            &grants,
            &env,
            &Cancel::new(),
        )
        .unwrap();
        assert_eq!(read.status, 200);
        assert!(
            read.headers
                .contains(&("content-type".to_owned(), "application/json".to_owned()))
        );
        let put = Request::new(Method::Put, "file:///own.json").body("x");
        assert!(
            serve(
                &put,
                Target::Bytes(Vec::new()),
                &grants,
                &env,
                &Cancel::new()
            )
            .is_err()
        );
    }
}
