//! The catalog: which template names exist, and what a project gets for
//! one (workspace ADR 0027, amending 0022's data-only crate). `init
//! --template <NAME>` takes a [`names()`] value; [`files`] resolves it to
//! the template's embedded files, and [`destination`] maps a file's path
//! in the template to its path in the project. The grammar (`rok sqlc
//! init`) and the write policy — copy when absent, skip files the engine's
//! generator marked `@generated` — stay the engine's
//! (`rok-data-sqlc`'s `init`), so the marker rules stay with the engine.
//!
//! A template's [`modules`] can be left out (workspace ADR 0033):
//! [`files_without`] is [`files`] without them, and names the generated
//! files to write again afterwards.

use std::borrow::Cow;
use std::fmt;

use crate::File;
use crate::module::{FenceError, leave_out};

/// One App of a Monorepo template: its name, and where its files sit
/// under the template's directory.
#[derive(Debug, Clone, Copy)]
pub struct App {
    /// The App's name. An App `rok gen` regenerates (one with generation
    /// settings of its own, such as `api`) goes by it in the scaffold's
    /// `rok.toml` `[apps]`; the web, desktop and mobile Apps have nothing
    /// generated yet and are not listed there.
    pub name: &'static str,
    /// The directory of `templates/`, under the template's, the App's
    /// files sit in.
    pub dir: &'static str,
}

/// A template `--template` names: its name in the grammar, and the
/// `templates/` directory resolved for it.
#[derive(Debug, Clone, Copy)]
pub struct Template {
    /// The name `init --template` takes, such as `axum`.
    pub name: &'static str,
    /// The template directory this name resolves to.
    pub dir: &'static str,
    /// The template's Apps. A Monorepo template lists them; a single-app
    /// template is its one App's files and lists none.
    pub apps: &'static [App],
    /// The template's Modules, which `init` may leave out (workspace ADR
    /// 0033); none for a template without any.
    pub modules: &'static [Module],
    /// The files a tool writes from the others, which `init` regenerates
    /// after it leaves a Module out, since they can't hold a fence.
    pub regenerated: &'static [Regenerated],
    /// The frameworks a Monorepo template's API App can be built with, the
    /// default first; none for a single-app template, which is its
    /// framework's.
    pub frameworks: &'static [Framework],
}

/// A framework a Monorepo template's API App can be built with. The App is
/// drawn from the framework's single-app template, so no API is kept
/// twice: that template's files, but those the Monorepo keeps at its root
/// (the lock file, CI, the toolchain pin, the editor settings), under
/// `apps/api/`, with the Monorepo's own files over them
/// ([`crate::compose`]).
#[derive(Debug, Clone, Copy)]
pub struct Framework {
    /// The name `init -w` (`--api-framework`) takes, such as `actix_web`.
    pub name: &'static str,
    /// The single-app template the API App is drawn from, by name.
    pub template: &'static str,
}

/// The monorepo template's frameworks: axum, its default, and actix-web.
const MONOREPO_FRAMEWORKS: &[Framework] = &[
    Framework {
        name: "axum",
        template: "axum",
    },
    Framework {
        name: "actix_web",
        template: "actix",
    },
];

/// A Module: a ready-made product surface of a Template (its routes, data
/// and screens across the Apps) that `init` can leave out (workspace ADR
/// 0033). Leaving it out drops its own files and its fences
/// ([`crate::module`]), wherever its wiring sits; nothing else refers to
/// it. The fences say where its wiring is, so a Module reads the same
/// whichever framework the API App is built with.
#[derive(Debug, Clone, Copy)]
pub struct Module {
    /// The name `--without` takes, such as `api-keys`.
    pub name: &'static str,
    /// What it is in each App it reaches.
    pub apps: &'static [ModuleApp],
    /// The Modules it needs: none of them can be left out while it is
    /// kept.
    pub needs: &'static [&'static str],
}

/// What one Module is in one App: its own files, by their paths under the
/// App's directory.
#[derive(Debug, Clone, Copy)]
pub struct ModuleApp {
    /// The [`App`]'s name.
    pub app: &'static str,
    /// Its own files, dropped whole. A path ending in `/` is a directory.
    pub files: &'static [&'static str],
}

/// Files a tool writes, which `init` writes again after leaving a Module
/// out.
#[derive(Debug, Clone, Copy)]
pub struct Regenerated {
    /// The files, by their path in the template; a path ending in `/` is
    /// the generated files under a directory.
    pub paths: &'static [&'static str],
    /// What writes them.
    pub by: Generator,
}

/// What writes a [`Regenerated`] set of files.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Generator {
    /// `rok gen` from the project's root: the API App's data layer, the
    /// API document it exports and the Clients emitted from it.
    RokGen,
    /// The router's `tsr generate` in the web App (its `bun run routes`):
    /// the route tree.
    RouteTree {
        /// The App, by name.
        app: &'static str,
    },
    /// The App's migration snapshot (`migrations/.rok-schema.json`): the
    /// schema the migrations reach, which is the App's schema files, as
    /// the template's migrations match them.
    MigrationSnapshot {
        /// The App, by name.
        app: &'static str,
    },
}

/// The monorepo template's Modules.
const MONOREPO_MODULES: &[Module] = &[Module {
    name: "api-keys",
    apps: &[
        ModuleApp {
            app: "api",
            files: &[
                "src/features/api_keys/",
                "src/shared/security/api_key.rs",
                "src/db/api_keys/",
                "src/db/queries/api_keys.rs",
                "queries/api_keys.sql",
                "schema/0004_api_keys.sql",
                "migrations/0004_api_keys.up.sql",
                "migrations/0004_api_keys.down.sql",
                "tests/api_keys.rs",
                "tests/client/keys.rs",
            ],
        },
        ModuleApp {
            app: "web",
            files: &[
                "src/features/api-keys/",
                "src/routes/_app/settings/api-keys.tsx",
            ],
        },
    ],
    needs: &[],
}];

/// The monorepo template's generated files.
const MONOREPO_REGENERATED: &[Regenerated] = &[
    Regenerated {
        paths: &[
            "apps/api/src/db/",
            "apps/api/openapi.json",
            "clients/ts/",
            "clients/dart/",
            "clients/rust/",
        ],
        by: Generator::RokGen,
    },
    Regenerated {
        paths: &["apps/web/src/routeTree.gen.ts"],
        by: Generator::RouteTree { app: "web" },
    },
    Regenerated {
        paths: &["apps/api/migrations/.rok-schema.json"],
        by: Generator::MigrationSnapshot { app: "api" },
    },
];

/// The Apps of the monorepo template.
const MONOREPO_APPS: &[App] = &[
    App {
        name: "api",
        dir: "apps/api",
    },
    App {
        name: "web",
        dir: "apps/web",
    },
    App {
        name: "desktop",
        dir: "apps/desktop",
    },
    App {
        name: "mobile",
        dir: "apps/mobile",
    },
];

/// The templates, each its [`Template`] entry. A template's manifest and
/// every file a project gets is one of [`files`]'s, laid into the project
/// at [`destination`] paths.
pub const TEMPLATES: &[Template] = &[
    Template {
        name: "actix",
        dir: "actix-api",
        apps: &[],
        modules: &[],
        regenerated: &[],
        frameworks: &[],
    },
    Template {
        name: "axum",
        dir: "axum-api",
        apps: &[],
        modules: &[],
        regenerated: &[],
        frameworks: &[],
    },
    Template {
        name: "grpc",
        dir: "grpc-api",
        apps: &[],
        modules: &[],
        regenerated: &[],
        frameworks: &[],
    },
    Template {
        name: "monorepo",
        dir: "monorepo",
        apps: MONOREPO_APPS,
        modules: MONOREPO_MODULES,
        regenerated: MONOREPO_REGENERATED,
        frameworks: MONOREPO_FRAMEWORKS,
    },
];

/// The names `--template` takes, in catalog order.
pub fn names() -> impl Iterator<Item = &'static str> {
    TEMPLATES.iter().map(|template| template.name)
}

/// The template `name`, or `None` when the catalog names no such template
/// (the engine's `init` turns that into its usage error).
#[must_use]
pub fn template(name: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|template| template.name == name)
}

/// The files of the template `name` — every file but a build directory's,
/// sorted by path — or `None` when the catalog names no such template. A
/// Monorepo template's are its default framework's ([`files_for`]).
#[must_use]
pub fn files(name: &str) -> Option<&'static [File]> {
    let template = template(name)?;
    match template.frameworks.first() {
        Some(framework) => crate::compose::files(template.name, framework.name),
        None => crate::find(template.dir).map(|embedded| embedded.files),
    }
}

/// The frameworks the Monorepo template `name`'s API App can be built
/// with, the default first: none for a single-app template, or for no
/// such template.
#[must_use]
pub fn frameworks(name: &str) -> &'static [Framework] {
    template(name).map_or(&[], |template| template.frameworks)
}

/// The files of the Monorepo template `name` with its API App built with
/// `framework` (a [`Framework::name`], such as `actix_web`), sorted by
/// path.
///
/// # Errors
///
/// No template `name`; a single-app template, which is its own
/// framework's ([`WithoutError::SingleApp`] names the template to use
/// instead); or a framework the template has none of.
pub fn files_for(name: &str, framework: &str) -> Result<&'static [File], WithoutError> {
    let template = template(name).ok_or_else(|| WithoutError::UnknownTemplate {
        template: name.to_owned(),
    })?;
    if template.frameworks.is_empty() {
        let instead = TEMPLATES
            .iter()
            .flat_map(|template| template.frameworks)
            .find(|known| known.name == framework)
            .map(|known| known.template)
            .filter(|instead| *instead != template.name);
        return Err(WithoutError::SingleApp {
            template: template.name,
            framework: framework.to_owned(),
            instead,
        });
    }
    crate::compose::files(template.name, framework).ok_or_else(|| WithoutError::UnknownFramework {
        template: template.name,
        framework: framework.to_owned(),
        known: template.frameworks.iter().map(|known| known.name).collect(),
    })
}

/// The template's Apps, empty for a single-app template.
#[must_use]
pub fn apps(name: &str) -> &'static [App] {
    template(name).map_or(&[], |template| template.apps)
}

/// The Modules of the template `name`: none for a template without any,
/// or for no such template.
#[must_use]
pub fn modules(name: &str) -> &'static [Module] {
    template(name).map_or(&[], |template| template.modules)
}

/// One of the files [`files_without`] gives a project: a template file as
/// embedded, or its text without the left-out Modules' fences.
#[derive(Debug, Clone)]
pub struct TemplateFile {
    /// Its path in the template, with `/` ([`destination`] maps it).
    pub path: &'static str,
    /// Its contents.
    pub bytes: Cow<'static, [u8]>,
}

/// What a project gets from a template with some Modules left out.
#[derive(Debug, Clone)]
pub struct FilesWithout {
    /// The files, sorted by path as [`files`] sorts them.
    pub files: Vec<TemplateFile>,
    /// The generated files to write again once `files` are written; none
    /// when no Module is left out.
    pub regenerate: &'static [Regenerated],
}

/// Why [`files_without`] refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WithoutError {
    /// The catalog names no such template.
    UnknownTemplate {
        /// The name asked for.
        template: String,
    },
    /// The template has no Modules of these names.
    UnknownModules {
        /// The template.
        template: &'static str,
        /// The names it has no Module of, in the order asked.
        unknown: Vec<String>,
        /// The Modules it has.
        known: Vec<&'static str>,
    },
    /// A Module left out is one a kept Module needs.
    Needed {
        /// The Module left out.
        module: &'static str,
        /// The kept Module that needs it.
        needed_by: &'static str,
    },
    /// A framework was asked of a single-app template, which is its own
    /// framework's.
    SingleApp {
        /// The template.
        template: &'static str,
        /// The framework asked for.
        framework: String,
        /// The single-app template of that framework, when it is another.
        instead: Option<&'static str>,
    },
    /// The Monorepo template's API App can't be built with this framework.
    UnknownFramework {
        /// The template.
        template: &'static str,
        /// The framework asked for.
        framework: String,
        /// The frameworks it can be built with.
        known: Vec<&'static str>,
    },
    /// A template file's fences can't be read: a template bug the
    /// catalog's tests catch.
    Fence {
        /// The file, by its path in the template.
        path: &'static str,
        /// What is wrong with its fences.
        error: FenceError,
    },
}

/// `names` as `` `a`, `b` ``.
fn quoted<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    names
        .into_iter()
        .map(|name| format!("`{name}`"))
        .collect::<Vec<_>>()
        .join(", ")
}

impl fmt::Display for WithoutError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownTemplate { template } => write!(f, "no template is named `{template}`"),
            Self::UnknownModules {
                template,
                unknown,
                known,
            } => {
                let module = if unknown.len() == 1 {
                    "Module"
                } else {
                    "Modules"
                };
                write!(
                    f,
                    "the `{template}` template has no {module} {}",
                    quoted(unknown.iter().map(String::as_str))
                )?;
                if known.is_empty() {
                    write!(f, "; it has no Modules")
                } else {
                    write!(f, "; its Modules are {}", quoted(known.iter().copied()))
                }
            }
            Self::Needed { module, needed_by } => write!(
                f,
                "`{module}` can't be left out: `{needed_by}` needs it \
                 (leave out `{needed_by}` too, or keep `{module}`)"
            ),
            Self::SingleApp {
                template,
                framework,
                instead,
            } => {
                write!(
                    f,
                    "the `{template}` template is one App with its own framework; \
                     only a Monorepo template is built with one"
                )?;
                match instead {
                    Some(instead) => {
                        write!(f, " (for `{framework}`, use the `{instead}` template)")
                    }
                    None => Ok(()),
                }
            }
            Self::UnknownFramework {
                template,
                framework,
                known,
            } => write!(
                f,
                "the `{template}` template's API App can't be built with `{framework}`; \
                 it can with {}",
                quoted(known.iter().copied())
            ),
            Self::Fence { path, error } => write!(f, "{path}: {error}"),
        }
    }
}

impl std::error::Error for WithoutError {}

/// Checks that `left_out` names Modules of `modules`, and that none is one
/// a kept Module needs.
fn check_left_out(
    template: &'static str,
    modules: &'static [Module],
    left_out: &[&str],
) -> Result<(), WithoutError> {
    let unknown: Vec<String> = left_out
        .iter()
        .filter(|name| !modules.iter().any(|module| module.name == **name))
        .map(|name| (*name).to_owned())
        .collect();
    if !unknown.is_empty() {
        return Err(WithoutError::UnknownModules {
            template,
            unknown,
            known: modules.iter().map(|module| module.name).collect(),
        });
    }
    for kept in modules
        .iter()
        .filter(|module| !left_out.contains(&module.name))
    {
        if let Some(needed) = kept.needs.iter().find(|need| left_out.contains(need)) {
            let module = modules
                .iter()
                .find(|module| module.name == *needed)
                .map_or(*needed, |module| module.name);
            return Err(WithoutError::Needed {
                module,
                needed_by: kept.name,
            });
        }
    }
    Ok(())
}

/// Whether the template path `path` is `entry`: that path, or, when
/// `entry` ends in `/`, under that directory.
fn covers(entry: &str, path: &str) -> bool {
    if entry.ends_with('/') {
        path.starts_with(entry)
    } else {
        path == entry
    }
}

/// The template paths of `module`'s entries `pick` names (its own files
/// or its wiring files), each under its App's directory.
fn module_paths(
    template: &Template,
    module: &Module,
    pick: fn(&ModuleApp) -> &'static [&'static str],
) -> Vec<String> {
    module
        .apps
        .iter()
        .flat_map(|part| {
            let dir = template
                .apps
                .iter()
                .find(|app| app.name == part.app)
                .map_or("", |app| app.dir);
            pick(part).iter().map(move |path| {
                if dir.is_empty() {
                    (*path).to_owned()
                } else {
                    format!("{dir}/{path}")
                }
            })
        })
        .collect()
}

/// The files of the template `name` with the Modules `left_out` left out
/// (workspace ADR 0033): their own files dropped, and their fences
/// dropped from the files that wire them. Every other file is as [`files`]
/// gives it, the kept Modules' fences included. Write the files, then
/// regenerate [`FilesWithout::regenerate`]. With nothing left out, the
/// files are [`files`]'s and nothing is regenerated. A Monorepo
/// template's API App is its default framework's ([`files_with`] picks
/// another).
///
/// # Errors
///
/// No template `name`, a name in `left_out` that is none of its
/// [`modules`], or a Module left out that a kept one needs.
pub fn files_without(name: &str, left_out: &[&str]) -> Result<FilesWithout, WithoutError> {
    files_with(name, None, left_out)
}

/// The files of the template `name` with its API App built with
/// `framework` (a Monorepo template's; `None` for its default, as
/// [`files_for`] takes it) and the Modules `left_out` left out, as
/// [`files_without`] leaves them out.
///
/// # Errors
///
/// What [`files_for`] and [`files_without`] refuse.
pub fn files_with(
    name: &str,
    framework: Option<&str>,
    left_out: &[&str],
) -> Result<FilesWithout, WithoutError> {
    let template = template(name).ok_or_else(|| WithoutError::UnknownTemplate {
        template: name.to_owned(),
    })?;
    let embedded = match framework {
        Some(framework) => files_for(name, framework)?,
        None => files(name).unwrap_or_default(),
    };
    check_left_out(template.name, template.modules, left_out)?;
    let own: Vec<String> = template
        .modules
        .iter()
        .filter(|module| left_out.contains(&module.name))
        .flat_map(|module| module_paths(template, module, |part| part.files))
        .collect();
    let mut files = Vec::with_capacity(embedded.len());
    for file in embedded {
        if own.iter().any(|entry| covers(entry, file.path)) {
            continue;
        }
        let bytes = match std::str::from_utf8(file.bytes) {
            Ok(text) if !left_out.is_empty() => {
                match leave_out(text, left_out).map_err(|error| WithoutError::Fence {
                    path: file.path,
                    error,
                })? {
                    Cow::Borrowed(_) => Cow::Borrowed(file.bytes),
                    Cow::Owned(text) => Cow::Owned(text.into_bytes()),
                }
            }
            _ => Cow::Borrowed(file.bytes),
        };
        files.push(TemplateFile {
            path: file.path,
            bytes,
        });
    }
    Ok(FilesWithout {
        files,
        regenerate: if left_out.is_empty() {
            &[]
        } else {
            template.regenerated
        },
    })
}

/// The suffix [`destination`] strips.
const TEMPLATE_SUFFIX: &str = ".template";

/// Where a template file goes in a project: its own path, but
/// `<path>.template` becomes `<path>`. Cargo leaves a directory holding a
/// `Cargo.toml` (another package) out of a published crate, so a template's
/// manifest is checked in as `Cargo.toml.template`.
#[must_use]
pub fn destination(path: &str) -> &str {
    path.strip_suffix(TEMPLATE_SUFFIX).unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::EMBEDDED;

    #[test]
    fn every_name_resolves_to_a_directed_embedded_template() {
        for name in names() {
            let template = template(name).unwrap_or_else(|| panic!("`{name}` not in the catalog"));
            assert!(
                EMBEDDED.iter().any(|embedded| embedded.dir == template.dir),
                "catalog name `{name}` resolves to `{}`, which is not embedded",
                template.dir
            );
            let files =
                files(name).unwrap_or_else(|| panic!("template `{name}` resolves to no files"));
            assert!(!files.is_empty(), "template `{name}` has no files");
            assert!(
                files
                    .iter()
                    .any(|file| destination(file.path) == "Cargo.toml"),
                "template `{name}` has no manifest among its files"
            );
        }
    }

    #[test]
    fn every_template_directory_is_in_the_catalog() {
        for embedded in EMBEDDED {
            let known = TEMPLATES
                .iter()
                .any(|template| template.dir == embedded.dir);
            assert!(
                known,
                "`{}` is embedded but not in the catalog",
                embedded.dir
            );
        }
    }

    #[test]
    fn names_are_unique() {
        let names: Vec<&str> = names().collect();
        let count = names.len();
        assert_eq!(
            count,
            names
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            "the catalog names a template twice"
        );
    }

    #[test]
    fn destination_strips_the_manifest_suffix_only() {
        assert_eq!(destination("Cargo.toml.template"), "Cargo.toml");
        assert_eq!(destination("src/lib.rs"), "src/lib.rs");
        assert_eq!(
            destination("deploy/a.template/x.template"),
            "deploy/a.template/x"
        );
    }

    #[test]
    fn a_monorepo_template_names_embedded_apps() {
        let named = apps("monorepo");
        assert!(
            !named.is_empty(),
            "the monorepo template names no Apps (it is a Monorepo template)"
        );
        for app in named {
            let files = files("monorepo")
                .unwrap_or_else(|| panic!("the monorepo template has no files"))
                .iter()
                .filter(|file| file.path.starts_with(app.dir))
                .map(|file| {
                    file.path
                        .strip_prefix(&format!("{}/", app.dir))
                        .expect("the prefix matched")
                })
                .collect::<Vec<_>>();
            assert!(
                !files.is_empty(),
                "App `{}` (`{}`) has no files in the template",
                app.name,
                app.dir
            );
            assert!(
                files.contains(&"Cargo.toml.template")
                    || files.contains(&"package.json")
                    || files.contains(&"pubspec.yaml"),
                "App `{}` has no manifest (`Cargo.toml.template`, `package.json` or `pubspec.yaml`)",
                app.name
            );
        }
        assert!(
            apps("actix").is_empty(),
            "a single-app template is not a monorepo"
        );
    }

    /// A JS App's package is named after the App the catalog names: its
    /// `package.json` declares `"name": "<app>"`, which init renames
    /// after the project ([`crate::rename`], workspace ADR 0027).
    #[test]
    fn a_js_apps_package_is_named_after_its_app() {
        let files =
            files("monorepo").unwrap_or_else(|| panic!("the monorepo template has no files"));
        for app in apps("monorepo") {
            let manifest = format!("{}/package.json", app.dir);
            let Some(file) = files.iter().find(|file| file.path == manifest) else {
                continue;
            };
            let text = String::from_utf8_lossy(file.bytes);
            assert!(
                text.contains(&format!("\"name\": \"{}\",", app.name)),
                "`{manifest}` does not name its package `{}`",
                app.name
            );
        }
    }

    /// A Flutter App's package is named after the App the catalog names:
    /// its `pubspec.yaml` declares `name: <app>`, which init renames
    /// after the project ([`crate::rename`], workspace ADR 0027).
    #[test]
    fn a_flutter_apps_package_is_named_after_its_app() {
        let files =
            files("monorepo").unwrap_or_else(|| panic!("the monorepo template has no files"));
        for app in apps("monorepo") {
            let manifest = format!("{}/pubspec.yaml", app.dir);
            let Some(file) = files.iter().find(|file| file.path == manifest) else {
                continue;
            };
            let text = String::from_utf8_lossy(file.bytes);
            assert!(
                text.lines()
                    .any(|line| line.trim_end() == format!("name: {}", app.name)),
                "`{manifest}` does not name its package `{}`",
                app.name
            );
        }
    }

    /// The monorepo's Apps: the API, and the web, desktop and mobile Apps
    /// that call it.
    #[test]
    fn the_monorepo_names_its_four_apps() {
        let named: Vec<(&str, &str)> = apps("monorepo")
            .iter()
            .map(|app| (app.name, app.dir))
            .collect();
        assert_eq!(
            named,
            [
                ("api", "apps/api"),
                ("web", "apps/web"),
                ("desktop", "apps/desktop"),
                ("mobile", "apps/mobile"),
            ]
        );
    }

    /// Every Rust App of the monorepo (one with a `Cargo.toml.template`) is
    /// a member of the root workspace, so `cargo -p <package>` reaches it
    /// from the root and the root `Cargo.lock` covers it.
    #[test]
    fn every_rust_app_is_a_member_of_the_root_workspace() {
        let files =
            files("monorepo").unwrap_or_else(|| panic!("the monorepo template has no files"));
        let root = files
            .iter()
            .find(|file| file.path == "Cargo.toml.template")
            .map(|file| String::from_utf8_lossy(file.bytes))
            .unwrap_or_else(|| panic!("the monorepo template has no root manifest"));
        let members = root
            .lines()
            .find(|line| line.starts_with("members"))
            .unwrap_or_else(|| panic!("the root manifest names no members:\n{root}"));
        for app in apps("monorepo") {
            let manifest = format!("{}/Cargo.toml.template", app.dir);
            if files.iter().any(|file| file.path == manifest) {
                assert!(
                    members.contains(&format!("\"{}\"", app.dir)),
                    "the Rust App `{}` is not a root workspace member: {members}",
                    app.name
                );
            }
        }
    }

    /// The desktop App ships as the package `desktop`, which init renames
    /// after the project ([`crate::rename`]).
    #[test]
    fn the_desktop_apps_package_is_named_desktop() {
        let manifest = files("monorepo")
            .unwrap_or_else(|| panic!("the monorepo template has no files"))
            .iter()
            .find(|file| file.path == "apps/desktop/Cargo.toml.template")
            .map(|file| String::from_utf8_lossy(file.bytes))
            .unwrap_or_else(|| panic!("the desktop App has no manifest"));
        assert!(
            manifest.contains("\nname = \"desktop\"\n"),
            "apps/desktop's package is not named `desktop`:\n{manifest}"
        );
    }

    /// The desktop App reaches the API only through the generated
    /// `clients/rust` (workspace ADR 0031): its manifest depends on the
    /// client by path, so a contract change `rok gen` regenerates breaks or
    /// flows through its build, and no source of its calls HTTP by hand.
    #[test]
    fn the_desktop_app_calls_the_api_only_through_clients_rust() {
        let files =
            files("monorepo").unwrap_or_else(|| panic!("the monorepo template has no files"));
        let manifest = files
            .iter()
            .find(|file| file.path == "apps/desktop/Cargo.toml.template")
            .map(|file| String::from_utf8_lossy(file.bytes))
            .unwrap_or_else(|| panic!("the desktop App has no manifest"));
        assert!(
            manifest.contains("\napi-client = { path = \"../../clients/rust\" }\n"),
            "apps/desktop does not depend on clients/rust by path:\n{manifest}"
        );
        for file in files
            .iter()
            .filter(|file| file.path.starts_with("apps/desktop/src/"))
        {
            let text = String::from_utf8_lossy(file.bytes);
            for by_hand in ["HttpClient", "http::Options", "reqwest"] {
                assert!(
                    !text.contains(by_hand),
                    "`{}` calls HTTP by hand (`{by_hand}`)",
                    file.path
                );
            }
        }
    }

    /// The api App's generated code (`src/db/mod.rs` among it, marked
    /// `@generated`) is embedded but never copied: init leaves it to `rok
    /// gen`, and `apps/api` does not build until that runs. So the
    /// README's first commands must run it.
    #[test]
    fn the_monorepo_readme_starts_with_rok_gen() {
        let files =
            files("monorepo").unwrap_or_else(|| panic!("the monorepo template has no files"));
        let db = files
            .iter()
            .find(|file| file.path == "apps/api/src/db/mod.rs")
            .map(|file| String::from_utf8_lossy(file.bytes))
            .unwrap_or_else(|| panic!("apps/api has no src/db/mod.rs"));
        assert!(
            db.lines()
                .next()
                .is_some_and(|line| line.contains("@generated by rok-data-sqlc")),
            "apps/api's `src/db/mod.rs` is no longer generated: this test's premise changed"
        );
        let readme = files
            .iter()
            .find(|file| file.path == "README.md")
            .map(|file| String::from_utf8_lossy(file.bytes).replace("\r\n", "\n"))
            .unwrap_or_else(|| panic!("the monorepo template has no README.md"));
        let start = readme
            .split("```sh\n")
            .nth(1)
            .and_then(|rest| rest.split("```").next())
            .unwrap_or_else(|| panic!("the monorepo README has no sh block"));
        let commands: Vec<&str> = start.lines().collect();
        assert_eq!(
            commands.first().copied(),
            Some("rok init --template monorepo my-app"),
            "{start}"
        );
        let build = readme.find("cargo run").unwrap_or(readme.len());
        let generate = readme.find("\nrok gen\n").unwrap_or(usize::MAX);
        assert!(
            commands.contains(&"rok gen") && generate < build,
            "the README's first block does not run `rok gen` before any build:\n{start}"
        );
    }

    /// Every template ships, at its root (the Monorepo's included),
    /// `.vscode/settings.json` sending rust-analyzer's builds to
    /// `target/rust-analyzer`, so the editor never holds `cargo test`'s
    /// build lock. It is scaffolded once (the user's: `rok gen` never
    /// rewrites it), and the README says how other editors do the same.
    #[test]
    fn every_template_gives_rust_analyzer_its_own_target() {
        for name in names() {
            let files = files(name).unwrap_or_else(|| panic!("template `{name}` has no files"));
            let text = |path: &str| {
                files
                    .iter()
                    .find(|file| file.path == path)
                    .map(|file| String::from_utf8_lossy(file.bytes).replace("\r\n", "\n"))
                    .unwrap_or_else(|| panic!("template `{name}` has no `{path}`"))
            };
            let settings = text(".vscode/settings.json");
            assert!(
                settings
                    .lines()
                    .next()
                    .is_some_and(|line| line.starts_with("// Scaffolded once by rok-data-sqlc")),
                "`{name}`'s `.vscode/settings.json` is not marked scaffolded once:\n{settings}"
            );
            assert!(
                settings.contains("\"rust-analyzer.cargo.targetDir\": true"),
                "`{name}`'s `.vscode/settings.json` leaves rust-analyzer in `target/`:\n{settings}"
            );
            let readme = text("README.md");
            assert!(
                readme.contains("target/rust-analyzer") && readme.contains("cargo.targetDir"),
                "`{name}`'s README does not say how other editors give rust-analyzer its own target"
            );
        }
    }

    #[test]
    fn the_catalog_names_its_templates() {
        let names: Vec<&str> = names().collect();
        assert!(names.contains(&"actix"), "the catalog lost `actix`");
        assert!(names.contains(&"axum"), "the catalog lost `axum`");
    }

    /// `--template grpc` is the tonic API (workspace ADR 0030), a
    /// single-app template.
    #[test]
    fn grpc_names_the_grpc_api_template() {
        let grpc = template("grpc").unwrap_or_else(|| panic!("the catalog names no `grpc`"));
        assert_eq!(grpc.dir, "grpc-api");
        assert!(apps("grpc").is_empty(), "the grpc template is a single app");
    }

    /// Every Module's name, by template, with every one of its Modules.
    fn every_module(name: &str) -> Vec<&'static str> {
        modules(name).iter().map(|module| module.name).collect()
    }

    /// The text of a UTF-8 template file.
    fn text(file: &File) -> Option<&'static str> {
        std::str::from_utf8(file.bytes).ok()
    }

    /// Every build of `template`: one per framework, by its name, for a
    /// Monorepo template; its one, unnamed, for a single-app template.
    fn builds(template: &Template) -> Vec<(Option<&'static str>, &'static [File])> {
        if template.frameworks.is_empty() {
            return vec![(None, files(template.name).unwrap_or_default())];
        }
        template
            .frameworks
            .iter()
            .map(|framework| {
                let files = files_for(template.name, framework.name)
                    .unwrap_or_else(|error| panic!("{error}"));
                (Some(framework.name), files)
            })
            .collect()
    }

    #[test]
    fn the_monorepo_declares_api_keys_across_the_api_and_web_apps() {
        let module = modules("monorepo")
            .iter()
            .find(|module| module.name == "api-keys")
            .unwrap_or_else(|| panic!("the monorepo has no `api-keys` Module"));
        let reached: Vec<&str> = module.apps.iter().map(|part| part.app).collect();
        assert_eq!(reached, ["api", "web"]);
        assert!(modules("axum").is_empty() && modules("nope").is_empty());
    }

    /// A Module's own files are files of its Template, whatever its
    /// framework, in Apps the Template has; the Modules it needs are its
    /// Template's.
    #[test]
    fn every_module_names_files_its_template_has() {
        for template in TEMPLATES {
            for (framework, files) in builds(template) {
                for module in template.modules {
                    for entry in module_paths(template, module, |part| part.files) {
                        assert!(
                            files.iter().any(|file| covers(&entry, file.path)),
                            "`{}`'s `{entry}` is no file of `{}` ({framework:?})",
                            module.name,
                            template.name
                        );
                    }
                }
            }
            for module in template.modules {
                for part in module.apps {
                    assert!(
                        template.apps.iter().any(|app| app.name == part.app),
                        "`{}` names no App `{}` of `{}`",
                        module.name,
                        part.app,
                        template.name
                    );
                }
                for need in module.needs {
                    assert!(
                        every_module(template.name).contains(need),
                        "`{}` needs `{need}`, no Module of `{}`",
                        module.name,
                        template.name
                    );
                }
            }
        }
    }

    /// Every fence in a template's files reads, and a Template with
    /// Modules fences only its Modules, whatever its framework: a fence
    /// the catalog doesn't know would stay when its Module is left out.
    /// Each Module is fenced somewhere, in every build. (A single-app
    /// template shares some of the monorepo API App's files, fences and
    /// all; its fences are inert until it declares the Module.)
    #[test]
    fn every_fence_names_a_module_of_its_template() {
        for template in TEMPLATES {
            for (framework, files) in builds(template) {
                let mut fenced = std::collections::BTreeSet::new();
                for file in files {
                    let Some(text) = text(file) else { continue };
                    let found = crate::module::fences(text).unwrap_or_else(|error| {
                        panic!("{}/{} ({framework:?}): {error}", template.dir, file.path)
                    });
                    for fence in found {
                        if template.modules.is_empty() {
                            continue;
                        }
                        assert!(
                            template
                                .modules
                                .iter()
                                .any(|module| module.name == fence.module),
                            "{}/{} ({framework:?}) fences `{}`, no Module of `{}`",
                            template.dir,
                            file.path,
                            fence.module,
                            template.name
                        );
                        fenced.insert(fence.module);
                    }
                }
                for module in template.modules {
                    assert!(
                        fenced.contains(module.name),
                        "`{}` ({framework:?}) fences `{}` nowhere",
                        template.name,
                        module.name
                    );
                }
            }
        }
    }

    #[test]
    fn nothing_left_out_is_the_templates_files() {
        for name in names() {
            let without =
                files_without(name, &[]).unwrap_or_else(|error| panic!("`{name}`: {error}"));
            let all = files(name).unwrap_or_default();
            assert_eq!(without.files.len(), all.len(), "`{name}`");
            for (kept, file) in without.files.iter().zip(all) {
                assert_eq!(kept.path, file.path);
                assert!(matches!(kept.bytes, Cow::Borrowed(bytes) if bytes == file.bytes));
            }
            assert!(without.regenerate.is_empty(), "`{name}` regenerates");
        }
    }

    /// The code names of `api-keys`, as its own files spell them in each
    /// language.
    const API_KEYS_NAMES: &[&str] = &["api_key", "ApiKey", "api-keys", "apiKeys", "x-api-key"];

    /// With `api-keys` left out, whatever the framework, its own files are
    /// gone, its fences with them, and no file but a regenerated one still
    /// names its code.
    #[test]
    fn leaving_api_keys_out_drops_its_files_fences_and_every_reference() {
        for framework in frameworks("monorepo") {
            leaving_api_keys_out_of(framework.name);
        }
    }

    fn leaving_api_keys_out_of(framework: &str) {
        let without = files_with("monorepo", Some(framework), &["api-keys"])
            .unwrap_or_else(|error| panic!("leaving `api-keys` out of {framework}: {error}"));
        let paths: Vec<&str> = without.files.iter().map(|file| file.path).collect();
        for gone in [
            "apps/api/src/features/api_keys/service.rs",
            "apps/api/src/shared/security/api_key.rs",
            "apps/api/schema/0004_api_keys.sql",
            "apps/api/migrations/0004_api_keys.up.sql",
            "apps/web/src/features/api-keys/queries.ts",
            "apps/web/src/routes/_app/settings/api-keys.tsx",
        ] {
            assert!(!paths.contains(&gone), "`{gone}` is kept");
        }
        assert!(paths.contains(&"apps/api/src/app/router.rs"));
        let regenerated: Vec<&str> = without
            .regenerate
            .iter()
            .flat_map(|set| set.paths.iter().copied())
            .collect();
        assert!(regenerated.contains(&"apps/web/src/routeTree.gen.ts"));
        for file in &without.files {
            let Ok(text) = std::str::from_utf8(&file.bytes) else {
                continue;
            };
            assert_eq!(
                crate::module::fences(text).map(|fences| fences.len()),
                Ok(0),
                "`{}` keeps a fence",
                file.path
            );
            // A formatter would rewrite a gap left where a fence was.
            if matches!(file.bytes, Cow::Owned(_)) {
                assert!(
                    !text.contains("\n\n\n") && !text.ends_with("\n\n"),
                    "`{}` keeps a blank line too many where a fence was",
                    file.path
                );
            }
            // The Apps `api-keys` reaches; elsewhere `api_key` is someone
            // else's (Firebase's configuration, say).
            let reached = ["apps/api/", "apps/web/"]
                .iter()
                .any(|dir| file.path.starts_with(dir));
            if !reached
                || regenerated.iter().any(|entry| covers(entry, file.path))
                // The target document the contract test compares against:
                // an API the template's grows from, not this project's.
                || file.path == "apps/api/tests/spec/openapi.json"
            {
                continue;
            }
            for name in API_KEYS_NAMES {
                assert!(
                    !text.contains(name),
                    "`{}` still names `{name}`, outside a fence",
                    file.path
                );
            }
        }
    }

    /// Every project is LF-only, whatever the machine it is checked out
    /// on: each Template's root holds `.gitattributes` with `* text=auto
    /// eol=lf`, and a Monorepo's covers every App, so no App holds one.
    #[test]
    fn every_template_makes_its_project_lf_only() {
        for template in TEMPLATES {
            for (framework, files) in builds(template) {
                let rules: Vec<&str> = files
                    .iter()
                    .filter(|file| file.path.ends_with(".gitattributes"))
                    .map(|file| file.path)
                    .collect();
                assert_eq!(
                    rules,
                    [".gitattributes"],
                    "`{}` ({framework:?}): `.gitattributes` at the root only",
                    template.name
                );
                let root = files
                    .iter()
                    .find(|file| file.path == ".gitattributes")
                    .and_then(text)
                    .unwrap_or_default();
                assert!(
                    root.lines().any(|line| line.trim() == "* text=auto eol=lf"),
                    "`{}`'s `.gitattributes` does not make it LF-only:\n{root}",
                    template.name
                );
            }
        }
    }

    #[test]
    fn the_monorepo_is_built_with_axum_by_default_or_actix_web() {
        let names: Vec<&str> = frameworks("monorepo").iter().map(|fw| fw.name).collect();
        assert_eq!(names, ["axum", "actix_web"]);
        assert!(frameworks("axum").is_empty() && frameworks("nope").is_empty());
        let default = files("monorepo").unwrap_or_default();
        let axum = files_for("monorepo", "axum").unwrap_or_else(|error| panic!("{error}"));
        assert!(std::ptr::eq(default, axum), "the default is not axum's");
        let actix = files_for("monorepo", "actix_web").unwrap_or_else(|error| panic!("{error}"));
        let manifest = |files: &[File]| {
            files
                .iter()
                .find(|file| file.path == "apps/api/Cargo.toml.template")
                .and_then(text)
                .unwrap_or_else(|| panic!("no API manifest"))
        };
        assert!(manifest(axum).contains("name = \"axum-api\""));
        assert!(manifest(actix).contains("name = \"actix-api\""));
        for files in [axum, actix] {
            let api = manifest(files);
            assert!(api.contains("api-client = { path = \"../../clients/rust\" }"));
            assert!(
                !api.contains("[workspace]"),
                "the API App is its own workspace"
            );
            let paths: Vec<&str> = files.iter().map(|file| file.path).collect();
            for kept in [
                "Cargo.lock",
                "apps/api/Dockerfile",
                "apps/api/tests/client/server.rs",
            ] {
                assert!(paths.contains(&kept), "no `{kept}`");
            }
            for root in ["apps/api/Cargo.lock", "apps/api/.github/workflows/ci.yml"] {
                assert!(!paths.contains(&root), "`{root}` is the root's");
            }
            assert!(!paths.iter().any(|path| path.starts_with("frameworks/")));
        }
        // The Monorepo's own files name the framework's package.
        let rok_toml = actix
            .iter()
            .find(|file| file.path == "rok.toml")
            .and_then(text)
            .unwrap_or_default();
        assert!(rok_toml.contains("\"actix-api\"") && !rok_toml.contains("axum-api"));
    }

    #[test]
    fn a_framework_the_monorepo_has_none_of_is_refused_naming_its_own() {
        let error = files_for("monorepo", "grpc").expect_err("no gRPC Monorepo");
        assert_eq!(
            error.to_string(),
            "the `monorepo` template's API App can't be built with `grpc`; it can with \
             `axum`, `actix_web`"
        );
    }

    #[test]
    fn a_framework_asked_of_a_single_app_template_names_the_one_to_use() {
        let error = files_for("axum", "actix_web").expect_err("axum is axum's");
        assert_eq!(
            error,
            WithoutError::SingleApp {
                template: "axum",
                framework: "actix_web".to_owned(),
                instead: Some("actix"),
            }
        );
        assert_eq!(
            error.to_string(),
            "the `axum` template is one App with its own framework; only a Monorepo \
             template is built with one (for `actix_web`, use the `actix` template)"
        );
        let error = files_for("axum", "axum").expect_err("axum is axum's");
        assert!(matches!(
            error,
            WithoutError::SingleApp { instead: None, .. }
        ));
    }

    #[test]
    fn an_unknown_module_is_refused_naming_it_and_the_known_ones() {
        let error = files_without("monorepo", &["api-keys", "nope", "gone"])
            .expect_err("unknown Modules are refused");
        assert_eq!(
            error,
            WithoutError::UnknownModules {
                template: "monorepo",
                unknown: vec!["nope".to_owned(), "gone".to_owned()],
                known: vec!["api-keys"],
            }
        );
        assert_eq!(
            error.to_string(),
            "the `monorepo` template has no Modules `nope`, `gone`; its Modules are `api-keys`"
        );
        assert_eq!(
            files_without("axum", &["api-keys"])
                .expect_err("axum has no Modules")
                .to_string(),
            "the `axum` template has no Module `api-keys`; it has no Modules"
        );
        assert!(matches!(
            files_without("nope", &[]),
            Err(WithoutError::UnknownTemplate { .. })
        ));
    }

    #[test]
    fn a_module_a_kept_one_needs_is_refused_naming_both() {
        const MODULES: &[Module] = &[
            Module {
                name: "media",
                apps: &[],
                needs: &[],
            },
            Module {
                name: "audit-log",
                apps: &[],
                needs: &["media"],
            },
        ];
        let error =
            check_left_out("monorepo", MODULES, &["media"]).expect_err("`audit-log` needs `media`");
        assert_eq!(
            error,
            WithoutError::Needed {
                module: "media",
                needed_by: "audit-log",
            }
        );
        assert_eq!(
            error.to_string(),
            "`media` can't be left out: `audit-log` needs it \
             (leave out `audit-log` too, or keep `media`)"
        );
        assert_eq!(
            check_left_out("monorepo", MODULES, &["media", "audit-log"]),
            Ok(())
        );
        assert_eq!(check_left_out("monorepo", MODULES, &["audit-log"]), Ok(()));
    }
}
