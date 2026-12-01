//! `templates/axum-api`, made the way a user makes it: `rok sqlc init
//! --template axum` into a scratch directory, then `rok sqlc generate` there. The
//! generated files the template checks in must be exactly what `g` writes
//! (set `ROK_DATA_SQLC_UPDATE_EXPECTED=1` to rewrite them), and the project must
//! pass its own checks: rustfmt, the lint gate, `check-arch`, and `cargo
//! test` (its contract test, and its API tests against
//! `ROK_DATA_SQLC_TEST_DATABASE_URL` when set).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};

use crate::common::{self, cargo};
use crate::rok_data_sqlc;

/// The template's directory.
fn template_dir() -> PathBuf {
    common::template_dir("axum-api")
}

/// A project made from the template: `init --template axum` (which copies
/// the template's `Cargo.lock`, so builds resolve as the template's do),
/// then `g`.
fn materialize() -> Result<tempfile::TempDir> {
    let project = tempfile::TempDir::new()?;
    let dir = project.path();
    rok_data_sqlc(dir, &["init", "--template", "axum"])?;
    // With ROK_DATA_PATH set, the template's `rok-data = "0.5"` resolves to
    // the generator's own checkout instead of crates.io (see main.rs).
    common::rok_data_patch_shim(dir)?;
    rok_data_sqlc(dir, &["g"])?;
    Ok(project)
}

/// rok-data-sqlc's generated files under `root` (a build's `target/` aside), by relative path, with `\n` line endings.
fn generated_files(root: &Path) -> Result<BTreeMap<PathBuf, String>> {
    fn walk(root: &Path, dir: &Path, files: &mut BTreeMap<PathBuf, String>) -> Result<()> {
        for entry in std::fs::read_dir(dir)? {
            let path = entry?.path();
            let relative = path.strip_prefix(root)?.to_path_buf();
            if path.is_dir() {
                if relative != Path::new("target") {
                    walk(root, &path, files)?;
                }
                continue;
            }
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            if common::is_generated(&text) {
                files.insert(relative, text.replace("\r\n", "\n"));
            }
        }
        Ok(())
    }
    let mut files = BTreeMap::new();
    walk(root, root, &mut files)?;
    Ok(files)
}

/// The template checks in exactly the files `rok sqlc generate` generates from its
/// schema and `rok-data-sqlc.toml`. With `ROK_DATA_SQLC_UPDATE_EXPECTED` set, it
/// rewrites them instead.
#[test]
fn axum_template_checks_in_what_generation_writes() -> Result<()> {
    if crate::generator_missing() {
        return Ok(());
    }
    let project = materialize()?;
    let generated = generated_files(project.path())?;
    ensure!(
        generated.contains_key(Path::new("src/features/users/dto.rs")),
        "`rok sqlc generate` generated no users feature: {:?}",
        generated.keys()
    );
    ensure!(
        generated.contains_key(Path::new("src/db/http/axum.rs")),
        "`rok sqlc generate` generated no axum extractor: {:?}",
        generated.keys()
    );
    let checked_in = generated_files(&template_dir())?;
    if std::env::var_os("ROK_DATA_SQLC_UPDATE_EXPECTED").is_some() {
        for path in checked_in
            .keys()
            .filter(|path| !generated.contains_key(*path))
        {
            std::fs::remove_file(template_dir().join(path))?;
        }
        for (path, text) in &generated {
            let target = template_dir().join(path);
            if let Some(parent) = target.parent() {
                std::fs::create_dir_all(parent)?;
            }
            std::fs::write(target, text)?;
        }
        return Ok(());
    }
    let drift: Vec<String> = generated
        .keys()
        .chain(checked_in.keys())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .filter(|path| generated.get(*path) != checked_in.get(*path))
        .map(
            |path| match (generated.contains_key(path), checked_in.contains_key(path)) {
                (true, false) => format!("{}: generated, not checked in", path.display()),
                (false, true) => format!("{}: checked in, no longer generated", path.display()),
                _ => format!("{}: differs", path.display()),
            },
        )
        .collect();
    ensure!(
        drift.is_empty(),
        "templates/axum-api drifted from its generation (regenerate with ROK_DATA_SQLC_UPDATE_EXPECTED=1):\n  {}",
        drift.join("\n  ")
    );
    Ok(())
}

/// The template's README lists the dependencies and lints of its
/// `Cargo.toml`, for a project that keeps its own manifest.
#[test]
fn axum_template_readme_lists_its_manifest() -> Result<()> {
    let manifest = std::fs::read_to_string(template_dir().join("Cargo.toml.template"))?;
    let readme = std::fs::read_to_string(template_dir().join("README.md"))?.replace("\r\n", "\n");
    let listed: String = manifest
        .replace("\r\n", "\n")
        .lines()
        .skip_while(|line| *line != "[dependencies]")
        .filter(|line| !line.starts_with('#'))
        .map(|line| format!("{line}\n"))
        .collect();
    ensure!(
        readme.contains(&format!("```toml\n{}\n```", listed.trim_end())),
        "README.md's dependency block differs from Cargo.toml.template's:\n{listed}"
    );
    Ok(())
}

/// `cargo <args>` in `dir`, which must succeed without a warning.
fn cargo_clean(dir: &Path, args: &[&str], database: Option<&str>) -> Result<()> {
    clean(cargo(dir, args), args, database)
}

/// [`cargo_clean`], building in the target directory `name` of its own: a
/// recipe edits the template's sources, which the other gates build under
/// the same package name ([`common::cargo_in`]).
fn cargo_clean_in(name: &str, dir: &Path, args: &[&str], database: Option<&str>) -> Result<()> {
    clean(common::cargo_in(name, dir, args), args, database)
}

/// Runs `command` (`cargo <args>`), which must succeed without a warning.
fn clean(mut command: std::process::Command, args: &[&str], database: Option<&str>) -> Result<()> {
    match database {
        Some(url) => command.env("DATABASE_URL", url),
        None => command.env_remove("DATABASE_URL"),
    };
    let output = command.output().context("failed to run cargo")?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    ensure!(
        output.status.success() && !stderr.contains("warning:"),
        "`cargo {}` fails in the axum template:\n{}{stderr}",
        args.join(" "),
        String::from_utf8_lossy(&output.stdout)
    );
    Ok(())
}

/// The project made from the template is rustfmt-clean, passes `cargo
/// clippy --all-targets -- -D warnings` and `check-arch`, and passes its
/// tests: the contract, and the API tests against PostgreSQL when
/// `ROK_DATA_SQLC_TEST_DATABASE_URL` is set (they skip otherwise); and started
/// unconfigured, it fails readably.
#[test]
fn axum_template_passes_its_checks_and_tests() -> Result<()> {
    if crate::generator_missing() {
        return Ok(());
    }
    let project = materialize()?;
    let dir = project.path();
    if let Some(reason) = common::generated_code_skip_reason(dir) {
        eprintln!("{reason}");
        return Ok(());
    }
    rok_data_sqlc(dir, &["check-arch"])?;
    let output = Command::new("cargo")
        .args(["fmt", "--check"])
        .current_dir(dir)
        .output()
        .context("failed to run cargo fmt")?;
    ensure!(
        output.status.success(),
        "the axum template is not rustfmt-clean:\n{}",
        String::from_utf8_lossy(&output.stdout)
    );
    cargo_clean(
        dir,
        &["clippy", "--quiet", "--all-targets", "--", "-D", "warnings"],
        None,
    )?;
    let database = std::env::var("ROK_DATA_SQLC_TEST_DATABASE_URL").ok();
    cargo_clean(dir, &["test", "--quiet"], database.as_deref())?;
    starts_only_when_configured(dir)
}

/// The guide's guards recipe (`docs/guide/guards.md`), added to a project
/// made from the template as a user would: its tables in `schema/`, its
/// reads in `queries/shared/access.sql`, the guards in `src/shared/guards.rs`,
/// and a test driving them on routes. The project still generates, passes
/// `check-arch` and the lint gate, and the test passes (against PostgreSQL
/// when `ROK_DATA_SQLC_TEST_DATABASE_URL` is set; it compiles either way).
#[test]
fn axum_template_guards_recipe_compiles_and_holds() -> Result<()> {
    if crate::generator_missing() {
        return Ok(());
    }
    let project = materialize()?;
    let dir = project.path();
    if let Some(reason) = common::generated_code_skip_reason(dir) {
        eprintln!("{reason}");
        return Ok(());
    }
    let recipe: &[(&str, &str)] = &[
        (
            "schema/0006_partners.sql",
            include_str!("guards/schema.sql"),
        ),
        (
            "queries/shared/access.sql",
            include_str!("guards/access.sql"),
        ),
        ("src/shared/guards.rs", include_str!("guards/guards.rs")),
        ("tests/guards_recipe.rs", include_str!("guards/recipe.rs")),
    ];
    for (path, text) in recipe {
        let path = dir.join(path);
        std::fs::create_dir_all(path.parent().context("a parent")?)?;
        std::fs::write(path, text.replace("\r\n", "\n"))?;
    }
    edit(
        dir,
        "src/shared/mod.rs",
        "pub mod health;\n",
        "pub mod guards;\npub mod health;\n",
    )?;
    edit(
        dir,
        "rok-data-sqlc.toml",
        "exclude = [\n    \"media\",",
        "exclude = [\n    \"partners\",\n    \"partner_members\",\n    \"staff_members\",\n    \"media\",",
    )?;
    rok_data_sqlc(dir, &["g"])?;
    rok_data_sqlc(dir, &["check-arch"])?;
    cargo_clean_in(
        "axum-guards",
        dir,
        &["clippy", "--quiet", "--all-targets", "--", "-D", "warnings"],
        None,
    )?;
    let database = std::env::var("ROK_DATA_SQLC_TEST_DATABASE_URL").ok();
    cargo_clean_in(
        "axum-guards",
        dir,
        &["test", "--quiet", "--test", "guards_recipe"],
        database.as_deref(),
    )
}

/// The guide's provider recipe (`docs/guide/recipes/provider-callbacks.md`),
/// added to a project made from the template as a user would: the port and
/// its transports in `src/shared/payments.rs`, `PAYMENTS_TRANSPORT` read in
/// `config.rs`, the transport in `AppState` with `with_payments` for tests,
/// and a test driving a signed callback through `SignedWebhook`. The project
/// still passes `check-arch`, rustfmt and the lint gate, and the test passes
/// (it needs no database).
#[test]
fn axum_template_provider_recipe_compiles_and_holds() -> Result<()> {
    if crate::generator_missing() {
        return Ok(());
    }
    let project = materialize()?;
    let dir = project.path();
    if let Some(reason) = common::generated_code_skip_reason(dir) {
        eprintln!("{reason}");
        return Ok(());
    }
    let recipe: &[(&str, &str)] = &[
        (
            "src/shared/payments.rs",
            include_str!("provider/payments.rs"),
        ),
        (
            "tests/payments_recipe.rs",
            include_str!("provider/recipe.rs"),
        ),
    ];
    for (path, text) in recipe {
        std::fs::write(dir.join(path), text.replace("\r\n", "\n"))?;
    }
    edit(
        dir,
        "src/shared/mod.rs",
        "pub mod pagination;\n",
        "pub mod pagination;\npub mod payments;\n",
    )?;
    edit(
        dir,
        "src/config.rs",
        "    pub oidc_providers: Vec<OidcProviderSettings>,\n",
        "    pub oidc_providers: Vec<OidcProviderSettings>,\n    \
         /// `PAYMENTS_*`: the payment provider.\n    \
         pub payments: crate::shared::payments::PaymentSettings,\n",
    )?;
    edit(
        dir,
        "src/config.rs",
        "            oidc_providers: oidc_providers(&vars, &var),\n",
        "            oidc_providers: oidc_providers(&vars, &var),\n            \
         payments: crate::shared::payments::PaymentSettings::read(&vars, &var),\n",
    )?;
    edit(
        dir,
        "src/app/state.rs",
        "use crate::shared::oidc::IdentityProviders;\n",
        "use crate::shared::oidc::IdentityProviders;\n\
         use crate::shared::payments::{self, Payments};\n",
    )?;
    edit(
        dir,
        "src/app/state.rs",
        "    pub live: Topics,\n",
        "    pub live: Topics,\n    \
         /// Where charges are made (`PAYMENTS_TRANSPORT`).\n    \
         pub payments: Arc<dyn Payments>,\n",
    )?;
    edit(
        dir,
        "src/app/state.rs",
        "            live: Topics::new(&config.jwt_secret),\n",
        "            live: Topics::new(&config.jwt_secret),\n            \
         payments: payments::from_settings(&config.payments),\n",
    )?;
    let state = dir.join("src/app/state.rs");
    let mut text = std::fs::read_to_string(&state)?.replace("\r\n", "\n");
    text.push_str(&include_str!("provider/state.rs").replace("\r\n", "\n"));
    std::fs::write(&state, text)?;
    rok_data_sqlc(dir, &["check-arch"])?;
    cargo_clean_in("axum-provider", dir, &["fmt", "--check"], None)?;
    cargo_clean_in(
        "axum-provider",
        dir,
        &["clippy", "--quiet", "--all-targets", "--", "-D", "warnings"],
        None,
    )?;
    cargo_clean_in(
        "axum-provider",
        dir,
        &["test", "--quiet", "--test", "payments_recipe"],
        None,
    )
}

/// Replaces `from` with `to` in the project file `path`, which must hold it.
fn edit(dir: &Path, path: &str, from: &str, to: &str) -> Result<()> {
    let path = dir.join(path);
    let text = std::fs::read_to_string(&path)?.replace("\r\n", "\n");
    ensure!(text.contains(from), "{} holds no `{from}`", path.display());
    std::fs::write(&path, text.replacen(from, to, 1))?;
    Ok(())
}

/// Started without its settings, the server names every one missing, a
/// readable line each, no `Debug` dump, and exits non-zero.
fn starts_only_when_configured(dir: &Path) -> Result<()> {
    let output = cargo(dir, &["run", "--quiet"])
        .env_remove("DATABASE_URL")
        .env_remove("JWT_SECRET")
        .env_remove("TOTP_ENCRYPTION_KEY")
        .output()
        .context("failed to run cargo run")?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    ensure!(
        !output.status.success() && stderr.trim_end() == MISSING_SETTINGS,
        "the server started without DATABASE_URL, or said so unreadably ({}):\n{stderr}",
        output.status
    );
    Ok(())
}

/// What the server says started with none of its required settings.
const MISSING_SETTINGS: &str = "error: 3 settings are wrong:\n  \
    - environment variable `DATABASE_URL` is not set\n  \
    - environment variable `JWT_SECRET` is not set\n  \
    - environment variable `TOTP_ENCRYPTION_KEY` is not set";
