//! A development build follows the developer's saves the computer sends
//! it (`ljos android run --watch`, `ljos_dev::sources`): each is written
//! into the directory of the application's user layer, which applies it
//! with the application's state kept (ARCHITECTURE.md §12.1).

use std::path::PathBuf;

use ljos_dev::sources;

/// The directory below [`sources::DIR_ENV`] the saves go to for an
/// application with no user directory of its own.
const SAVES: &str = "ljos-dev";

/// The user layer the application runs with when it was started to follow
/// saves ([`sources::ENV`]): its own, whose directory the saves go to, or
/// else one of [`SAVES`] over its own files, emptied first so that saves
/// from an earlier run never cover a newer build. Starts the thread that
/// writes them. Without the variable, `user_qml` as it was.
pub(crate) fn follow(user_qml: Option<crate::UserQml>) -> Option<crate::UserQml> {
    let Ok(value) = std::env::var(sources::ENV) else {
        return user_qml;
    };
    let Some((port, token)) = sources::parse_env(&value) else {
        eprintln!(
            "ljos: {} is not `<port> <token>`: saves are not followed",
            sources::ENV
        );
        return user_qml;
    };
    let user_qml = user_qml.unwrap_or_else(|| {
        let dir = std::env::var_os(sources::DIR_ENV)
            .filter(|d| !d.is_empty())
            .map_or_else(|| PathBuf::from("."), PathBuf::from)
            .join(SAVES);
        let _ = std::fs::remove_dir_all(&dir);
        crate::UserQml::dir(dir)
    });
    let dir = user_qml.path().to_owned();
    let token = token.to_owned();
    // Blocks on the connection: nothing runs between two saves.
    let spawned = std::thread::Builder::new()
        .name("ljos-dev-saves".into())
        .spawn(move || {
            let refused = |path: &str, e: std::io::Error| {
                eprintln!("ljos: the developer's save of {path} was not written: {e}");
            };
            let followed = std::net::TcpStream::connect(("127.0.0.1", port))
                .and_then(|connection| sources::follow(connection, &token, &dir, refused));
            if let Err(e) = followed {
                eprintln!("ljos: the developer's saves stopped coming: {e}");
            }
        });
    if let Err(e) = spawned {
        eprintln!("ljos: saves are not followed: {e}");
    }
    Some(user_qml)
}
