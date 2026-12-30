//! Dual-consumer error output: an RFC 9457 Problem Details envelope, shared
//! across the MIF (Modeled Information Format) workspace's crates.
//!
//! A command-line tool or MCP server now answers to two audiences: the human
//! who reads the terminal, and the LLM agent that parses the bytes and
//! decides whether to retry, escalate, or abandon. The human is served by an
//! error enum's ordinary `Display` output (unchanged). The agent is served by
//! [`ProblemDetails`] — a serializable [RFC 9457] *Problem Details* envelope
//! carrying the five standard members plus the three agent extensions
//! (`retry_after`, `suggested_fix`, `code_actions`) and an [`Applicability`]
//! marker on every suggested fix and code action.
//!
//! This workspace deliberately has **no shared top-level error type** (see
//! `docs/adr/ADR-005-per-crate-thiserror-error-enums.md`) — `mif-core`,
//! `mif-schema`, `mif-ontology`, `mif-frontmatter`, `mif-embed`, and `mif-store` each fail
//! in genuinely different ways and keep their own `thiserror` enum. This
//! crate does not change that: instead of one central `Error` enum with a
//! `meta()` match (the pattern this crate adapts from
//! `attested-delivery/rust-template`'s `crates/problem.rs`), each crate's own
//! error enum implements [`ToProblem`] directly, using [`ProblemMeta`] to
//! keep its own per-variant type-URI/status/exit-code bookkeeping in one
//! place.
//!
//! [RFC 9457]: https://www.rfc-editor.org/rfc/rfc9457

use serde::{Deserialize, Serialize};

/// Base URI under which this workspace's problem-type identifiers are
/// namespaced.
///
/// Every implementer's `type` URI is derived as
/// `{ERROR_TYPE_BASE_URI}/{slug}/{version}` (e.g.
/// `https://modeled-information-format.github.io/mif-rs/references/errors/invalid-input/v1`),
/// and is dereferenceable: `docs/references/errors/{slug}/{version}.md`
/// publishes a real reference page at that path. The site has moved to
/// `https://mif-spec.dev/mif-rs/`, and these addresses redirect there. They
/// stay as they are, because released versions emit them and a published
/// identifier does not change.
pub const ERROR_TYPE_BASE_URI: &str =
    "https://modeled-information-format.github.io/mif-rs/references/errors";

/// How confidently an agent may apply a [`SuggestedFix`] or [`CodeAction`].
///
/// Modeled on the rustc diagnostic `Applicability` enum. Without this marker
/// an agent may apply a plausible-looking but wrong edit, so every suggested
/// fix and code action carries one. `Unspecified` is the safe default and
/// must be treated as `MaybeIncorrect` (escalate to a human) by consumers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Applicability {
    /// The agent may apply the edit and retry without human confirmation.
    MachineApplicable,
    /// The agent must escalate to a human before applying.
    MaybeIncorrect,
    /// The fix contains slots the agent must fill; lower confidence.
    HasPlaceholders,
    /// Applicability is unknown; consumers treat this as [`Self::MaybeIncorrect`].
    #[default]
    Unspecified,
}

/// A recovery suggestion tagged with an [`Applicability`] marker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct SuggestedFix {
    /// Free-text description of the recovery action.
    pub description: String,
    /// How confidently the fix may be applied.
    pub applicability: Applicability,
}

impl SuggestedFix {
    /// Creates a suggested fix from a description and an applicability marker.
    ///
    /// # Arguments
    ///
    /// * `description` - What the consumer should do to recover.
    /// * `applicability` - How confidently the fix may be applied.
    ///
    /// # Returns
    ///
    /// A new [`SuggestedFix`].
    #[must_use]
    pub fn new(description: impl Into<String>, applicability: Applicability) -> Self {
        Self {
            description: description.into(),
            applicability,
        }
    }
}

/// A structured edit an agent can apply directly, modeled on the LSP
/// `CodeAction` interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct CodeAction {
    /// Short, human-readable title for the action.
    pub title: String,
    /// The kind of action (e.g. `"quickfix"`), following LSP conventions.
    pub kind: String,
    /// How confidently the action may be applied.
    pub applicability: Applicability,
}

impl CodeAction {
    /// Creates a code action from a title, kind, and applicability marker.
    ///
    /// # Arguments
    ///
    /// * `title` - Short summary of the action.
    /// * `kind` - LSP-style action kind, e.g. `"quickfix"`.
    /// * `applicability` - How confidently the action may be applied.
    ///
    /// # Returns
    ///
    /// A new [`CodeAction`].
    #[must_use]
    pub fn new(
        title: impl Into<String>,
        kind: impl Into<String>,
        applicability: Applicability,
    ) -> Self {
        Self {
            title: title.into(),
            kind: kind.into(),
            applicability,
        }
    }
}

/// Classifies the error of a write that failed: the status that
/// [`classify_io_error`] gives, and what to do about it.
///
/// # Examples
///
/// ```rust
/// let full = std::io::Error::from(std::io::ErrorKind::StorageFull);
/// assert_eq!(mif_problem::classify_write_error(&full).0, 500);
/// let folder = std::io::Error::from(std::io::ErrorKind::IsADirectory);
/// let (status, fix) = mif_problem::classify_write_error(&folder);
/// assert_eq!(status, 400);
/// assert!(fix.description.contains("names a folder"));
/// ```
#[must_use]
pub fn classify_write_error(error: &std::io::Error) -> (u16, SuggestedFix) {
    let (status, fix, _) = classify_io_error(error);
    if matches!(
        error.kind(),
        std::io::ErrorKind::IsADirectory | std::io::ErrorKind::NotADirectory
    ) {
        return (status, fix);
    }
    let advice = "Check that the folder exists and can be written to, and that the disk is not \
                  full, then retry.";
    (
        status,
        SuggestedFix::new(advice, Applicability::MaybeIncorrect),
    )
}

/// Classifies a `std::io::Error` for RFC 9457 rendering.
///
/// Every crate wrapping a bare I/O failure (reading an input file, an
/// ontology definition, a cached model file, ...) uses this to agree on how
/// a likely path mistake differs from a genuine I/O fault.
///
/// [`std::io::ErrorKind::NotFound`] and [`std::io::ErrorKind::PermissionDenied`]
/// are treated as probably-caller-input mistakes — a 4xx status
/// (404/403 respectively) with [`Applicability::MaybeIncorrect`] and a
/// "verify the path" suggested fix. [`std::io::ErrorKind::InvalidData`],
/// which is what reading a file as text gives when it is not UTF-8, is a
/// fault of the file: status 422, and a fix that says so. [`std::io::ErrorKind::IsADirectory`] and
/// [`std::io::ErrorKind::NotADirectory`] are a mistaken path: status 400, and a
/// fix to check it. Every other kind is treated as a
/// genuine I/O fault — status 500 with [`Applicability::Unspecified`] and a
/// fix that does not imply user error, since an agent branching on the
/// numeric `status` field must not misclassify a disk/permissions failure as
/// something the caller can simply correct and retry.
///
/// # Returns
///
/// The `(status, suggested_fix, code_action)` triple to attach to the
/// envelope in place of the caller's own static defaults.
#[must_use]
pub fn classify_io_error(error: &std::io::Error) -> (u16, SuggestedFix, CodeAction) {
    match error.kind() {
        std::io::ErrorKind::NotFound => (
            404,
            SuggestedFix::new(
                "Verify the path exists, then retry.",
                Applicability::MaybeIncorrect,
            ),
            CodeAction::new(
                "Correct the file path",
                "quickfix",
                Applicability::MaybeIncorrect,
            ),
        ),
        std::io::ErrorKind::PermissionDenied => (
            403,
            SuggestedFix::new(
                "Verify the path is readable (check file/directory permissions), then retry.",
                Applicability::MaybeIncorrect,
            ),
            CodeAction::new(
                "Correct the file permissions or path",
                "quickfix",
                Applicability::MaybeIncorrect,
            ),
        ),
        std::io::ErrorKind::IsADirectory | std::io::ErrorKind::NotADirectory => (
            400,
            SuggestedFix::new(
                "Check the path: it names a folder where a file is needed, or a file where a \
                 folder is.",
                Applicability::MaybeIncorrect,
            ),
            CodeAction::new(
                "Correct the path",
                "quickfix",
                Applicability::MaybeIncorrect,
            ),
        ),
        std::io::ErrorKind::InvalidData => (
            422,
            SuggestedFix::new(
                "Save the file as UTF-8 text, then retry. Retrying with the file as it is \
                 fails again.",
                Applicability::MaybeIncorrect,
            ),
            CodeAction::new(
                "Save the file as UTF-8",
                "quickfix",
                Applicability::MaybeIncorrect,
            ),
        ),
        _ => (
            500,
            SuggestedFix::new(
                "This indicates an I/O problem, not a mistaken path. Check disk and \
                 permissions state and retry.",
                Applicability::Unspecified,
            ),
            CodeAction::new(
                "Retry the operation",
                "quickfix",
                Applicability::Unspecified,
            ),
        ),
    }
}

/// An [RFC 9457] *Problem Details* envelope for machine consumers.
///
/// Serializes under the `application/problem+json` media type. It carries
/// the five standard members (`type`, `title`, `status`, `detail`,
/// `instance`), the three agent extensions (`retry_after`, `suggested_fix`,
/// `code_actions`), and the optional `exit_code` extension. `retry_after`
/// serializes even when `None` (as JSON `null`) so an agent never has to
/// guess whether a class is transient.
///
/// Build one with [`ProblemDetails::new`] and the `with_*` methods, or
/// (preferred, for a crate's own error enum) with [`ProblemMeta::into_details`].
///
/// [RFC 9457]: https://www.rfc-editor.org/rfc/rfc9457
///
/// # Examples
///
/// ```rust
/// use mif_problem::{Applicability, ProblemDetails, SuggestedFix};
///
/// let problem = ProblemDetails::new(
///     "https://modeled-information-format.github.io/mif-rs/references/errors/invalid-input/v1",
///     "Invalid input",
///     400,
///     "the supplied file was not valid JSON",
///     "urn:mif-cli:invalid-input",
/// )
/// .with_exit_code(2)
/// .with_suggested_fix(SuggestedFix::new(
///     "Check the file is well-formed JSON and retry.",
///     Applicability::MaybeIncorrect,
/// ));
///
/// assert_eq!(problem.status, 400);
/// assert_eq!(problem.retry_after, None);
/// assert!(problem.to_json().contains("\"type\""));
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct ProblemDetails {
    /// A URI reference identifying the problem type. Stable and versioned.
    #[serde(rename = "type")]
    pub problem_type: String,
    /// Short, human-readable summary of the problem type. Stable per `type`.
    pub title: String,
    /// Numeric status mapping to a status class (see also `exit_code`).
    pub status: u16,
    /// Human-readable explanation specific to this occurrence.
    pub detail: String,
    /// URI reference identifying this specific occurrence.
    pub instance: String,
    /// When the operation may safely be retried (delta-seconds). Explicitly
    /// `null` for non-transient errors so agents do not have to guess.
    pub retry_after: Option<u64>,
    /// A recovery suggestion, tagged with an applicability marker.
    pub suggested_fix: Option<SuggestedFix>,
    /// Structured edits the agent can apply directly.
    pub code_actions: Vec<CodeAction>,
    /// The process exit code emitted alongside the error, if known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub exit_code: Option<u8>,
}

impl ProblemDetails {
    /// Creates an envelope from the five RFC 9457 standard members.
    ///
    /// `retry_after`, `suggested_fix`, `code_actions`, and `exit_code` start
    /// empty; add them with the `with_*` methods.
    ///
    /// # Arguments
    ///
    /// * `problem_type` - Stable, versioned problem-type URI.
    /// * `title` - Short summary, stable per `problem_type`.
    /// * `status` - Numeric status class.
    /// * `detail` - This-occurrence explanation.
    /// * `instance` - URI identifying this occurrence.
    ///
    /// # Returns
    ///
    /// A new [`ProblemDetails`] with no extensions set.
    #[must_use]
    pub fn new(
        problem_type: impl Into<String>,
        title: impl Into<String>,
        status: u16,
        detail: impl Into<String>,
        instance: impl Into<String>,
    ) -> Self {
        Self {
            problem_type: problem_type.into(),
            title: title.into(),
            status,
            detail: detail.into(),
            instance: instance.into(),
            retry_after: None,
            suggested_fix: None,
            code_actions: Vec::new(),
            exit_code: None,
        }
    }

    /// Sets `retry_after` to `seconds`, marking the error as transient.
    #[must_use]
    pub const fn with_retry_after(mut self, seconds: u64) -> Self {
        self.retry_after = Some(seconds);
        self
    }

    /// Attaches a [`SuggestedFix`].
    #[must_use]
    pub fn with_suggested_fix(mut self, fix: SuggestedFix) -> Self {
        self.suggested_fix = Some(fix);
        self
    }

    /// Appends a [`CodeAction`] to `code_actions`.
    #[must_use]
    pub fn with_code_action(mut self, action: CodeAction) -> Self {
        self.code_actions.push(action);
        self
    }

    /// Sets the `exit_code` extension.
    #[must_use]
    pub const fn with_exit_code(mut self, code: u8) -> Self {
        self.exit_code = Some(code);
        self
    }

    /// Serializes the envelope as a compact `application/problem+json` string.
    ///
    /// # Returns
    ///
    /// The compact JSON representation. Returns `"{}"` only if serialization
    /// fails, which cannot happen for this all-owned, self-describing struct.
    #[must_use]
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| String::from("{}"))
    }

    /// Serializes the envelope as pretty-printed `application/problem+json`.
    ///
    /// # Returns
    ///
    /// The indented JSON representation, suitable for human inspection.
    #[must_use]
    pub fn to_json_pretty(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_else(|_| String::from("{}"))
    }
}

/// Reusable per-variant problem-type metadata.
///
/// An implementing crate defines one [`ProblemMeta`] per error variant (slug,
/// version, title, status, exit code) and converts it to a full
/// [`ProblemDetails`] with [`ProblemMeta::into_details`], keeping the
/// URI/version/status/exit-code bookkeeping for that crate's errors in one
/// place — extending the enum means adding one match arm, not editing several
/// parallel constructions.
#[derive(Debug, Clone, Copy)]
pub struct ProblemMeta {
    /// Stable, URL-safe slug for the problem type.
    pub slug: &'static str,
    /// Version segment of the type URI (e.g. `"v1"`). Per-type, so one type
    /// can advance independently of the others.
    pub version: &'static str,
    /// Short, stable title for the problem type.
    pub title: &'static str,
    /// Numeric status class.
    pub status: u16,
    /// Process exit code emitted alongside the error.
    pub exit_code: u8,
}

impl ProblemMeta {
    /// The stable, version-embedded problem-type URI for this metadata.
    ///
    /// Derived as `{ERROR_TYPE_BASE_URI}/{slug}/{version}`. The version is
    /// the stability commitment: the meaning of a given URI never changes; a
    /// breaking change to a problem type ships a new version (e.g. `/v2`)
    /// rather than redefining the existing one.
    ///
    /// # Returns
    ///
    /// The fully-qualified type URI for this metadata.
    #[must_use]
    pub fn type_uri(&self) -> String {
        format!("{ERROR_TYPE_BASE_URI}/{}/{}", self.slug, self.version)
    }

    /// Builds a [`ProblemDetails`] from this metadata, an owning crate name,
    /// and an occurrence-specific `detail` message.
    ///
    /// # Arguments
    ///
    /// * `crate_name` - The implementing crate's own name, e.g.
    ///   `env!("CARGO_PKG_NAME")` evaluated at the call site (this macro must
    ///   be invoked in the calling crate, not here, to expand correctly).
    /// * `detail` - This-occurrence explanation, typically the error's own
    ///   `Display` string so the human and machine renderings never drift.
    ///
    /// # Returns
    ///
    /// A [`ProblemDetails`] with `exit_code` pre-populated from this
    /// metadata; attach a `suggested_fix`/`code_action` with the `with_*`
    /// methods as needed.
    #[must_use]
    pub fn into_details(self, crate_name: &str, detail: impl Into<String>) -> ProblemDetails {
        ProblemDetails::new(
            self.type_uri(),
            self.title,
            self.status,
            detail,
            format!("urn:{crate_name}:{}", self.slug),
        )
        .with_exit_code(self.exit_code)
    }
}

/// Implemented by each crate's own error enum to map it to a
/// [`ProblemDetails`] envelope.
///
/// Keeps error enums scoped to each crate's own failure modes (this
/// workspace has no shared top-level error type) while sharing one envelope
/// shape across the workspace. Requires [`std::fmt::Display`] (already
/// derived by `thiserror::Error` on every implementing enum) so the default
/// [`ToProblem::render`] can reuse it for pretty output.
///
/// # Examples
///
/// ```rust
/// use mif_problem::{Applicability, CodeAction, ProblemDetails, ProblemMeta, SuggestedFix, ToProblem};
///
/// #[derive(Debug, thiserror::Error)]
/// enum ExampleError {
///     #[error("input was empty")]
///     Empty,
/// }
///
/// impl ToProblem for ExampleError {
///     fn to_problem(&self) -> ProblemDetails {
///         let meta = ProblemMeta {
///             slug: "empty-input",
///             version: "v1",
///             title: "Empty input",
///             status: 400,
///             exit_code: 2,
///         };
///         meta.into_details(env!("CARGO_PKG_NAME"), self.to_string())
///             .with_suggested_fix(SuggestedFix::new(
///                 "Supply a non-empty input.",
///                 Applicability::MaybeIncorrect,
///             ))
///             .with_code_action(CodeAction::new(
///                 "Provide a value",
///                 "quickfix",
///                 Applicability::MaybeIncorrect,
///             ))
///     }
/// }
///
/// let err = ExampleError::Empty;
/// assert_eq!(err.to_problem().status, 400);
/// assert_eq!(err.render(mif_problem::OutputFormat::Pretty), "Error: input was empty");
/// ```
pub trait ToProblem: std::fmt::Display {
    /// Maps `self` to a fully-populated [`ProblemDetails`] envelope.
    fn to_problem(&self) -> ProblemDetails;

    /// Renders `self` for the given [`OutputFormat`].
    ///
    /// Pretty rendering is `Error: {self}`, matching this workspace's
    /// existing `mif-cli`/`mif-mcp` error text. JSON rendering is the
    /// compact RFC 9457 envelope from [`ToProblem::to_problem`].
    ///
    /// # Arguments
    ///
    /// * `format` - The format to render.
    ///
    /// # Returns
    ///
    /// The rendered error string (without a trailing newline).
    fn render(&self, format: OutputFormat) -> String {
        match format {
            OutputFormat::Pretty => format!("Error: {self}"),
            OutputFormat::Json => self.to_problem().to_json(),
        }
    }
}

/// The rendering format for an error reported to a consumer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum OutputFormat {
    /// The human-readable `Error: {display}` line.
    Pretty,
    /// The RFC 9457 `application/problem+json` envelope.
    Json,
}

impl OutputFormat {
    /// Selects the output format for a consumer.
    ///
    /// JSON when `--format=json` is given explicitly, or when no format is
    /// given and the error stream is not a terminal. Pretty when
    /// `--format=pretty` is given, or when no format is given and the error
    /// stream is a terminal. An unrecognized explicit value falls back to
    /// the TTY heuristic.
    ///
    /// # Arguments
    ///
    /// * `explicit` - The value of an explicit `--format` flag, if any.
    /// * `is_terminal` - Whether the error stream is a TTY.
    ///
    /// # Returns
    ///
    /// The selected [`OutputFormat`].
    #[must_use]
    pub fn select(explicit: Option<&str>, is_terminal: bool) -> Self {
        match explicit {
            Some("json") => Self::Json,
            Some("pretty") => Self::Pretty,
            _ if is_terminal => Self::Pretty,
            _ => Self::Json,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        Applicability, CodeAction, OutputFormat, ProblemDetails, ProblemMeta, SuggestedFix,
        ToProblem, classify_io_error,
    };

    #[derive(Debug, thiserror::Error)]
    enum TestError {
        #[error("invalid input: {0}")]
        InvalidInput(String),
        #[error("operation failed")]
        OperationFailed,
    }

    impl TestError {
        const fn meta(&self) -> ProblemMeta {
            match self {
                Self::InvalidInput(_) => ProblemMeta {
                    slug: "invalid-input",
                    version: "v1",
                    title: "Invalid input",
                    status: 400,
                    exit_code: 2,
                },
                Self::OperationFailed => ProblemMeta {
                    slug: "operation-failed",
                    version: "v1",
                    title: "Operation failed",
                    status: 500,
                    exit_code: 1,
                },
            }
        }
    }

    impl ToProblem for TestError {
        fn to_problem(&self) -> ProblemDetails {
            self.meta()
                .into_details("mif-problem-tests", self.to_string())
        }
    }

    #[test]
    fn applicability_serializes_snake_case() {
        let json = serde_json::to_string(&Applicability::MachineApplicable).unwrap();
        assert_eq!(json, "\"machine_applicable\"");
        assert_eq!(Applicability::default(), Applicability::Unspecified);
    }

    #[test]
    fn builder_sets_every_extension() {
        let problem = ProblemDetails::new("t", "T", 429, "d", "urn:x")
            .with_retry_after(180)
            .with_suggested_fix(SuggestedFix::new("wait", Applicability::MachineApplicable))
            .with_code_action(CodeAction::new(
                "retry",
                "quickfix",
                Applicability::MachineApplicable,
            ))
            .with_exit_code(2);

        assert_eq!(problem.retry_after, Some(180));
        assert_eq!(problem.exit_code, Some(2));
        assert_eq!(problem.code_actions.len(), 1);
        assert_eq!(
            problem.suggested_fix.unwrap().applicability,
            Applicability::MachineApplicable
        );
    }

    #[test]
    fn distinct_variants_map_to_distinct_versioned_envelopes() {
        let invalid = TestError::InvalidInput("bad".to_string()).to_problem();
        let failed = TestError::OperationFailed.to_problem();

        assert_eq!(
            invalid.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/invalid-input/v1"
        );
        assert_eq!(invalid.status, 400);
        assert_eq!(invalid.detail, "invalid input: bad");
        assert_eq!(invalid.instance, "urn:mif-problem-tests:invalid-input");
        assert_eq!(invalid.retry_after, None);
        assert_eq!(invalid.exit_code, Some(2));

        assert_eq!(
            failed.problem_type,
            "https://modeled-information-format.github.io/mif-rs/references/errors/operation-failed/v1"
        );
        assert_eq!(failed.status, 500);
        assert_eq!(failed.exit_code, Some(1));
        assert_ne!(invalid.problem_type, failed.problem_type);
    }

    #[test]
    fn json_envelope_carries_all_required_members() {
        let json = TestError::OperationFailed.to_problem().to_json();
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();

        for member in ["type", "title", "status", "detail", "instance"] {
            assert!(value.get(member).is_some(), "missing {member}");
        }
        assert!(value.get("retry_after").is_some());
        assert!(value["retry_after"].is_null());
        assert_eq!(value["exit_code"], 1);
    }

    #[test]
    fn pretty_render_is_error_prefixed_display() {
        let err = TestError::OperationFailed;
        assert_eq!(err.render(OutputFormat::Pretty), "Error: operation failed");
    }

    #[test]
    fn json_render_matches_envelope_json() {
        let err = TestError::OperationFailed;
        assert_eq!(err.render(OutputFormat::Json), err.to_problem().to_json());
    }

    #[test]
    fn format_selection_honors_flag_then_tty() {
        assert_eq!(OutputFormat::select(Some("json"), true), OutputFormat::Json);
        assert_eq!(
            OutputFormat::select(Some("pretty"), false),
            OutputFormat::Pretty
        );
        assert_eq!(OutputFormat::select(None, true), OutputFormat::Pretty);
        assert_eq!(OutputFormat::select(None, false), OutputFormat::Json);
        assert_eq!(
            OutputFormat::select(Some("xml"), true),
            OutputFormat::Pretty
        );
    }

    #[test]
    fn envelope_round_trips_through_json() {
        let problem = TestError::OperationFailed.to_problem();
        let json = problem.to_json();
        let back: ProblemDetails = serde_json::from_str(&json).unwrap();
        assert_eq!(problem, back);
    }

    #[test]
    fn pretty_json_is_indented() {
        let pretty = TestError::OperationFailed.to_problem().to_json_pretty();
        assert!(pretty.contains('\n'));
        assert!(pretty.contains("  \"type\""));
    }

    #[test]
    fn classify_io_error_treats_not_found_as_a_likely_path_mistake() {
        let error = std::io::Error::from(std::io::ErrorKind::NotFound);
        let (status, fix, action) = classify_io_error(&error);
        assert_eq!(status, 404);
        assert_eq!(fix.applicability, Applicability::MaybeIncorrect);
        assert_eq!(action.applicability, Applicability::MaybeIncorrect);
    }

    #[test]
    fn classify_io_error_treats_permission_denied_as_a_likely_path_mistake() {
        let error = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        let (status, fix, action) = classify_io_error(&error);
        assert_eq!(status, 403);
        assert_eq!(fix.applicability, Applicability::MaybeIncorrect);
        assert_eq!(action.applicability, Applicability::MaybeIncorrect);
    }

    #[test]
    fn classify_io_error_treats_a_file_that_is_not_text_as_a_fault_of_the_file() {
        let file = std::env::temp_dir().join(format!("mif-problem-{}.md", std::process::id()));
        std::fs::write(&file, b"caf\xe9\n").unwrap();
        let error = std::fs::read_to_string(&file).unwrap_err();
        std::fs::remove_file(&file).unwrap();
        let (status, fix, action) = classify_io_error(&error);
        assert_eq!(status, 422);
        assert!(fix.description.contains("UTF-8"), "{}", fix.description);
        assert_eq!(action.applicability, Applicability::MaybeIncorrect);
    }

    #[test]
    fn classify_io_error_takes_a_folder_for_a_file_as_a_mistaken_path() {
        for kind in [
            std::io::ErrorKind::IsADirectory,
            std::io::ErrorKind::NotADirectory,
        ] {
            let (status, fix, _) = classify_io_error(&std::io::Error::from(kind));
            assert_eq!(status, 400);
            assert_eq!(fix.applicability, Applicability::MaybeIncorrect);
        }
    }

    #[test]
    fn classify_io_error_keeps_a_genuine_io_fault_at_500_and_does_not_imply_user_error() {
        let error = std::io::Error::from(std::io::ErrorKind::Other);
        let (status, fix, action) = classify_io_error(&error);
        assert_eq!(status, 500);
        assert_eq!(fix.applicability, Applicability::Unspecified);
        assert_eq!(action.applicability, Applicability::Unspecified);
    }

    /// Adds each `.rs` file beneath `dir` to `out`.
    fn collect_rs_files(
        dir: &std::path::Path,
        out: &mut Vec<std::path::PathBuf>,
    ) -> Result<(), String> {
        let entries = match std::fs::read_dir(dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(format!("failed to read dir {}: {e}", dir.display())),
        };
        for entry in entries {
            let path = entry
                .map_err(|e| format!("failed to read entry in {}: {e}", dir.display()))?
                .path();
            if path.is_dir() {
                collect_rs_files(&path, out)?;
                continue;
            }
            if path.extension().is_some_and(|ext| ext == "rs") {
                out.push(path);
            }
        }
        Ok(())
    }

    /// The root folder of the workspace.
    fn workspace_root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(std::path::Path::parent)
            .expect("mif-problem lives at <workspace_root>/crates/mif-problem")
            .to_path_buf()
    }

    /// Placeholder slugs on match arms whose real problem comes from an inner
    /// error's own `to_problem()`. They never reach `type_uri()` at runtime,
    /// so several crates may have them, and they have no page.
    const DELEGATED: &[&str] = &["delegated"];

    /// A slug that the code of a crate sets.
    #[derive(Debug)]
    struct SetSlug {
        slug: String,
        version: String,
        crate_name: String,
        file: std::path::PathBuf,
    }

    /// Whether `text` has the form of a slug.
    fn has_slug_form(text: &str) -> bool {
        text.starts_with(|c: char| c.is_ascii_lowercase())
            && text
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    }

    /// The length of what `code` starts with, when that is a comment to the end
    /// of the line or a character: a quote in either opens no string.
    fn comment_or_character(code: &str) -> Option<usize> {
        if code.starts_with("//") {
            return Some(code.find('\n').unwrap_or(code.len()));
        }
        let quoted = code.strip_prefix('\'')?;
        let first = quoted.chars().next()?;
        // What a backslash escapes may be a quote itself, so the end is after it.
        let from = if first == '\\' { 2 } else { first.len_utf8() };
        let end = from + quoted.get(from..)?.find('\'')?;
        // Otherwise it is a lifetime, and the quote found is another one's.
        (first == '\\' || end == from).then_some(end + 2)
    }

    /// The text of the string literal that `code` starts with, and what follows
    /// it. A raw one, `r#"..."#`, ends at a quote with as many hashes.
    fn string_literal(code: &str) -> Option<(&str, &str)> {
        if let Some(raw) = code.strip_prefix('r') {
            let hashes = raw.len() - raw.trim_start_matches('#').len();
            let text = raw[hashes..].strip_prefix('"')?;
            return text.split_once(&format!("\"{}", "#".repeat(hashes)));
        }
        let text = code.strip_prefix('"')?;
        let mut escaped = false;
        let end = text.find(|c: char| {
            let ends = c == '"' && !escaped;
            escaped = c == '\\' && !escaped;
            ends
        })?;
        Some((&text[..end], &text[end + 1..]))
    }

    /// The length of the string, the comment, or the character that `code`
    /// starts with, or else of its first character.
    fn piece(code: &str) -> usize {
        if let Some((_, after)) = string_literal(code) {
            return code.len() - after.len();
        }
        comment_or_character(code).unwrap_or_else(|| code.chars().next().map_or(0, char::len_utf8))
    }

    /// What `code` starts with, up to and with the first character for which
    /// `ends` says so, given how many brackets are open after it. Brackets in
    /// strings and comments do not count. `None` when there is no such place.
    fn up_to(code: &str, ends: impl Fn(char, usize) -> bool) -> Option<&str> {
        let mut open = 0_usize;
        let mut at = 0;
        while let Some(next) = code[at..].chars().next() {
            let length = piece(&code[at..]);
            at += length;
            if length > next.len_utf8() {
                continue;
            }
            match next {
                '(' | '[' | '{' => open += 1,
                ')' | ']' | '}' => open = open.checked_sub(1)?,
                _ => {},
            }
            if ends(next, open) {
                return Some(&code[..at]);
            }
        }
        None
    }

    /// The item that `code` starts with, after a `#[cfg(test)]`, with its other
    /// attributes. Fails when something else follows, such as an arm of a
    /// `match`: where that ends is not known, and a slug after it would be lost.
    fn test_item(code: &str) -> Result<&str, String> {
        const ITEMS: &[&str] = &[
            "async", "const", "enum", "extern", "fn", "impl", "mod", "pub", "static", "struct",
            "trait", "type", "unsafe", "use",
        ];
        let mut item = code.trim_start();
        while item.starts_with("#[") {
            let attribute = up_to(item, |c, open| c == ']' && open == 0);
            let attribute = attribute.ok_or("an attribute has no end")?;
            item = item[attribute.len()..].trim_start();
        }
        let word = item.split(|c: char| !c.is_ascii_lowercase()).next();
        let whole = word
            .filter(|word| ITEMS.contains(word))
            .and_then(|_| up_to(item, |c, open| matches!(c, ';' | '}') && open == 0))
            .ok_or_else(|| {
                let line = item.lines().next().unwrap_or_default();
                format!("no item follows #[cfg(test)], but: {line}")
            })?;
        Ok(&code[..code.len() - item.len() + whole.len()])
    }

    /// The code of a source file without its comment lines and without each
    /// item that is only there for tests.
    fn code_of(source: &str) -> Result<String, String> {
        let lines: Vec<&str> = source
            .lines()
            .filter(|line| !line.trim_start().starts_with("//"))
            .collect();
        let whole = lines.join("\n");
        let mut code = String::new();
        let mut rest = whole.as_str();
        while !rest.is_empty() {
            if let Some(after) = rest.strip_prefix("#[cfg(test)]") {
                rest = &after[test_item(after)?.len()..];
                continue;
            }
            let (passed, after) = rest.split_at(piece(rest));
            code.push_str(passed);
            rest = after;
        }
        Ok(code)
    }

    /// The signature of the first function in `code` that other files can call
    /// with a slug: everything before its body, on however many lines.
    fn shared_with_a_slug(code: &str) -> Option<&str> {
        code.match_indices("fn ").find_map(|(at, _)| {
            let line = code[..at].rfind('\n').map_or(0, |end| end + 1);
            if !code[line..at].trim_start().starts_with("pub") {
                return None;
            }
            let ends = |c, open| (c == '{' && open == 1) || (c == ';' && open == 0);
            let signature = up_to(&code[line..], ends).unwrap_or_else(|| &code[line..]);
            signature.contains("slug:").then_some(signature)
        })
    }

    /// Every string literal in `code`, each with what follows it.
    fn string_literals(code: &str) -> Vec<(&str, &str)> {
        let mut literals = Vec::new();
        let mut rest = code;
        while !rest.is_empty() {
            if let Some((text, after)) = string_literal(rest) {
                literals.push((text, after));
                rest = after;
                continue;
            }
            rest = &rest[piece(rest)..];
        }
        literals
    }

    /// The quoted value of `field: "..."` within a single `ProblemMeta { ... }`
    /// literal's body text.
    fn quoted_field(literal: &str, field: &str) -> Option<String> {
        let needle = format!("{field}: \"");
        let start = literal.find(&needle)? + needle.len();
        let rest = &literal[start..];
        let end = rest.find('"')?;
        Some(rest[..end].to_string())
    }

    /// Every slug that `source` can give a `ProblemMeta`, with its version.
    ///
    /// Most literals name their slug: `slug: "..."`. In the others the slug is
    /// a variable, which a `match` or an argument of a function sets somewhere
    /// else in the file. Such a file is read the other way round: each string
    /// in it that has the form of a slug counts as one. A string that is none
    /// then fails the test for its page, while a slug can not be overlooked.
    /// A string on which a method is called is not a slug, because a slug is
    /// used as it is.
    ///
    /// Fails when a function that takes a slug can be called from another
    /// file, because the slugs in those calls would not be seen, and when it is
    /// not known how much of the file is only there for tests.
    fn slugs_set_in(source: &str) -> Result<Vec<(String, String)>, String> {
        let code = code_of(source)?;
        let mut slugs = Vec::new();
        let mut variable: Option<String> = None;
        for (start, name) in code.match_indices("ProblemMeta {") {
            if code[..start].ends_with("-> ") {
                continue; // The body of a function that returns one.
            }
            // The fields are plain values, so the first brace ends the literal.
            let block = &code[start + name.len()..];
            let literal = &block[..block.find('}').unwrap_or(block.len())];
            let version = quoted_field(literal, "version")
                .ok_or_else(|| format!("the version is not a string: {literal}"))?;
            if let Some(slug) = quoted_field(literal, "slug") {
                slugs.push((slug, version));
            } else if variable
                .replace(version.clone())
                .is_some_and(|v| v != version)
            {
                return Err("variable slugs have more than one version".to_string());
            }
        }
        let Some(version) = variable else {
            return Ok(slugs);
        };
        if let Some(signature) = shared_with_a_slug(&code) {
            return Err(format!(
                "other files can call this with a slug: {signature}"
            ));
        }
        let named: Vec<String> = slugs.iter().map(|(slug, _)| slug.clone()).collect();
        for (text, after) in string_literals(&code) {
            let is_slug = has_slug_form(text) && !after.starts_with('.') && text != version;
            if is_slug && !named.iter().any(|slug| slug == text) {
                slugs.push((text.to_string(), version.clone()));
            }
        }
        Ok(slugs)
    }

    /// Every slug that a crate of the workspace sets, in the order found.
    fn slugs_of_the_workspace() -> Vec<SetSlug> {
        let mut slugs = Vec::new();
        for entry in std::fs::read_dir(workspace_root().join("crates"))
            .expect("workspace crates/ directory must exist")
        {
            let folder = entry.expect("failed to read a crate's entry").path();
            let crate_name = folder
                .file_name()
                .expect("a crate has a folder")
                .to_string_lossy()
                .into_owned();
            // This crate defines `ProblemMeta` and has no problem of its own.
            if crate_name == env!("CARGO_PKG_NAME") {
                continue;
            }
            let mut files = Vec::new();
            collect_rs_files(&folder.join("src"), &mut files).expect("crate src tree walk failed");
            for file in files {
                let source = std::fs::read_to_string(&file).expect("failed to read a source file");
                let set = slugs_set_in(&source).map_err(|reason| (file.clone(), reason));
                let set = set.expect("every slug of the file can be found");
                slugs.extend(set.into_iter().map(|(slug, version)| SetSlug {
                    slug,
                    version,
                    crate_name: crate_name.clone(),
                    file: file.clone(),
                }));
            }
        }
        slugs.retain(|set| !DELEGATED.contains(&set.slug.as_str()));
        slugs
    }

    #[test]
    fn a_quote_that_opens_no_string_hides_none() {
        let code = r##"
            let quote = '"'; f("one"); // it's "none"
            let (a, b) = ('\'', '\\'); g::<'a>("two", '\u{22}', 'é');
            let raw = r#"a "raw" text"#; h(r"three\", "fo\"ur"); fn i<'b>(b: &'b str) {}
            let r = r#type; j("five");
"##;
        let found: Vec<&str> = string_literals(code)
            .iter()
            .map(|(text, _)| *text)
            .collect();
        let expected = [
            "one",
            "two",
            "a \"raw\" text",
            "three\\",
            "fo\\\"ur",
            "five",
        ];
        assert_eq!(found, expected);
    }

    #[test]
    fn a_slug_is_found_however_it_is_set() {
        let named = r#"ProblemMeta { version: "v2", slug: "named", title: "T" }"#;
        let of = |source: &str| slugs_set_in(source).unwrap();
        let pair = |slug: &str, version: &str| (slug.to_string(), version.to_string());
        assert_eq!(of(named), [pair("named", "v2")]);

        let by_match = r#"
            // "in-a-comment"
            let (slug, title) = match self {
                Self::A => ("first", "A title"),
                Self::B => {
                    ("second", "Another \" title")
                },
                Self::C => ("third", "none".to_string()),
            };
            ProblemMeta { slug, version: "v1", title }
"#;
        let expected = [
            pair("first", "v1"),
            pair("second", "v1"),
            pair("third", "v1"),
        ];
        assert_eq!(of(by_match), expected);

        let by_argument = r#"
fn problem(slug: &'static str) -> ProblemMeta { ProblemMeta { slug, version: "v1" } }
fn one() -> ProblemMeta { problem("one") }
#[cfg(test)]
mod tests { const NONE: &str = "in-a-test"; }
"#;
        assert_eq!(of(by_argument), [pair("one", "v1")]);
        slugs_set_in(&by_argument.replacen("fn", "pub fn", 1)).unwrap_err();
    }

    #[test]
    fn a_function_that_takes_a_slug_is_found_on_several_lines() {
        let source = r#"
pub(crate) fn problem<F: Fn(&str) -> String>(
    detail: F,
    list: [u8; 2],
    slug: &'static str,
) -> ProblemMeta {
    ProblemMeta { slug, version: "v1" }
}
fn one() -> ProblemMeta { problem(String::from, [0, 1], "one") }
"#;
        let refusal = slugs_set_in(source).unwrap_err();
        assert!(refusal.contains("slug: &'static str"), "{refusal}");
        let private = source.replace("pub(crate) ", "");
        let expected = [("one".to_string(), "v1".to_string())];
        assert_eq!(slugs_set_in(&private).unwrap(), expected);
        // The slug of the next function is not one of this function.
        let other = private.replace("fn one()", "pub fn one()");
        assert_eq!(slugs_set_in(&other).unwrap(), expected);
    }

    #[test]
    fn only_the_item_after_cfg_test_is_left_out() {
        let source = r#"
#[cfg(test)]
use std::{fmt, io};
#[cfg(test)]
#[derive(Debug)]
pub struct Probe { name: [u8; 2] }
#[cfg(test)]
const NONE: &str = "in-a; test }";
    #[cfg(test)]
    pub fn none() -> &'static str { if true { "in-a-function" } else { "}" } }
fn problem(slug: &'static str) -> ProblemMeta { ProblemMeta { slug, version: "v1" } }
#[cfg(test)] mod tests { const NONE: &str = "in-a-module"; }
fn last() -> ProblemMeta { problem("after-the-tests") }
"#;
        let expected = [("after-the-tests".to_string(), "v1".to_string())];
        assert_eq!(slugs_set_in(source).unwrap(), expected);

        let arm = r#"
match self {
    #[cfg(test)]
    Self::Probe => ("in-a-test", "Title"),
    Self::A => ("lost", "Title"),
}
"#;
        let refusal = slugs_set_in(arm).unwrap_err();
        assert!(refusal.contains("Self::Probe"), "{refusal}");
    }

    /// `type_uri()` is `{ERROR_TYPE_BASE_URI}/{slug}/{version}` with no crate
    /// name in it, so a slug that two errors use would make them one and the
    /// same problem type.
    #[test]
    fn every_problem_meta_slug_is_workspace_unique() {
        let mut occurrences: std::collections::HashMap<String, Vec<String>> =
            std::collections::HashMap::new();
        for set in slugs_of_the_workspace() {
            let file = set.file.display().to_string();
            occurrences.entry(set.slug).or_default().push(file);
        }
        occurrences.retain(|_, files| files.len() > 1);
        assert!(
            occurrences.is_empty(),
            "duplicate ProblemMeta slug(s) collide into the same type_uri: {occurrences:#?}"
        );
    }

    /// The address of a problem type leads to its page only if
    /// `docs/references/errors/{slug}/{version}.md` is there. The page also has
    /// to name the crate that sets the slug: a page that names only another
    /// crate is that of another error, perhaps of an earlier release, whose
    /// address must not be used again.
    #[test]
    fn every_problem_meta_slug_has_a_doc_page() {
        let errors_dir = workspace_root().join("docs/references/errors");
        let mut wrong = Vec::new();
        for set in slugs_of_the_workspace() {
            let page = errors_dir
                .join(&set.slug)
                .join(format!("{}.md", set.version));
            let of = format!("{} of {}", set.slug, set.file.display());
            let Ok(text) = std::fs::read_to_string(&page) else {
                wrong.push(format!("{of}: there is no page {}", page.display()));
                continue;
            };
            let emitter = text.split("**Emitted by:**").nth(1).unwrap_or_default();
            let emitter = emitter.split("\n\n").next().unwrap_or_default();
            if !emitter.contains(&format!("`{}`", set.crate_name)) {
                wrong.push(format!("{of}: {} is of another error", page.display()));
            }
        }
        assert!(wrong.is_empty(), "problem types without a page: {wrong:#?}");
    }

    /// Every page is in the index of the pages, and the page of an error that
    /// no crate reports any more is marked as retired there. So a slug that
    /// comes back into use is found, even in the crate that had it.
    #[test]
    fn the_index_of_error_pages_says_which_are_retired() {
        let errors_dir = workspace_root().join("docs/references/errors");
        let index = std::fs::read_to_string(errors_dir.join("index.md"))
            .expect("the index of the error pages must exist");
        let mut listed = std::collections::BTreeMap::new();
        let mut retired_section = false;
        for line in index.lines() {
            if line.starts_with("## ") {
                retired_section = line.starts_with("## Retired");
            }
            if let Some((name, note)) = line.strip_prefix("- [").and_then(|l| l.split_once(']')) {
                let retired = retired_section || note.contains("(retired");
                let before = listed.insert(name.to_string(), retired);
                assert_eq!(before, None, "{name} is listed twice");
            }
        }
        let mut pages = std::collections::BTreeSet::new();
        for folder in std::fs::read_dir(&errors_dir).expect("the error pages must exist") {
            let folder = folder.expect("failed to read an entry").path();
            if !folder.is_dir() {
                continue;
            }
            let slug = folder.file_name().expect("a page has a folder");
            for page in std::fs::read_dir(&folder).expect("failed to read a folder of pages") {
                let page = page.expect("failed to read an entry").path();
                let version = page.file_stem().expect("a page has a name");
                pages.insert(format!(
                    "{}/{}",
                    slug.to_string_lossy(),
                    version.to_string_lossy()
                ));
            }
        }
        let in_index: std::collections::BTreeSet<String> = listed.keys().cloned().collect();
        assert_eq!(pages, in_index, "the pages, and those in index.md");

        let in_use: std::collections::BTreeSet<String> = slugs_of_the_workspace()
            .iter()
            .map(|set| format!("{}/{}", set.slug, set.version))
            .collect();
        let not_retired: std::collections::BTreeSet<String> = listed
            .into_iter()
            .filter_map(|(name, retired)| (!retired).then_some(name))
            .collect();
        assert_eq!(
            in_use, not_retired,
            "the problem types in use, and those that index.md does not call retired"
        );
    }
}
