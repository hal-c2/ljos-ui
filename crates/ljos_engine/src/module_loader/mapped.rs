//! How much of a library the process has in memory, for the inspector's
//! `app_modules` (docs/research/15-runtime-modules.md §4.5). It is read
//! only when asked: nothing samples it in the background (rule 6).

use std::path::Path;

/// What a library's mappings hold in memory, summed over every mapping of
/// it (code, read-only data, data), in KiB.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MappedSize {
    /// Resident: the library's pages this process has in memory, whether
    /// other processes share them or not.
    pub rss_kib: u64,
    /// Proportional: each resident page divided among the processes that
    /// map it, so the programs of one set split the runtime between them.
    pub pss_kib: u64,
}

/// `path`'s mappings in this process, from `/proc/self/smaps`; `None`
/// when it is not mapped or smaps cannot be read.
#[cfg(target_os = "linux")]
pub(super) fn of(path: &Path) -> Option<MappedSize> {
    // The kernel names a mapping by the file's real path; a module may
    // have been opened through a link (`LJOS_MODULE_PATH`).
    let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
    let bytes = std::fs::read("/proc/self/smaps").ok()?;
    parse(&String::from_utf8_lossy(&bytes), &path)
}

/// macOS and Windows have no smaps. Their equivalents (the task's regions,
/// the working set) come with loading modules there, in step D9; until
/// then the size is not known rather than guessed.
#[cfg(not(target_os = "linux"))]
pub(super) fn of(_: &Path) -> Option<MappedSize> {
    None
}

/// Sums `Rss` and `Pss` over the mappings of `path` in an smaps text.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn parse(smaps: &str, path: &Path) -> Option<MappedSize> {
    let mut size = MappedSize::default();
    let mut found = false;
    let mut ours = false;
    for line in smaps.lines() {
        let Some(first) = line.split_whitespace().next() else {
            continue;
        };
        // A field is `Name:  value kB`; any other line starts a mapping.
        if !first.ends_with(':') {
            ours = mapping_path(line).is_some_and(|p| Path::new(p) == path);
            found |= ours;
            continue;
        }
        if !ours {
            continue;
        }
        match first {
            "Rss:" => size.rss_kib += kib(line),
            "Pss:" => size.pss_kib += kib(line),
            _ => {}
        }
    }
    found.then_some(size)
}

/// The path of a mapping's first line, `address perms offset dev inode
/// path`: what follows the fifth field, which may hold spaces. `None` for
/// a mapping of no file.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn mapping_path(line: &str) -> Option<&str> {
    let mut rest = line;
    for _ in 0..5 {
        rest = rest.trim_start();
        let end = rest.find(char::is_whitespace)?;
        rest = &rest[end..];
    }
    let path = rest.trim();
    (!path.is_empty()).then_some(path)
}

#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn kib(line: &str) -> u64 {
    line.split_whitespace()
        .nth(1)
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{MappedSize, parse};

    /// Two mappings of the library, one of another, and one of no file,
    /// as Linux 6 writes them (fields after `Pss` cut short).
    const SMAPS: &str = "\
7f5a10000000-7f5a10200000 r--p 00000000 fd:01 1048601                    /set/lib/ljos/libljos_lottie.so
Size:               2048 kB
KernelPageSize:        4 kB
MMUPageSize:           4 kB
Rss:                 512 kB
Pss:                 256 kB
Pss_Dirty:             0 kB
Shared_Clean:        512 kB
VmFlags: rd mr mw me sd
7f5a10200000-7f5a10600000 r-xp 00200000 fd:01 1048601                    /set/lib/ljos/libljos_lottie.so
Size:               4096 kB
Rss:                1024 kB
Pss:                 340 kB
SwapPss:               8 kB
VmFlags: rd ex mr mw me sd
7f5a20000000-7f5a28000000 r-xp 00000000 fd:01 1048600                    /set/lib/libljos_dylib-0123.so
Size:             131072 kB
Rss:               40000 kB
Pss:               20000 kB
VmFlags: rd ex mr mw me sd
7f5a30000000-7f5a30021000 rw-p 00000000 00:00 0
Size:                132 kB
Rss:                  16 kB
Pss:                  16 kB
VmFlags: rd wr mr mw me ac sd
";

    #[test]
    fn a_library_s_mappings_are_summed() {
        assert_eq!(
            parse(SMAPS, Path::new("/set/lib/ljos/libljos_lottie.so")),
            Some(MappedSize {
                rss_kib: 1536,
                pss_kib: 596,
            })
        );
        assert_eq!(
            parse(SMAPS, Path::new("/set/lib/libljos_dylib-0123.so")),
            Some(MappedSize {
                rss_kib: 40000,
                pss_kib: 20000,
            })
        );
    }

    #[test]
    fn a_library_not_mapped_has_no_size() {
        assert_eq!(
            parse(SMAPS, Path::new("/set/lib/ljos/libljos_pdf.so")),
            None
        );
    }

    #[test]
    fn a_path_with_spaces_is_one_path() {
        let smaps = "\
7f00-7f10 r-xp 00000000 fd:01 7   /a set/lib/libx.so
Rss:                   8 kB
Pss:                   4 kB
";
        assert_eq!(
            parse(smaps, Path::new("/a set/lib/libx.so")),
            Some(MappedSize {
                rss_kib: 8,
                pss_kib: 4,
            })
        );
    }
}
