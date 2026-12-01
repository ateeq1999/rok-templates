//! A Module's fences (workspace ADR 0033): in a file outside a Module's
//! own, the Module's wiring lines sit between `rok:module <name>` and
//! `rok:end-module`, each a line of its own in the file's comment syntax:
//!
//! ```text
//! // rok:module api-keys
//! .merge(api_keys::routes())
//! // rok:end-module
//! ```
//!
//! [`leave_out`] drops the fences of the Modules left out, fence lines and
//! all, and keeps every other fence as it is: a project that keeps a Module
//! keeps its fences, so a later command can still tell what belongs to it.
//! A fence is not an Integration point (ADR 0029's `rok:point`).

use std::borrow::Cow;
use std::fmt;

/// What opens a fence, followed by the Module's name.
const OPEN: &str = "rok:module ";

/// What closes a fence.
const CLOSE: &str = "rok:end-module";

/// One Module's fence in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fence {
    /// The Module the fence holds the wiring of.
    pub module: String,
    /// The 1-based line of its `rok:module` marker.
    pub opens: usize,
    /// The 1-based line of its `rok:end-module` marker.
    pub closes: usize,
}

/// Why a file's fences can't be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FenceError {
    /// A `rok:module` with no `rok:end-module` after it.
    Unclosed {
        /// The Module it opens.
        module: String,
        /// Its 1-based line.
        line: usize,
    },
    /// A `rok:end-module` with no fence open.
    Unopened {
        /// Its 1-based line.
        line: usize,
    },
    /// A `rok:module` inside another Module's fence: fences don't nest.
    Nested {
        /// The Module whose fence is open.
        outer: String,
        /// The Module the inner marker opens.
        inner: String,
        /// The inner marker's 1-based line.
        line: usize,
    },
}

impl fmt::Display for FenceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unclosed { module, line } => write!(
                f,
                "line {line}: `rok:module {module}` has no `rok:end-module` after it"
            ),
            Self::Unopened { line } => {
                write!(
                    f,
                    "line {line}: `rok:end-module` closes no `rok:module` fence"
                )
            }
            Self::Nested { outer, inner, line } => write!(
                f,
                "line {line}: `rok:module {inner}` opens inside `{outer}`'s fence; fences don't nest"
            ),
        }
    }
}

impl std::error::Error for FenceError {}

/// A marker a line holds.
enum Marker<'a> {
    Open(&'a str),
    Close,
}

/// The marker `line` is, if it is one: the marker and nothing else but
/// comment punctuation and whitespace (`//`, `#`, `--`, `/* */`,
/// `{/* */}`, `<!-- -->`), so prose that names a marker is not one.
fn marker(line: &str) -> Option<Marker<'_>> {
    let is_punctuation = |text: &str| {
        text.chars()
            .all(|c| c.is_whitespace() || "/*#-<>!{}".contains(c))
    };
    if let Some(at) = line.find(OPEN) {
        let rest = &line[at + OPEN.len()..];
        let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let (name, after) = rest.split_at(end);
        let named = !name.is_empty()
            && name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
        return (named && is_punctuation(&line[..at]) && is_punctuation(after))
            .then_some(Marker::Open(name));
    }
    let at = line.find(CLOSE)?;
    (is_punctuation(&line[..at]) && is_punctuation(&line[at + CLOSE.len()..]))
        .then_some(Marker::Close)
}

/// The fences of `text`, in order.
///
/// # Errors
///
/// A fence left open, one closed twice, or one opened inside another.
pub fn fences(text: &str) -> Result<Vec<Fence>, FenceError> {
    let mut found = Vec::new();
    let mut open: Option<(&str, usize)> = None;
    for (index, line) in text.lines().enumerate() {
        let number = index + 1;
        match (marker(line), open) {
            (Some(Marker::Open(inner)), Some((outer, _))) => {
                return Err(FenceError::Nested {
                    outer: outer.to_owned(),
                    inner: inner.to_owned(),
                    line: number,
                });
            }
            (Some(Marker::Open(module)), None) => open = Some((module, number)),
            (Some(Marker::Close), Some((module, opens))) => {
                found.push(Fence {
                    module: module.to_owned(),
                    opens,
                    closes: number,
                });
                open = None;
            }
            (Some(Marker::Close), None) => return Err(FenceError::Unopened { line: number }),
            (None, _) => {}
        }
    }
    match open {
        Some((module, line)) => Err(FenceError::Unclosed {
            module: module.to_owned(),
            line,
        }),
        None => Ok(found),
    }
}

/// `text` without the fences of the Modules `left_out`: each such fence's
/// lines, its markers among them, are dropped; every other line, other
/// Modules' fences included, stays byte for byte. Borrowed when nothing
/// is dropped.
///
/// # Errors
///
/// `text`'s fences can't be read ([`fences`]).
pub fn leave_out<'a>(text: &'a str, left_out: &[&str]) -> Result<Cow<'a, str>, FenceError> {
    let dropped: Vec<Fence> = fences(text)?
        .into_iter()
        .filter(|fence| left_out.contains(&fence.module.as_str()))
        .collect();
    if dropped.is_empty() {
        return Ok(Cow::Borrowed(text));
    }
    let kept = text
        .split_inclusive('\n')
        .enumerate()
        .filter(|(index, _)| {
            let number = index + 1;
            !dropped
                .iter()
                .any(|fence| (fence.opens..=fence.closes).contains(&number))
        })
        .map(|(_, line)| line)
        .collect();
    Ok(Cow::Owned(kept))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROUTER: &str = "let app = Router::new()\n    \
        .merge(auth::routes())\n    \
        // rok:module api-keys\n    \
        .merge(api_keys::routes())\n    \
        // rok:end-module\n    \
        .merge(media::routes());\n";

    #[test]
    fn a_module_left_out_loses_its_fence_and_its_lines() {
        assert_eq!(
            leave_out(ROUTER, &["api-keys"]).unwrap(),
            "let app = Router::new()\n    .merge(auth::routes())\n    .merge(media::routes());\n"
        );
    }

    #[test]
    fn a_kept_module_keeps_its_fence_byte_for_byte() {
        assert!(matches!(
            leave_out(ROUTER, &["media"]).unwrap(),
            Cow::Borrowed(text) if text == ROUTER
        ));
        assert!(matches!(leave_out(ROUTER, &[]).unwrap(), Cow::Borrowed(_)));
    }

    #[test]
    fn a_fence_takes_each_files_comment_syntax() {
        let text = "a\n-- rok:module api-keys\nb\n-- rok:end-module\n\
            # rok:module api-keys\nc\n# rok:end-module\n\
            <!-- rok:module api-keys -->\nd\n<!-- rok:end-module -->\n\
            {/* rok:module api-keys */}\ne\n{/* rok:end-module */}\nf";
        assert_eq!(leave_out(text, &["api-keys"]).unwrap(), "a\nf");
    }

    #[test]
    fn only_the_left_out_modules_fences_go() {
        let text = "// rok:module media\nm\n// rok:end-module\n\
            // rok:module api-keys\nk\n// rok:end-module\n";
        assert_eq!(
            leave_out(text, &["api-keys"]).unwrap(),
            "// rok:module media\nm\n// rok:end-module\n"
        );
    }

    #[test]
    fn prose_naming_a_marker_is_not_one() {
        let text = "//! A Module's lines sit between `rok:module <name>` and `rok:end-module`.\n";
        assert_eq!(fences(text).unwrap(), []);
    }

    #[test]
    fn fences_are_found_with_their_lines() {
        assert_eq!(
            fences(ROUTER).unwrap(),
            [Fence {
                module: "api-keys".to_owned(),
                opens: 3,
                closes: 5
            }]
        );
    }

    #[test]
    fn a_broken_fence_is_an_error_naming_its_line() {
        assert_eq!(
            fences("a\n// rok:module api-keys\nb\n"),
            Err(FenceError::Unclosed {
                module: "api-keys".to_owned(),
                line: 2
            })
        );
        assert_eq!(
            fences("a\n// rok:end-module\n"),
            Err(FenceError::Unopened { line: 2 })
        );
        assert_eq!(
            fences("// rok:module a\n// rok:module b\n// rok:end-module\n"),
            Err(FenceError::Nested {
                outer: "a".to_owned(),
                inner: "b".to_owned(),
                line: 2
            })
        );
    }
}
