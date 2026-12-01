//! The monorepo with its API App built with each framework but the default
//! (starter-feedback ticket 02): the default one, axum's, is what the
//! monorepo's other gates build.
//!
//! The pinned generator's `init` has no `-w` for a Monorepo yet: that is
//! the engine's, built on [`rok_templates::catalog::files_for`]. So the
//! gate makes the project the way that `init` will: `init` as today, then
//! the API App and the root `Cargo.lock` swapped for the framework's, each
//! file written as `init` writes it (generated files left to `rok gen`,
//! the Apps renamed after the project, the App's Rust paths after its
//! crate), then `rok gen` from the root.
//!
//! The project must then pass the API App's own checks (clippy and its
//! tests, against `ROK_DATA_SQLC_TEST_DATABASE_URL` when set), and the
//! document it exports must be the template's: the framework serves the
//! contract the Clients are generated from.

use std::path::Path;

use anyhow::{Context, Result, ensure};
use rok_templates::catalog::{self, destination};
use rok_templates::names::Names;
use rok_templates::rename::Renames;

use crate::common;
use crate::monorepo_template::{self, API_PACKAGE, ORG, PROJECT, Scaffold, rok_gen_like};

/// Where the API App sits in the project.
const API: &str = "apps/api/";

/// `path::` segments of the crate `from`, renamed `to`, as `init` renames
/// an App's Rust paths after its crate.
fn rename_crate(text: &str, from: &str, to: &str) -> String {
    let pattern = format!("{from}::");
    let mut renamed = String::with_capacity(text.len());
    let mut copied = 0;
    for (at, _) in text.match_indices(&pattern) {
        let starts_segment = !text[..at]
            .chars()
            .next_back()
            .is_some_and(|c| c.is_alphanumeric() || c == '_');
        if starts_segment {
            renamed.push_str(&text[copied..at]);
            renamed.push_str(to);
            copied = at + from.len();
        }
    }
    renamed.push_str(&text[copied..]);
    renamed
}

/// Whether the template path `path` is one the framework decides: the API
/// App's, or the root lock.
fn the_frameworks(path: &str) -> bool {
    path.starts_with(API) || path == "Cargo.lock"
}

/// The monorepo scaffolded with its API App built with `framework`, then
/// `rok gen` from the root.
fn scaffold_with(framework: &str) -> Result<Scaffold> {
    let project = monorepo_template::scaffold()?;
    let root = project.path();
    let names = Names::new(PROJECT, ORG)?;
    let renames = Renames::new("monorepo", &names);
    // The default framework's files go, whatever `init` made beside them
    // (an App's `.env`) stays.
    for file in catalog::files("monorepo").context("the catalog has no monorepo")? {
        let path = root.join(renames.path(destination(file.path)).as_ref());
        if the_frameworks(file.path) && path.is_file() {
            std::fs::remove_file(&path)?;
        }
    }
    let files = catalog::files_for("monorepo", framework)?;
    let template_crate = files
        .iter()
        .find(|file| file.path == "apps/api/Cargo.toml.template")
        .and_then(|file| std::str::from_utf8(file.bytes).ok())
        .and_then(|text| {
            text.lines()
                .find_map(|line| line.strip_prefix("name = \"")?.strip_suffix('"'))
        })
        .context("the framework's API App declares no package")?
        .replace('-', "_");
    let project_crate = names.api_package().replace('-', "_");
    for file in files.iter().filter(|file| the_frameworks(file.path)) {
        let path = root.join(renames.path(destination(file.path)).as_ref());
        std::fs::create_dir_all(path.parent().context("a parent")?)?;
        let Ok(text) = std::str::from_utf8(file.bytes) else {
            std::fs::write(&path, file.bytes)?;
            continue;
        };
        let text = text.replace("\r\n", "\n");
        if common::is_generated(&text) {
            continue;
        }
        let text = renames.text(file.path, &text).into_owned();
        let text = if file.path.ends_with(".rs") {
            rename_crate(&text, &template_crate, &project_crate)
        } else {
            text
        };
        std::fs::write(&path, text)?;
    }
    common::rok_data_patch_shim(root)?;
    rok_gen_like(root, &[], &common::cargo_in(framework, root, &[]))?;
    Ok(project)
}

/// `cargo <args>` at `root` for `framework`, which must succeed.
fn cargo_ok(framework: &str, root: &Path, args: &[&str]) -> Result<()> {
    let mut command = common::cargo_in(framework, root, args);
    if let Ok(url) = std::env::var("ROK_DATA_SQLC_TEST_DATABASE_URL") {
        command.env("DATABASE_URL", url);
    }
    let status = command.status()?;
    ensure!(
        status.success(),
        "`cargo {}` with `{framework}` failed: {status}",
        args.join(" ")
    );
    Ok(())
}

/// Built with actix-web, the API App passes clippy and its tests (the
/// Rust Client's flows over a real socket among them), and serves the
/// template's contract.
#[test]
fn monorepo_with_actix_web_passes_the_api_apps_checks() -> Result<()> {
    if crate::generator_missing() {
        return Ok(());
    }
    let framework = "actix_web";
    let project = scaffold_with(framework)?;
    let root = project.path();
    let manifest = std::fs::read_to_string(root.join("apps/api/Cargo.toml"))?;
    ensure!(
        manifest.contains("actix-web") && !manifest.contains("\naxum"),
        "the API App is not actix-web's:\n{manifest}"
    );
    let exported = std::fs::read_to_string(root.join("apps/api/openapi.json"))?;
    let template =
        std::fs::read_to_string(monorepo_template::template_dir().join("apps/api/openapi.json"))?;
    let title = |text: &str| {
        text.replace("\r\n", "\n").replacen(
            &format!("\"title\": \"{API_PACKAGE}\""),
            "\"title\": \"axum-api\"",
            1,
        )
    };
    ensure!(
        title(&exported) == title(&template),
        "the actix-web API exports another contract than the template's \
         apps/api/openapi.json: the Clients would differ by framework"
    );
    cargo_ok(
        framework,
        root,
        &[
            "clippy",
            "--locked",
            "-p",
            API_PACKAGE,
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    cargo_ok(framework, root, &["test", "--locked", "-p", API_PACKAGE])
}
