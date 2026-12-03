//! Where the pages come from: doc.qt.io, or a directory of saved pages
//! (`--pages`), so a rule can be tried against a page without the network.

use std::{fs, path::PathBuf};

use anyhow::{Context, Result};

pub enum Source {
    Web { base: String },
    Dir(PathBuf),
}

impl Source {
    /// The page's HTML. A saved page is `<dir>/<page>`, named as on the site.
    pub fn page(&self, page: &str) -> Result<String> {
        match self {
            Source::Web { base } => {
                let url = format!("{base}{page}");
                // A plain client name: nothing about who runs the sync.
                let mut response = ureq::get(url.as_str())
                    .header("User-Agent", "ljos-style-sync")
                    .call()
                    .with_context(|| format!("fetching {url}"))?;
                response
                    .body_mut()
                    .read_to_string()
                    .with_context(|| format!("reading {url}"))
            }
            Source::Dir(dir) => {
                let path = dir.join(page);
                fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))
            }
        }
    }
}
