//! A Monorepo template's files for one of its frameworks
//! ([`crate::catalog::Framework`]): the API App drawn from the framework's
//! single-app template, so no API is kept twice.
//!
//! `templates/monorepo` holds the Monorepo's own files: its root, its
//! other Apps, and what its API App adds wherever it is built (the
//! contract's export and the tests that drive the API through the Rust
//! Client). `templates/monorepo/frameworks/<template>/` holds what differs
//! by framework (the root `Cargo.lock`, and the tests that start that
//! framework's server). A framework's project is, by path:
//!
//! 1. the framework's own directory, over
//! 2. the Monorepo's own files, over
//! 3. the single-app template's files under `apps/api/`, but those the
//!    Monorepo keeps at its root ([`KEPT_AT_THE_ROOT`]), its manifest
//!    made a workspace member that tests through the Rust Client
//!    ([`member_manifest`]).
//!
//! The Monorepo's own files name the API package and crate as the default
//! framework's template does (`axum-api`, `axum_api`); another framework's
//! project names its own there, as `init` renames them after the project.

use std::collections::BTreeMap;
use std::sync::OnceLock;

use crate::File;
use crate::catalog::{TEMPLATES, Template};
use crate::rename::rename_identifiers;

/// Where a framework's own files sit in the Monorepo template.
const FRAMEWORKS_DIR: &str = "frameworks/";

/// Where the API App sits in a Monorepo.
const API_DIR: &str = "apps/api/";

/// A single-app template's files the Monorepo keeps at its root, not in
/// the App: the lock file (the workspace's), the CI workflow (the root's
/// `.github/workflows/api.yml`), the image's ignore file (the Monorepo
/// builds from the root, with `Dockerfile.dockerignore`), the toolchain
/// pin, the editor settings and the line-ending rules (`.gitattributes`,
/// the root's over every App).
pub(crate) const KEPT_AT_THE_ROOT: &[&str] = &[
    "Cargo.lock",
    ".github/",
    ".dockerignore",
    ".vscode/",
    "rust-toolchain.toml",
    ".gitattributes",
];

/// Whether `path` is `entry`, or under it when `entry` ends in `/`.
fn covers(entry: &str, path: &str) -> bool {
    match entry.strip_suffix('/') {
        Some(dir) => path
            .strip_prefix(dir)
            .is_some_and(|rest| rest.starts_with('/')),
        None => path == entry,
    }
}

/// The package a template's manifest declares, `name = "…"` under
/// `[package]`.
pub(crate) fn package(files: &'static [File]) -> Option<&'static str> {
    let manifest = files
        .iter()
        .find(|file| file.path == "Cargo.toml.template")?;
    let text = std::str::from_utf8(manifest.bytes).ok()?;
    let mut in_package = false;
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            in_package = line == "[package]";
        } else if in_package && let Some(value) = line.strip_prefix("name = \"") {
            return value.strip_suffix('"');
        }
    }
    None
}

/// The comment the Monorepo's API manifest gives its dev-dependencies.
const CLIENT_COMMENT: &str = "\
# The generated Rust client (`clients/rust`) drives `tests/client/` against the
# API on a real socket, so the contract, the client and the server agree.
";

/// The Rust Client, as the API App's dev-dependency.
const CLIENT_DEPENDENCY: &str = "api-client = { path = \"../../clients/rust\" }\n";

/// The trailer that makes a single-app project a workspace of its own.
const OWN_WORKSPACE: &str = "\
# The project is a workspace of its own: it never joins the one it was
# created in.
[workspace]
";

/// A single-app template's manifest as the Monorepo's API App: a member
/// of the root workspace (its own `[workspace]` gone), with the Rust
/// Client as a dev-dependency. `None` when the manifest is not laid out as
/// the templates lay theirs out.
pub(crate) fn member_manifest(manifest: &str) -> Option<String> {
    let manifest = manifest.replace("\r\n", "\n");
    let manifest = match manifest.strip_suffix(OWN_WORKSPACE) {
        Some(rest) => rest.trim_end_matches('\n').to_owned() + "\n",
        None => manifest,
    };
    if let Some(at) = manifest.find("\n[dev-dependencies]\n") {
        let header_end = at + "\n[dev-dependencies]\n".len();
        return Some(format!(
            "{}\n{CLIENT_COMMENT}[dev-dependencies]\n{CLIENT_DEPENDENCY}{}",
            &manifest[..at],
            &manifest[header_end..]
        ));
    }
    let at = manifest.find("\n[lints.rust]\n")?;
    Some(format!(
        "{}\n{CLIENT_COMMENT}[dev-dependencies]\n{CLIENT_DEPENDENCY}{}",
        &manifest[..at],
        &manifest[at..]
    ))
}

/// A file whose path or contents [`compose`] made: leaked once, for the
/// process, so every composition is a `&'static [File]` as an embedded
/// template is.
fn leak_file(path: String, bytes: Vec<u8>) -> File {
    File {
        path: Box::leak(path.into_boxed_str()),
        bytes: Box::leak(bytes.into_boxed_slice()),
    }
}

/// Why a Monorepo template can't be composed: a template bug the catalog's
/// tests catch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ComposeError {
    /// A template the composition needs is not embedded.
    Missing(&'static str),
    /// A single-app template's manifest declares no package, or is not
    /// laid out as [`member_manifest`] expects.
    Manifest(&'static str),
}

/// The files of the Monorepo template `monorepo` built with the
/// single-app template `single`, sorted by path. `default` is the
/// default framework's single-app template, whose package and crate the
/// Monorepo's own files name.
pub(crate) fn compose(
    monorepo: &'static [File],
    single: &'static [File],
    default: &'static [File],
    framework_dir: &str,
) -> Result<Vec<File>, ComposeError> {
    let from = package(default).ok_or(ComposeError::Manifest("the default framework's"))?;
    let to = package(single).ok_or(ComposeError::Manifest("the framework's"))?;
    let (from_crate, to_crate) = (from.replace('-', "_"), to.replace('-', "_"));
    let renamed: [(&'static str, &str); 2] = [
        (from, to),
        (Box::leak(from_crate.into_boxed_str()), &to_crate),
    ];
    let mut files: BTreeMap<String, File> = BTreeMap::new();
    // 3. The single-app template under `apps/api/`.
    for file in single {
        if KEPT_AT_THE_ROOT
            .iter()
            .any(|entry| covers(entry, file.path))
        {
            continue;
        }
        let path = format!("{API_DIR}{}", file.path);
        let file = if file.path == "Cargo.toml.template" {
            let text = std::str::from_utf8(file.bytes)
                .map_err(|_| ComposeError::Manifest("the framework's"))?;
            let manifest =
                member_manifest(text).ok_or(ComposeError::Manifest("the framework's"))?;
            leak_file(path.clone(), manifest.into_bytes())
        } else {
            leak_file(path.clone(), file.bytes.to_vec())
        };
        files.insert(path, file);
    }
    // 2. The Monorepo's own files, naming the framework's package.
    let own_dir = format!("{FRAMEWORKS_DIR}{framework_dir}/");
    for file in monorepo {
        if file.path.starts_with(FRAMEWORKS_DIR) {
            continue;
        }
        let bytes = match std::str::from_utf8(file.bytes) {
            Ok(text) if from != to => rename_identifiers(text, &renamed).into_bytes(),
            _ => file.bytes.to_vec(),
        };
        files.insert(file.path.to_owned(), leak_file(file.path.to_owned(), bytes));
    }
    // 1. The framework's own files.
    for file in monorepo {
        if let Some(path) = file.path.strip_prefix(&own_dir) {
            files.insert(
                path.to_owned(),
                leak_file(path.to_owned(), file.bytes.to_vec()),
            );
        }
    }
    Ok(files.into_values().collect())
}

/// Each Monorepo template's files per framework, composed once.
type Compositions = Vec<(&'static str, &'static str, &'static [File])>;

/// Every composition: (the Monorepo template, the framework, its files).
fn compositions() -> &'static Result<Compositions, ComposeError> {
    static COMPOSED: OnceLock<Result<Compositions, ComposeError>> = OnceLock::new();
    COMPOSED.get_or_init(|| {
        let embedded = |template: &Template| {
            crate::find(template.dir)
                .map(|embedded| embedded.files)
                .ok_or(ComposeError::Missing(template.dir))
        };
        let single = |name: &'static str| {
            TEMPLATES
                .iter()
                .find(|template| template.name == name)
                .ok_or(ComposeError::Missing(name))
                .and_then(embedded)
        };
        let mut composed = Vec::new();
        for template in TEMPLATES.iter().filter(|t| !t.frameworks.is_empty()) {
            let monorepo = embedded(template)?;
            let default = single(template.frameworks[0].template)?;
            for framework in template.frameworks {
                let files = compose(
                    monorepo,
                    single(framework.template)?,
                    default,
                    framework.template,
                )?;
                composed.push((
                    template.name,
                    framework.name,
                    &*Box::leak(files.into_boxed_slice()),
                ));
            }
        }
        Ok(composed)
    })
}

/// The files of the Monorepo template `template` built with `framework`;
/// `None` for no such pair, or when the composition is broken (a template
/// bug the catalog's tests catch).
pub(crate) fn files(template: &str, framework: &str) -> Option<&'static [File]> {
    compositions()
        .as_ref()
        .ok()?
        .iter()
        .find(|(t, f, _)| *t == template && *f == framework)
        .map(|(_, _, files)| *files)
}

/// Whether every composition builds: for the catalog's tests.
#[cfg(test)]
pub(crate) fn check() -> Result<(), ComposeError> {
    compositions().as_ref().map(|_| ()).map_err(Clone::clone)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manifest_with_dev_dependencies_gains_the_client_and_loses_its_workspace() {
        let manifest = "[package]\nname = \"axum-api\"\n\n\
            # The test client.\n[dev-dependencies]\nhttp-body-util = \"0.1\"\n\n\
            [lints.rust]\nunsafe_code = \"forbid\"\n\n\
            # The project is a workspace of its own: it never joins the one it was\n\
            # created in.\n[workspace]\n";
        assert_eq!(
            member_manifest(manifest).as_deref(),
            Some(
                "[package]\nname = \"axum-api\"\n\n\
                 # The test client.\n\
                 # The generated Rust client (`clients/rust`) drives `tests/client/` against the\n\
                 # API on a real socket, so the contract, the client and the server agree.\n\
                 [dev-dependencies]\napi-client = { path = \"../../clients/rust\" }\n\
                 http-body-util = \"0.1\"\n\n[lints.rust]\nunsafe_code = \"forbid\"\n"
            )
        );
    }

    #[test]
    fn a_manifest_without_dev_dependencies_gains_them_before_its_lints() {
        let manifest =
            "[package]\nname = \"actix-api\"\n\n[lints.rust]\nunsafe_code = \"forbid\"\n";
        assert_eq!(
            member_manifest(manifest).as_deref(),
            Some(
                "[package]\nname = \"actix-api\"\n\n\
                 # The generated Rust client (`clients/rust`) drives `tests/client/` against the\n\
                 # API on a real socket, so the contract, the client and the server agree.\n\
                 [dev-dependencies]\napi-client = { path = \"../../clients/rust\" }\n\
                 \n[lints.rust]\nunsafe_code = \"forbid\"\n"
            )
        );
    }

    #[test]
    fn every_composition_builds() {
        assert_eq!(check(), Ok(()));
    }
}
