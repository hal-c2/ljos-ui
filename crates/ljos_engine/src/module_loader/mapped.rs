//! How much of a library the process has in memory, for the inspector's
//! `app_modules` (docs/research/15-runtime-modules.md §4.5). It is read
//! only when asked: nothing samples it in the background (rule 6).

use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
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

impl MappedSize {
    /// Each of `paths`' mappings in this process, in the order given, from
    /// one reading of `/proc/self/smaps`: the file is as long as the
    /// process has mappings, so a caller asking for several libraries
    /// reads it once. An entry is `None` when that library is not mapped,
    /// and every entry is when smaps cannot be read.
    #[must_use]
    pub fn of_all(paths: &[&Path]) -> Vec<Option<Self>> {
        read_all(paths)
    }
}

#[cfg(target_os = "linux")]
fn read_all(paths: &[&Path]) -> Vec<Option<MappedSize>> {
    // The kernel names a mapping by the file's real path; a module may
    // have been opened through a link (`LJOS_MODULE_PATH`).
    let real: Vec<std::path::PathBuf> = paths
        .iter()
        .map(|p| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()))
        .collect();
    let real: Vec<&Path> = real.iter().map(std::path::PathBuf::as_path).collect();
    match std::fs::read("/proc/self/smaps") {
        Ok(bytes) => parse_all(&String::from_utf8_lossy(&bytes), &real),
        Err(_) => vec![None; paths.len()],
    }
}

/// macOS and Windows have no smaps. Their equivalents (the task's regions,
/// the working set) come with loading modules there, in step D9; until
/// then the size is not known rather than guessed.
#[cfg(not(target_os = "linux"))]
fn read_all(paths: &[&Path]) -> Vec<Option<MappedSize>> {
    vec![None; paths.len()]
}

/// Sums `Rss` and `Pss` over the mappings of each of `paths` in an smaps
/// text, in one pass over it.
#[cfg_attr(not(any(target_os = "linux", test)), allow(dead_code))]
fn parse_all(smaps: &str, paths: &[&Path]) -> Vec<Option<MappedSize>> {
    let mut sizes: Vec<Option<MappedSize>> = vec![None; paths.len()];
    // Which of `paths` the mapping read now is of, if any.
    let mut ours: Option<usize> = None;
    for line in smaps.lines() {
        let Some(first) = line.split_whitespace().next() else {
            continue;
        };
        // A field is `Name:  value kB`; any other line starts a mapping.
        if !first.ends_with(':') {
            ours = mapping_path(line)
                .and_then(|p| paths.iter().position(|want| Path::new(p) == *want));
            if let Some(i) = ours {
                sizes[i].get_or_insert_with(MappedSize::default);
            }
            continue;
        }
        let Some(size) = ours.and_then(|i| sizes[i].as_mut()) else {
            continue;
        };
        match first {
            "Rss:" => size.rss_kib += kib(line),
            "Pss:" => size.pss_kib += kib(line),
            _ => {}
        }
    }
    sizes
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

    use super::{MappedSize, parse_all};

    fn parse(smaps: &str, path: &Path) -> Option<MappedSize> {
        parse_all(smaps, &[path]).pop().flatten()
    }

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
    fn every_library_is_summed_in_one_pass_in_the_order_asked() {
        assert_eq!(
            parse_all(
                SMAPS,
                &[
                    Path::new("/set/lib/libljos_dylib-0123.so"),
                    Path::new("/set/lib/ljos/libljos_pdf.so"),
                    Path::new("/set/lib/ljos/libljos_lottie.so"),
                ]
            ),
            vec![
                Some(MappedSize {
                    rss_kib: 40000,
                    pss_kib: 20000,
                }),
                None,
                Some(MappedSize {
                    rss_kib: 1536,
                    pss_kib: 596,
                }),
            ]
        );
        assert!(parse_all(SMAPS, &[]).is_empty());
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
