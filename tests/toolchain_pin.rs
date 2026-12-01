//! Every template pins the stable toolchain the gates test in its
//! `rust-toolchain.toml` (the Monorepo at its root, over every Rust App),
//! with `clippy` and `rustfmt`, so a new lint reaches a project only when
//! a rok-templates release moves the pin. `rust-version` stays the
//! declared minimum, which rok-templates' CI keeps checking; its gates run
//! on the pinned toolchain, and the templates' images build with it.

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use rok_templates::catalog::TEMPLATES;

/// The crate's root, where `templates/` and `.github/` are.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

/// The file a template pins its toolchain in, at its root.
const PIN_FILE: &str = "rust-toolchain.toml";

/// The toolchain a template's `rust-toolchain.toml` pins: its channel and
/// components.
#[derive(Debug, PartialEq, Eq)]
struct Pin {
    channel: String,
    components: Vec<String>,
}

fn pin_of(dir: &str) -> Result<Pin> {
    let path = root().join("templates").join(dir).join(PIN_FILE);
    let text = fs::read_to_string(&path).with_context(|| format!("{dir} has no {PIN_FILE}"))?;
    let table: toml::Table = text.parse().with_context(|| path.display().to_string())?;
    let toolchain = table
        .get("toolchain")
        .and_then(toml::Value::as_table)
        .with_context(|| format!("{dir}/{PIN_FILE} has no [toolchain]"))?;
    let channel = toolchain
        .get("channel")
        .and_then(toml::Value::as_str)
        .with_context(|| format!("{dir}/{PIN_FILE} names no channel"))?
        .to_owned();
    let mut components: Vec<String> = toolchain
        .get("components")
        .and_then(toml::Value::as_array)
        .map(|list| {
            list.iter()
                .filter_map(toml::Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    components.sort();
    Ok(Pin {
        channel,
        components,
    })
}

/// The one toolchain every template pins.
fn the_pin() -> Result<String> {
    Ok(pin_of(TEMPLATES[0].dir)?.channel)
}

/// `(major, minor, patch)` of a version such as `1.94` or `1.94.1`.
fn version(text: &str) -> Option<(u32, u32, u32)> {
    let parts: Vec<u32> = text
        .split('.')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .ok()?;
    match parts[..] {
        [major, minor] => Some((major, minor, 0)),
        [major, minor, patch] => Some((major, minor, patch)),
        _ => None,
    }
}

#[test]
fn every_template_pins_one_stable_release_with_clippy_and_rustfmt() -> Result<()> {
    let first = pin_of(TEMPLATES[0].dir)?;
    assert!(
        version(&first.channel).is_some(),
        "{}: the channel `{}` is not a stable release such as `1.99` (`stable` moves under the project)",
        TEMPLATES[0].dir,
        first.channel
    );
    assert_eq!(first.components, ["clippy", "rustfmt"]);
    for template in TEMPLATES {
        assert_eq!(
            pin_of(template.dir)?,
            first,
            "{}'s {PIN_FILE} differs from {}'s: every template pins the same toolchain",
            template.dir,
            TEMPLATES[0].dir
        );
    }
    Ok(())
}

/// A Monorepo's Apps share the root's pin: none holds its own.
#[test]
fn a_monorepos_apps_take_the_pin_from_its_root() {
    for template in TEMPLATES {
        for app in template.apps {
            let own = root()
                .join("templates")
                .join(template.dir)
                .join(app.dir)
                .join(PIN_FILE);
            assert!(
                !own.exists(),
                "{}/{}: the pin is the root's {PIN_FILE}",
                template.dir,
                app.dir
            );
        }
    }
}

/// The lines of the job `name` in `workflow`: from `  <name>:` to the next
/// job.
fn job<'a>(workflow: &'a str, name: &str) -> Option<Vec<&'a str>> {
    let header = format!("  {name}:");
    let mut lines = workflow.lines().skip_while(|line| *line != header);
    lines.next()?;
    Some(
        lines
            .take_while(|line| {
                line.is_empty() || line.starts_with("    ") || line.trim_start().starts_with('#')
            })
            .collect(),
    )
}

fn ci() -> Result<String> {
    let path = root().join(".github/workflows/ci.yml");
    fs::read_to_string(&path).with_context(|| path.display().to_string())
}

/// The values of `key:` in `lines`, unquoted.
fn values<'a>(lines: &[&'a str], key: &str) -> Vec<&'a str> {
    let key = format!("{key}:");
    lines
        .iter()
        .filter_map(|line| line.trim().strip_prefix(key.as_str()))
        .map(|value| value.trim().trim_matches(['"', '\'']))
        .collect()
}

#[test]
fn the_gates_run_on_the_pinned_toolchain() -> Result<()> {
    let pin = the_pin()?;
    let workflow = ci()?;
    let gates = job(&workflow, "gates").context("ci.yml has no `gates` job")?;
    let installed = values(&gates, "toolchain");
    assert_eq!(
        installed,
        [pin.as_str()],
        "ci.yml's gates install {installed:?}; the templates pin {pin} (move both together)"
    );
    Ok(())
}

#[test]
fn ci_keeps_checking_the_declared_minimum() -> Result<()> {
    let manifest: toml::Table = fs::read_to_string(root().join("Cargo.toml"))?.parse()?;
    let minimum = manifest["package"]["rust-version"]
        .as_str()
        .context("Cargo.toml declares no rust-version")?;
    let workflow = ci()?;
    let check = job(&workflow, "check").context("ci.yml has no `check` job")?;
    let Some(matrix) = values(&check, "rust").first().copied() else {
        bail!("ci.yml's check job has no `rust:` matrix");
    };
    assert!(
        matrix.contains(&format!("\"{minimum}\"")),
        "ci.yml's check matrix {matrix} drops the declared minimum {minimum}"
    );
    Ok(())
}

/// A template's `rust-version` is its declared minimum, at or below the pin.
#[test]
fn every_templates_minimum_is_at_or_below_the_pin() -> Result<()> {
    let pin = version(&the_pin()?).context("the pin is a release")?;
    for template in TEMPLATES {
        let dir = root().join("templates").join(template.dir);
        let manifests = if template.apps.is_empty() {
            vec![dir.join("Cargo.toml.template")]
        } else {
            template
                .apps
                .iter()
                .map(|app| dir.join(app.dir).join("Cargo.toml.template"))
                .filter(|path| path.exists())
                .collect()
        };
        for path in manifests {
            let manifest: toml::Table = fs::read_to_string(&path)?.parse()?;
            let Some(minimum) = manifest
                .get("package")
                .and_then(|package| package.get("rust-version"))
                .and_then(toml::Value::as_str)
            else {
                continue;
            };
            let minimum_version = version(minimum).context("rust-version is a release")?;
            assert!(
                minimum_version <= pin,
                "{}: rust-version {minimum} is above the pinned toolchain",
                path.display()
            );
        }
    }
    Ok(())
}

/// Every template workflow installs the pinned toolchain (`rustup toolchain
/// install` reads `rust-toolchain.toml`), not whatever `stable` is that day.
#[test]
fn template_workflows_install_the_pinned_toolchain() -> Result<()> {
    let mut found = 0;
    for template in TEMPLATES {
        let dir = root()
            .join("templates")
            .join(template.dir)
            .join(".github/workflows");
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries {
            let path = entry?.path();
            let text = fs::read_to_string(&path)?;
            if !text.contains("cargo ") {
                continue;
            }
            found += 1;
            assert!(
                !text.contains("dtolnay/rust-toolchain"),
                "{}: installs a toolchain of its own instead of the pin",
                path.display()
            );
            assert!(
                text.contains("run: rustup toolchain install\n"),
                "{}: does not install the pinned toolchain",
                path.display()
            );
        }
    }
    assert!(found >= 3, "expected the API templates' workflows");
    Ok(())
}

/// The images build with the pinned toolchain: each `Dockerfile`'s
/// `RUST_VERSION` is the pin, and the build context leaves the pin file
/// out (the image's toolchain is the pinned release already; with the
/// file, rustup would download it again under another name).
#[test]
fn template_images_build_with_the_pinned_toolchain() -> Result<()> {
    let pin = the_pin()?;
    let images = [
        ("actix-api/Dockerfile", "actix-api/.dockerignore"),
        ("axum-api/Dockerfile", "axum-api/.dockerignore"),
        (
            "monorepo/apps/api/Dockerfile",
            "monorepo/apps/api/Dockerfile.dockerignore",
        ),
    ];
    for (dockerfile, ignore) in images {
        let text = fs::read_to_string(root().join("templates").join(dockerfile))?;
        let rust = text
            .lines()
            .find_map(|line| line.trim().strip_prefix("ARG RUST_VERSION="))
            .with_context(|| format!("{dockerfile} has no `ARG RUST_VERSION=`"))?;
        assert_eq!(rust, pin, "{dockerfile}: RUST_VERSION is not the pin");
        let ignored = fs::read_to_string(root().join("templates").join(ignore))?;
        assert!(
            ignored.lines().any(|line| line.trim() == PIN_FILE),
            "{ignore} does not leave {PIN_FILE} out of the build context"
        );
    }
    Ok(())
}

#[test]
fn version_reads_a_release() {
    assert_eq!(version("1.94"), Some((1, 94, 0)));
    assert_eq!(version("1.94.1"), Some((1, 94, 1)));
    assert_eq!(version("stable"), None);
}
