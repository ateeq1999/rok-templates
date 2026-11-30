//! The monorepo with every Module left out (workspace ADR 0033): the
//! all-out combination. The default one, every Module kept, is what the
//! monorepo's other gates build.
//!
//! The pinned generator has no `--without` yet: that is the engine's, built
//! on [`rok_templates::catalog::files_without`]. So the gate makes the
//! project the way that `init` will: `init` as today, then, over the
//! scaffold, what `files_without` says (each left-out Module's own files
//! removed, its fences dropped from the files that wire it), then the
//! generators its `regenerate` names — `rok gen` from the root (the API
//! App's data layer, its document, the Clients) and the web App's `bun run
//! routes`. The migration snapshot is left as `init` wrote it: no check
//! reads it, and only staging the next migration would.
//!
//! The project must then pass the checks a user's would: the API App's
//! `check-arch`, clippy and tests (against
//! `ROK_DATA_SQLC_TEST_DATABASE_URL` when set), the Rust Client's, and the
//! web App's typecheck and tests. Every Rust file a fence was dropped from
//! is rustfmt-clean.

use std::collections::BTreeSet;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use anyhow::{Context, Result, ensure};
use rok_templates::catalog::{self, Generator, destination};
use rok_templates::module::leave_out;

use crate::common::{self, cargo};
use crate::monorepo_template::{self, API_PACKAGE, Scaffold, rok_gen_like};
use crate::rok_data_sqlc;
use crate::web_app;

/// Every Module of the monorepo.
fn every_module() -> Vec<&'static str> {
    catalog::modules("monorepo")
        .iter()
        .map(|module| module.name)
        .collect()
}

/// Leaves `modules` out of the monorepo scaffolded at `root`, as `init
/// --without` will: the files [`catalog::files_without`] drops are removed,
/// and the files it rewrites lose the same fences in the scaffold (whose
/// files `init` renamed after the project).
fn leave_out_of(root: &Path, modules: &[&str]) -> Result<Vec<PathBuf>> {
    let without = catalog::files_without("monorepo", modules)?;
    let kept: BTreeSet<&str> = without.files.iter().map(|file| file.path).collect();
    let mut rewired = Vec::new();
    for file in catalog::files("monorepo").context("the catalog has no monorepo")? {
        let path = root.join(destination(file.path));
        if !path.is_file() {
            continue;
        }
        if !kept.contains(file.path) {
            std::fs::remove_file(&path)?;
            // A directory the Module's files alone filled goes with them.
            let mut dir = path.parent();
            while let Some(parent) = dir.filter(|parent| *parent != root) {
                if std::fs::remove_dir(parent).is_err() {
                    break;
                }
                dir = parent.parent();
            }
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let left = leave_out(&text, modules).with_context(|| common::shown(&path))?;
        if left != text {
            std::fs::write(&path, left.as_bytes())?;
            rewired.push(path);
        }
    }
    ensure!(
        without
            .regenerate
            .iter()
            .any(|set| set.by == Generator::RokGen),
        "leaving Modules out regenerates nothing through `rok gen`"
    );
    Ok(rewired)
}

/// Each Rust file of `files` is as rustfmt formats it. It reads the file
/// alone, on stdin: the files around it are the scaffold's as `init`
/// renamed them, which the default combination's gates check.
fn rustfmt_clean(files: &[PathBuf]) -> Result<()> {
    for path in files
        .iter()
        .filter(|path| path.extension().is_some_and(|ext| ext == "rs"))
    {
        let text = std::fs::read(path)?;
        let mut child = Command::new("rustfmt")
            .args(["--edition", "2024", "--check"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .context("failed to run rustfmt")?;
        child
            .stdin
            .take()
            .context("rustfmt's stdin")?
            .write_all(&text)?;
        let output = child.wait_with_output()?;
        ensure!(
            output.status.success(),
            "{} is not rustfmt-clean where a fence was:\n{}",
            common::shown(path),
            String::from_utf8_lossy(&output.stdout)
        );
    }
    Ok(())
}

/// The monorepo scaffolded, every Module left out, then `rok gen` from the
/// root.
fn without_every_module() -> Result<(Scaffold, Vec<PathBuf>)> {
    let project = monorepo_template::scaffold()?;
    let root = project.path();
    let rewired = leave_out_of(root, &every_module())?;
    common::rok_data_patch_shim(root)?;
    rok_gen_like(root, &[], &cargo_without(root, &[]))?;
    Ok((project, rewired))
}

/// `cargo <args>` at `root`, building in a target directory of its own.
/// The project is named as the default one is, and cargo names a path
/// package's build by its path inside the workspace: in the gates' shared
/// target directory the two builds would overwrite each other's while the
/// gates run at once.
fn cargo_without(root: &Path, args: &[&str]) -> Command {
    let mut command = cargo(root, args);
    command.env(
        "CARGO_TARGET_DIR",
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/fixture-target-without"),
    );
    command
}

/// `cargo <args>` at `root`, which must succeed.
fn cargo_ok(root: &Path, args: &[&str]) -> Result<()> {
    let mut command = cargo_without(root, args);
    if let Ok(url) = std::env::var("ROK_DATA_SQLC_TEST_DATABASE_URL") {
        command.env("DATABASE_URL", url);
    }
    let status = command.status()?;
    ensure!(
        status.success(),
        "`cargo {}` without every Module failed: {status}",
        args.join(" ")
    );
    Ok(())
}

/// Without every Module, the API App passes `check-arch`, clippy and its
/// tests, the files it was rewired in are rustfmt-clean, and the Rust Client
/// passes its own checks.
#[test]
fn monorepo_without_every_module_passes_the_api_apps_checks() -> Result<()> {
    if crate::generator_missing() {
        return Ok(());
    }
    let (project, rewired) = without_every_module()?;
    let root = project.path();
    let api = root.join("apps/api");
    ensure!(
        !api.join("src/features/api_keys").exists() && api.join("src/features/auth").exists(),
        "`api-keys`' feature is still in the project"
    );
    rok_data_sqlc(&api, &["check-arch"])?;
    rustfmt_clean(&rewired)?;
    cargo_ok(root, &["fmt", "-p", "api-client", "--check"])?;
    for package in [API_PACKAGE, "api-client"] {
        cargo_ok(
            root,
            &[
                "clippy",
                "-p",
                package,
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ],
        )?;
        cargo_ok(root, &["test", "-p", package])?;
    }
    Ok(())
}

/// Without every Module, the web App's route tree is regenerated (`bun run
/// routes`), and the App typechecks and passes its tests.
#[test]
fn monorepo_without_every_module_passes_the_web_apps_checks() -> Result<()> {
    if crate::generator_missing() {
        return Ok(());
    }
    let Some(bun) = web_app::bun() else {
        eprintln!(
            "note: skipping the all-out web App gate: `bun` is not installed (https://bun.sh installs it)"
        );
        return Ok(());
    };
    let (project, _) = without_every_module()?;
    let web = project.path().join("apps/web");
    web_app::run(&bun, &web, &["install", "--frozen-lockfile"])?;
    web_app::run(&bun, &web, &["run", "routes"])?;
    let tree = std::fs::read_to_string(web.join("src/routeTree.gen.ts"))?;
    ensure!(
        !tree.contains("api-keys"),
        "the regenerated route tree still routes `api-keys`"
    );
    web_app::run(&bun, &web, &["run", "typecheck"])?;
    web_app::run(&bun, project.path(), &["run", "test:web"])?;
    Ok(())
}
