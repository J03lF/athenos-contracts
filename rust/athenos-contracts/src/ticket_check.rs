//! Ticket check (intel layer R1, `artifacts/ticket-check/CONCEPT.md`):
//! while someone writes a ticket, local algorithms check it and explain
//! what they found. Quality rules, a secret scanner and the duplicate
//! radar ("Ähnliche Tickets"); no external service. Since Q020 the
//! quality score is a metascore over eight criteria, decided per criterion
//! by Athenos's local quality model where it is sure, else by the rules.
//!
//! - `POST /work/workspaces/:workspace_id/ticket-check` checks a draft
//!   (action `ticket.check`; computes, writes nothing).
//! - `POST /work/workspaces/:workspace_id/intel/decisions` records what
//!   the person did with a suggestion (ignore, apply, …) as signed tokens.
//! - `POST /work/workspaces/:workspace_id/intel/data/delete` deletes what
//!   the workspace learned (`workspace.settings.edit`).
//! - `POST /work/workspaces/:workspace_id/ticket-check/compare` compares a
//!   saved ticket before and after an edit (`ticket.check`; computes,
//!   writes nothing).
//! - `GET /work/workspaces/:workspace_id/projects/:project_id/quality-review`
//!   reviews a page of the project's open tickets (anyone who can read the
//!   project; computes, writes nothing, notifies nobody).
//! - `POST …/projects/:project_id/quality-review/runs` reviews a page and
//!   remembers it as part of a run (ids, versions, scores and criterion
//!   states; no ticket text); `GET …/quality-review/last` answers the
//!   project's last finished run with the trend against the one before.
//! - `POST …/projects/:project_id/quality-review/requests` posts the
//!   confirmed "Reporter um Ergänzung bitten" comments (`comment.create`,
//!   at most 20 at once).
//!
//! Since the assistance (`athenos-quality-assistance-v1`), a check also
//! carries the model package's writing assistance; see
//! [`WritingAssistance`].
//!
//! Since W3-E a check also carries triage suggestions ([`TriageSuggestion`]):
//! a type, a priority and an assignee, each only above its confidence
//! threshold, each with its reasons. They are suggestions: the server never
//! sets a field, the person accepts one with a click (workspace switch
//! `ticket_check_triage`).
//!
//! Since P10 (speed plan 2026-11-18) a check comes in two phases
//! ([`CheckPhase`]): `fast` without the model (secrets, triage, duplicates,
//! docs) within milliseconds, `model` the rating. A core with phases says
//! so in every answer ([`TicketCheckResponse::phases`]), and only then does
//! a client send [`TicketCheckRequest::phase`]. The same core takes
//! `check_secrets` on a create (`crate::work::CreateTicketRequest`) and
//! refuses a draft with a secret with `422` [`SECRETS_FOUND_CODE`]
//! ([`SecretsFoundDetails`]).
//!
//! Every route answers `403 ATH-FEAT-001` with [`FeatureDisabledDetails`]
//! when a switch is off (platform flag `module.ticket_check`, the
//! workspace's `ticket_check_*` settings, the user's `ticket_check_*`
//! preferences).
//!
//! The server sends no sentences: the web renders `ticket_check.rule.<id>.*`,
//! `ticket_check.reason.<code>` and `ticket_check.secret.<kind>` from the
//! closed enums below. Request bodies refuse unknown fields.

use serde::{Deserialize, Serialize};
use ts_rs::TS;
use utoipa::ToSchema;
use validator::Validate;

use crate::work::TicketPriority;

/// The platform flag of the whole function (`module.*`: on while no row
/// says otherwise).
pub const TICKET_CHECK_FLAG: &str = "module.ticket_check";

/// The most decisions one request records.
pub const MAX_DECISIONS: usize = 50;

// Keep wire names as token trees: utoipa must see the string literal in
// serde(rename), rather than an opaque forwarded literal fragment.
macro_rules! wire_enum {
    (
        $(#[$meta:meta])*
        $name:ident { $( $(#[$vmeta:meta])* $variant:ident = $wire:tt ),+ $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, ToSchema, TS)]
        #[ts(export_to = "intel/")]
        pub enum $name {
            $( $(#[$vmeta])* #[serde(rename = $wire)] $variant, )+
        }

        impl $name {
            /// Every value, in wire order.
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            /// The wire name, the same string serde writes.
            pub const fn as_str(self) -> &'static str {
                match self {
                    $( $name::$variant => $wire, )+
                }
            }

            /// The value with this wire name.
            pub fn parse(wire: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|v| v.as_str() == wire)
            }
        }
    };
}

wire_enum! {
    /// A part of the ticket check that can be switched off on its own.
    TicketCheckFeature {
        /// The whole function.
        All = "ticket_check",
        Duplicates = "duplicates",
        Quality = "quality",
        Secrets = "secrets",
    }
}

wire_enum! {
    /// Where a switch is off.
    SwitchLevel {
        Platform = "platform",
        Workspace = "workspace",
        User = "user",
    }
}

wire_enum! {
    /// The R1 quality rules (CONCEPT 2.3).
    QualityRule {
        TitleVague = "title.vague",
        TitleTooLong = "title.too_long",
        DescEmpty = "desc.empty",
        DescTemplateUnfilled = "desc.template_unfilled",
        BugStepsMissing = "bug.steps_missing",
        BugExpectedMissing = "bug.expected_missing",
        BugActualMissing = "bug.actual_missing",
        FeatureAcceptanceMissing = "feature.acceptance_missing",
        PriorityCriticalUnjustified = "priority.critical_unjustified",
        DuePast = "due.past",
    }
}

wire_enum! {
    /// How much a finding matters.
    HintSeverity {
        Info = "info",
        Warn = "warn",
        /// Must not be saved like this without a confirmation (secrets).
        Critical = "critical",
    }
}

wire_enum! {
    /// What the secret scanner looks for (CONCEPT 2.4).
    SecretKind {
        PrivateKey = "secret.private_key",
        CloudKey = "secret.cloud_key",
        VcsToken = "secret.vcs_token",
        ServiceToken = "secret.service_token",
        AthenosApiKey = "secret.athenos_api_key",
        AthenosInvite = "secret.athenos_invite",
        Jwt = "secret.jwt",
        AuthHeader = "secret.auth_header",
        UrlCredentials = "secret.url_credentials",
        PasswordAssignment = "secret.password_assignment",
        HighEntropy = "secret.high_entropy",
        Iban = "pii.iban",
        Card = "pii.card",
        TaxIdDe = "pii.tax_id_de",
        Email = "pii.email",
        Phone = "pii.phone",
    }
}

wire_enum! {
    /// One click that fixes a quality hint in the composer.
    FixAction {
        /// Append a "steps to reproduce" section.
        InsertSteps = "insert_steps",
        InsertExpected = "insert_expected",
        InsertActual = "insert_actual",
        InsertAcceptance = "insert_acceptance",
        /// Lower `critical` to `high`.
        LowerPriority = "lower_priority",
        ClearDueDate = "clear_due_date",
    }
}

wire_enum! {
    /// The field a finding is about.
    CheckField {
        Title = "title",
        Description = "description",
        Priority = "priority",
        DueDate = "due_date",
    }
}

wire_enum! {
    /// Why a duplicate candidate came up (CONCEPT 5.7).
    ReasonCode {
        TitleSimilar = "title_similar",
        TitleSpelling = "title_spelling",
        DescriptionOverlap = "description_overlap",
        Mentioned = "mentioned",
        SameProject = "same_project",
        SameType = "same_type",
        ExactError = "exact_error",
        SameComponent = "same_component",
        SameObservation = "same_observation",
        DifferentComponent = "different_component",
        DifferentSymptom = "different_symptom",
        Recent = "recent",
        Done = "done",
        Old = "old",
    }
}

wire_enum! {
    /// A reason's share of the score, in words.
    Strength {
        Strong = "strong",
        Medium = "medium",
        Weak = "weak",
    }
}

wire_enum! {
    /// The quality score as a band (CONCEPT 2.1).
    ScoreBand {
        /// ≥ 85
        Strong = "strong",
        /// 60–84
        Good = "good",
        /// 40–59
        Fair = "fair",
        /// < 40
        Thin = "thin",
    }
}

wire_enum! {
    /// What kind of suggestion a token or an abstention is about.
    SuggestionKind {
        Duplicate = "duplicate",
        Quality = "quality",
    }
}

wire_enum! {
    /// Why something was computed but not shown (CONCEPT 5.1). The UI does
    /// not show these; they count for the metrics.
    AbstainReason {
        /// Under the shown threshold or its lower confidence bound.
        BelowBound = "below_bound",
        /// The rule or kind runs in shadow mode.
        Shadow = "shadow",
        /// Over the attention budget (≤ 3 hints, ≤ 3 duplicates).
        Budget = "budget",
    }
}

wire_enum! {
    /// What the person did with a suggestion.
    Verdict {
        /// Applied the fix, or confirmed "same issue" / linked.
        Accepted = "accepted",
        /// "Not the same" for a duplicate.
        Rejected = "rejected",
        /// "Ignore" / "Passt so".
        Dismissed = "dismissed",
        /// Shown, saved without reacting.
        Ignored = "ignored",
        /// The hint went away because the text was fixed by hand.
        Fixed = "fixed",
    }
}

wire_enum! {
    /// One of the two phases of a check (P10 of the speed plan
    /// 2026-11-18): what needs no model answers within milliseconds, the
    /// rating waits for the model. A request names one in
    /// [`TicketCheckRequest::phase`]; without it the whole check answers
    /// at once, as before.
    ///
    /// Which [`TicketCheckResponse`] fields a phase fills:
    ///
    /// | field | `fast` | `model` |
    /// |---|---|---|
    /// | `secrets`, `triage`, `duplicates`, `docs` | filled | `[]` |
    /// | `quality` | the rules' report under "Nur Regeln", else `null` | filled |
    /// | `abstained` | of duplicates (and of quality under "Nur Regeln") | of quality |
    /// | `draft_hash`, `model`, `phases` | filled | filled |
    ///
    /// An empty list or a `null` of the other phase means "not this
    /// phase", never "none found": the client keeps each field from the
    /// phase that fills it. `draft_hash` follows the composer session
    /// (`draft_id`), not the phase, so both answers sign suggestions for
    /// the same draft.
    CheckPhase {
        /// Without inference: the secret scan, triage, duplicates and docs,
        /// and the rules' quality report under "Nur Regeln" (the
        /// workspace's `ticket_check_quality_engine = rules`, or the
        /// platform's model off). The save gate asks this phase.
        Fast = "fast",
        /// The rating alone: `quality` with the metascore, the assistance
        /// and the beta, as the whole check answers them. Skips the secret
        /// scan and the triage and duplicates SQL. Under "Nur Regeln" it is
        /// the same rules' report as `fast` gives.
        Model = "model",
    }
}

/// `POST /work/workspaces/:workspace_id/ticket-check`: a draft as the
/// composer has it. Nothing is stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Validate, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "intel/")]
pub struct TicketCheckRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub project_id: Option<String>,
    /// The ticket type's key (`bug`, `feature`, …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[validate(length(max = 64))]
    pub ticket_type: Option<String>,
    #[validate(length(max = 500))]
    pub title: String,
    /// Markdown, as the editor holds it.
    #[serde(default)]
    #[validate(length(max = 65536))]
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[schema(value_type = Option<String>)]
    pub priority: Option<TicketPriority>,
    /// `YYYY-MM-DD`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub due_date: Option<String>,
    /// The person's calendar day (`YYYY-MM-DD`, their time zone); within a
    /// day of the server's, else the server's is used.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub today: Option<String>,
    /// Checking an existing ticket: it is no duplicate of itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ticket_id: Option<String>,
    /// A stable id of this composer session (the client's UUID): the same
    /// suggestion within one session is one vote, however the text moves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[validate(length(max = 64))]
    pub draft_id: Option<String>,
    /// The language of the writing assistance's questions (`de` when
    /// absent). Everything else stays keyed for the web's own texts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub locale: Option<AssistLocale>,
    /// How many files the composer holds for this draft (pending uploads),
    /// for the quality model's evidence criterion ("Belege"). Absent:
    /// unknown. A check of a saved ticket (`ticket_id`) uses the ticket's
    /// stored attachments instead. Only the number travels; no file's
    /// contents are read anywhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[validate(range(max = 1000))]
    pub attachment_count: Option<u32>,
    /// One phase of the check ([`CheckPhase`]); absent: the whole check in
    /// one answer, as from every core before phases.
    ///
    /// Only behind the capability signal: sent only after an answer of the
    /// running server carried [`TicketCheckResponse::phases`]. An edge or a
    /// core before phases refuses the field (`400 ATH-VAL-002`: the body is
    /// `deny_unknown_fields`); the client then sends the same check again
    /// without it at once, and the save gate waits for that retry. The
    /// retry's answer decides what the `400` meant:
    /// - The retry succeeds: `phase` was refused. The client leaves `phase`
    ///   off for the rest of the page session, even when later answers
    ///   carry `phases` again, so no loop of `400`s starts. It also reports
    ///   a telemetry event of kind `error` with the code
    ///   `check_phase_refused`, which every edge takes.
    /// - The retry fails with `400` too: the draft itself was refused, not
    ///   `phase`. The signal stays on, and the next check sends `phase`
    ///   again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub phase: Option<CheckPhase>,
}

/// Versions behind an answer (CONCEPT 5.5): the same draft and versions
/// give the same answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct ModelInfo {
    pub version: u32,
    /// Rises when the workspace's learned state changes.
    pub revision: u32,
    pub pipeline_version: u16,
    /// RFC 3339, rounded down to the hour.
    pub as_of: String,
}

wire_enum! {
    /// Stable keys for the positive quality score ledger. The client
    /// translates these; no ticket text is stored in the explanation.
    QualityEvidenceCode {
        TitleContent = "title_content",
        TitleSpecificity = "title_specificity",
        TitleLength = "title_length",
        DescriptionSubstance = "description_substance",
        DescriptionStructure = "description_structure",
        BugSteps = "bug_steps",
        BugExpected = "bug_expected",
        BugActual = "bug_actual",
        BugEnvironment = "bug_environment",
        FeatureBenefit = "feature_benefit",
        FeatureAcceptance = "feature_acceptance",
        TaskOutcome = "task_outcome",
        SupportAffected = "support_affected",
        SupportAttempted = "support_attempted",
        ConcreteDetails = "concrete_details",
        PriorityUnjustified = "priority_unjustified",
        DuePast = "due_past",
    }
}

/// One scored dimension, including zero-point missing evidence. A small
/// contradiction has negative points and max_points = 0.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct QualityEvidence {
    pub code: QualityEvidenceCode,
    pub points: i16,
    pub max_points: u8,
}

wire_enum! {
    /// The eight criteria of the quality metascore, in the model policy's
    /// binding order (`quality_policy.json`, `quality-v1`). The web renders
    /// `ticket_check.criterion.<id>.{title,feedback}`; the German feedback
    /// is the policy's `feedback_de`.
    QualityCriterion {
        /// Weight 3, every type.
        TitleInformative = "title_informative",
        /// Weight 4, every type.
        DescriptionInformative = "description_informative",
        /// Weight 3, every type.
        GoalClear = "goal_clear",
        /// Weight 2, every type.
        ContextSufficient = "context_sufficient",
        /// Weight 3, bugs only.
        ReproductionSufficient = "reproduction_sufficient",
        /// Weight 3, bugs only.
        ExpectedActual = "expected_actual",
        /// Weight 3, features and tasks.
        CompletionCriteria = "completion_criteria",
        /// Weight 1, only where the ticket depends on supporting material.
        EvidenceSufficient = "evidence_sufficient",
    }
}

wire_enum! {
    /// A criterion's verdict in the metascore.
    CriterionState {
        Pass = "pass",
        Fail = "fail",
        /// Neither the model (confidence < 0.7) nor a rule is sure: left
        /// out of the denominator and shown as "unsicher".
        Uncertain = "uncertain",
    }
}

wire_enum! {
    /// Who decided a criterion.
    CriterionSource {
        /// Athenos's quality model, at a confidence of at least 0.7.
        Model = "model",
        /// The rule logic (the R1 evidence ledger).
        Rule = "rule",
        /// A formal rule: an empty title or description always fails.
        Formal = "formal",
    }
}

/// One applicable criterion of the metascore. Criteria that do not apply
/// to the ticket's type (or, for evidence, are not needed) are not listed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct CriterionResult {
    pub criterion: QualityCriterion,
    pub state: CriterionState,
    /// `None` while `uncertain`.
    pub source: Option<CriterionSource>,
    /// The policy weight.
    pub weight: u8,
    /// `weight` on pass, else 0.
    pub points: u8,
    /// The model's calibrated confidence in its top class, when the model
    /// ran (also when it was not sure and a rule decided).
    pub confidence: Option<f32>,
}

/// The quality metascore over the eight criteria (Q020): 100 × earned /
/// decided weights. Deviation from the model package: uncertain criteria
/// leave the denominator and are counted in `uncertain`, so there is a
/// score as long as one criterion is decided.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct MetaScore {
    /// 0–100, rounded half up; `None` when no criterion is decided.
    pub score: Option<u8>,
    pub band: Option<ScoreBand>,
    /// Weights of passed criteria.
    pub earned_weight: u8,
    /// Weights of decided (passed or failed) criteria: the denominator.
    pub assessed_weight: u8,
    /// Weights of every applicable criterion, decided or not.
    pub possible_weight: u8,
    /// How many applicable criteria are uncertain.
    pub uncertain: u8,
    /// Applicable criteria in policy order.
    pub criteria: Vec<CriterionResult>,
    /// Who could decide: `rules`, or `rules_model` when the model ran.
    pub engine: crate::athenos_ai::AiQualityEngine,
    /// The model version that ran (`0.2.0-beta1`), else `None`.
    pub model_version: Option<String>,
    /// The model read only the first 256 tokens of the draft.
    pub input_truncated: bool,
}

/// One quality hint. Its text is `ticket_check.rule.<rule>.{title,why,fix}`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct QualityHint {
    pub rule: QualityRule,
    pub severity: HintSeverity,
    pub field: CheckField,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub fix: Option<FixAction>,
    /// For `intel/decisions`.
    pub token: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct QualityReport {
    /// Positive evidence on a 0–100 scale; empty drafts have a floor of 10.
    pub score: u8,
    pub band: ScoreBand,
    /// Complete point ledger, independent of which hints are shown.
    #[serde(default)]
    #[schema(required = true)]
    pub evidence: Vec<QualityEvidence>,
    /// Shown hints, most important first (≤ 3).
    pub hints: Vec<QualityHint>,
    /// The metascore over the eight criteria; the web shows it instead of
    /// `score` when present. `None` from cores before Q020.
    #[serde(default)]
    pub metascore: Option<MetaScore>,
    /// The writing assistance of the model package (`assistance.py`):
    /// the model's confident failures as questions, ordered by weight.
    /// `None` without it; [`Self::assistance_unavailable`] says why.
    /// Absent from cores before the assistance.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub assistance: Option<WritingAssistance>,
    /// Why there is no assistance (`None` when there is one, and from
    /// cores before the assistance); `no_model` for a model that is still
    /// starting ([`AssistanceUnavailable`]).
    #[serde(default)]
    #[ts(optional = nullable)]
    pub assistance_unavailable: Option<AssistanceUnavailable>,
    /// [`Self::assistance_unavailable`], exact (K4): the same value, but
    /// `model_starting` for a model that is still starting. `None` when
    /// there is assistance, and from cores without it (v0.13.0-12 and
    /// older: then read `assistance_unavailable`).
    #[serde(default)]
    #[ts(optional = nullable)]
    pub assistance_unavailable_reason: Option<AssistanceUnavailable>,
    /// "Athenos AI Ticketqualität (Beta)": the beta's evaluation, when the
    /// active model carries [`BETA_FEEDBACK_CONTRACT`] (through the same
    /// gates as the assistance); `None` otherwise and from older cores.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub beta: Option<BetaQuality>,
    /// The beta's writing checklist of the same evaluation.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub beta_checklist: Option<BetaWritingChecklist>,
}

/// A secret in the draft. Never the value: a masked preview and a
/// fingerprint that is neither stored nor logged.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct SecretFinding {
    pub kind: SecretKind,
    pub severity: HintSeverity,
    pub field: CheckField,
    /// UTF-16 offsets in the field's text, `[start, end)`.
    pub start: u32,
    pub end: u32,
    /// `AKIA…YZ`; `••••` for short values.
    pub preview: String,
    /// First 16 hex digits of SHA-256 over kind and value: tells two
    /// findings apart without saying what they are.
    pub fingerprint: String,
}

/// One weighted reason ("Warum?", CONCEPT 5.7).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct Reason {
    pub code: ReasonCode,
    /// Logit contribution, rounded to 0.1.
    pub weight: f32,
    pub strength: Strength,
    /// Words of the person's own draft that matched.
    pub terms: Vec<String>,
}

/// A ticket that may be the same issue ("Ähnliche Tickets").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct DuplicateCandidate {
    pub ticket_id: String,
    /// `WEB-12`.
    pub key: String,
    pub title: String,
    /// A status key (W4-F).
    pub status: String,
    /// Finished (shown, but marked): its status is a `done` one.
    pub done: bool,
    /// Calibrated probability that it is the same issue, 0–1.
    pub score: f32,
    /// Strongest first, at least one.
    pub reasons: Vec<Reason>,
    pub token: String,
}

/// A doc of the workspace about the same topic ("Passende Docs").
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct RelatedDoc {
    pub doc_id: String,
    pub slug: String,
    /// Masked like every search result.
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct Abstention {
    pub kind: SuggestionKind,
    pub reason: AbstainReason,
    pub count: u32,
}

wire_enum! {
    /// A field Athenos AI suggests a value for (triage).
    TriageField {
        /// The ticket type's key (`bug`, `feature`, a workspace's own key).
        TicketType = "ticket_type",
        /// `low` | `medium` | `high` | `critical`.
        Priority = "priority",
        /// A user id, assignable at the draft's place.
        Assignee = "assignee",
    }
}

wire_enum! {
    /// Why a triage value is suggested.
    TriageReasonCode {
        /// Similar tickets have this value (`tickets`: "ähnlich wie WEB-12").
        SimilarTickets = "similar_tickets",
        /// Words of the draft that point to this type (`terms`).
        Keywords = "keywords",
        /// Words that signal urgency: outage, data loss, security, a
        /// crash (`terms`).
        SignalWords = "signal_words",
        /// The person handled similar tickets of this project recently
        /// (`tickets`).
        RecentWork = "recent_work",
    }
}

/// A ticket a triage reason points to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct TriageTicketRef {
    pub ticket_id: String,
    /// `WEB-12`.
    pub key: String,
}

/// One reason of a triage suggestion. The web renders
/// `ticket_check.triage.reason.<code>` with the terms or keys.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct TriageReason {
    pub code: TriageReasonCode,
    /// Words of the person's own draft that matched (at most three).
    #[serde(default)]
    #[schema(required = true)]
    pub terms: Vec<String>,
    /// The tickets behind the reason, most similar first (at most three).
    #[serde(default)]
    #[schema(required = true)]
    pub tickets: Vec<TriageTicketRef>,
}

/// A suggested value for one field ("Vorschlag: Bug · ähnlich wie
/// WEB-12, WEB-40"). Never applied by the server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct TriageSuggestion {
    pub field: TriageField,
    /// The value in the field's own wire form (type key, priority, user id).
    pub value: String,
    /// How sure, 0–1. Shown only above the field's threshold.
    pub confidence: f32,
    /// Strongest first, at least one.
    pub reasons: Vec<TriageReason>,
}

/// The answer to a check. For a request with a [`CheckPhase`], each field
/// says which phase fills it (see [`CheckPhase`]); without one, every field
/// is filled as before.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct TicketCheckResponse {
    /// Identifies the draft's text (not reversible), for decisions. Both
    /// phases.
    pub draft_hash: String,
    /// Both phases.
    pub model: ModelInfo,
    /// `null` when quality is switched off. Phase `model`; phase `fast`
    /// only under "Nur Regeln" (the rules' report), else `null` there.
    pub quality: Option<QualityReport>,
    /// Phase `fast`; `[]` in phase `model`.
    pub secrets: Vec<SecretFinding>,
    /// Phase `fast`; `[]` in phase `model`.
    pub duplicates: Vec<DuplicateCandidate>,
    /// Related docs, at most two; empty when duplicates are switched off.
    /// Phase `fast`; `[]` in phase `model`.
    pub docs: Vec<RelatedDoc>,
    /// The abstentions of the parts this answer computed: of duplicates in
    /// phase `fast` (and of quality there under "Nur Regeln"), of quality
    /// in phase `model`.
    pub abstained: Vec<Abstention>,
    /// Triage suggestions, at most one per field, in field order. Empty
    /// when the workspace switched them off, the caller may not set the
    /// fields here, or nothing is sure enough. Absent from cores before
    /// triage. Phase `fast`; `[]` in phase `model`.
    #[serde(default)]
    #[schema(required = true)]
    pub triage: Vec<TriageSuggestion>,
    /// The phases this core answers, `["fast", "model"]`: the capability
    /// signal for [`TicketCheckRequest::phase`] and
    /// [`crate::work::CreateTicketRequest::check_secrets`] (P10). Set by a
    /// core with phases on every answer, with or without a phase in the
    /// request; absent from older cores. The client takes it only from
    /// answers of the running server and keeps it in memory for the page
    /// session (never in storage, never past a reload or a new sign-in), so
    /// the first check of a session goes out without `phase`. Once an edge
    /// or a core refused `phase`, the client keeps it off for that session
    /// although answers carry this field (see [`TicketCheckRequest::phase`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub phases: Option<Vec<CheckPhase>>,
}

impl TicketCheckResponse {
    /// Whether the answering core takes `phase` (and `check_secrets`).
    pub fn has_phases(&self) -> bool {
        self.phases
            .as_deref()
            .is_some_and(|phases| phases.contains(&CheckPhase::Fast))
    }
}

/// One decision on a suggestion the server signed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Validate, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "intel/")]
pub struct DecisionInput {
    #[validate(length(min = 1, max = 2048))]
    pub token: String,
    pub verdict: Verdict,
    /// The ticket the draft became, once saved.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub ticket_id: Option<String>,
}

/// `POST /work/workspaces/:workspace_id/intel/decisions`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Validate, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "intel/")]
pub struct RecordDecisionsRequest {
    #[validate(length(min = 1, max = 50), nested)]
    pub decisions: Vec<DecisionInput>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct RecordDecisionsResponse {
    /// Decisions stored (a repeated vote replaces the earlier one).
    pub recorded: u32,
    /// Tokens refused: forged, expired or for another workspace.
    pub refused: u32,
}

/// `POST /work/workspaces/:workspace_id/intel/data/delete`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct DeleteIntelDataResponse {
    /// Rows removed over every `athenos_intel_*` table.
    pub deleted: u32,
}

/// `details` of `403 ATH-FEAT-001`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct FeatureDisabledDetails {
    pub feature: TicketCheckFeature,
    pub level: SwitchLevel,
}

/// The `422` of a create with `check_secrets: true` whose title or
/// description holds a secret (P10, the server's backstop behind the save
/// gate): nothing was created. A code of the core's `ATH-<AREA>-<NNN>`
/// form, so that every edge passes it on with its details (an edge passes
/// only such codes; anything else becomes its own `ATH-API-VAL-001`).
pub const SECRETS_FOUND_CODE: &str = "ATH-SECRET-001";

/// `details.reason` of [`SECRETS_FOUND_CODE`].
pub const SECRETS_FOUND_REASON: &str = "secrets_found";

/// `details` of `422` [`SECRETS_FOUND_CODE`]: what the secret scan found,
/// as a check answers it (masked previews and fingerprints, never a value).
/// The client asks the person as before a save ("Geheimnis-Frage") and, if
/// they save anyway, sends the create again without `check_secrets`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct SecretsFoundDetails {
    /// Always [`SECRETS_FOUND_REASON`].
    #[ts(type = "\"secrets_found\"")]
    pub reason: String,
    /// At least one, in text order.
    pub secrets: Vec<SecretFinding>,
}

impl SecretsFoundDetails {
    pub fn new(secrets: Vec<SecretFinding>) -> Self {
        Self {
            reason: SECRETS_FOUND_REASON.to_string(),
            secrets,
        }
    }
}

// ---------------------------------------------------------------------
// Writing assistance (the model package's `quality/assistance.py`,
// contract `athenos-quality-assistance-v1`): fixed derivations of the eight
// criteria, no generated text. The questions, sections and notice are the
// package's own texts in German or English, sent as they are (the one
// place where the core sends sentences: they belong to the model package
// and its goldens, not to the web).
// ---------------------------------------------------------------------

/// The only assistance contract this adapter speaks.
pub const ASSISTANCE_CONTRACT: &str = "athenos-quality-assistance-v1";
/// Tickets one backlog review request evaluates at most.
pub const MAX_REVIEW_PAGE: u32 = 50;
/// Tickets one backlog review run covers at most; the web pages on.
pub const MAX_REVIEW_RUN: u32 = 200;

wire_enum! {
    /// The language of the assistance's texts.
    AssistLocale {
        De = "de",
        En = "en",
    }
}

wire_enum! {
    /// What the assistance found for one ticket.
    AssistanceState {
        /// At least one confident failure: there are questions.
        NeedsDetails = "needs_details",
        /// No confident failure, but some criteria are uncertain.
        Uncertain = "uncertain",
        /// The text exceeds the evaluation window: no score, no list.
        Partial = "partial",
        /// "Keine Mängel erkannt": no defect found, which is no approval.
        NoFlags = "no_flags",
    }
}

wire_enum! {
    /// How much of the text the evaluation read.
    AssistanceScope {
        Complete = "complete",
        Partial = "partial",
    }
}

wire_enum! {
    /// A criterion's state in the model's own evaluation (the package's
    /// `scoring.score`, before Athenos combines it with the rules).
    ModelCriterionState {
        Pass = "pass",
        Fail = "fail",
        Uncertain = "uncertain",
        NotApplicable = "not_applicable",
    }
}

wire_enum! {
    /// Why two evaluations are not compared (`reason`), or why their
    /// scores are not (`score_delta_unavailable_reason`, which adds the
    /// last two).
    ComparisonReason {
        /// Model, model version, contract or policy differ.
        EvaluationVersionChanged = "evaluation_version_changed",
        TicketIdentityChanged = "ticket_identity_changed",
        TicketTypeChanged = "ticket_type_changed",
        /// Either text exceeds the evaluation window.
        PartialInput = "partial_input",
        /// A score is unknown because a criterion is uncertain.
        UncertainScore = "uncertain_score",
        /// Applicability or weights differ: another denominator.
        DifferentApplicabilityOrWeights = "different_applicability_or_weights",
    }
}

wire_enum! {
    /// Why a check or a review has no model assistance.
    ///
    /// Two fields carry it (K4, from the core after v0.13.0-12): the old one
    /// (`QualityReport::assistance_unavailable`, `unavailable` of
    /// [`CompareEditsResponse`] and [`BacklogReviewPage`]) and the exact one
    /// beside it (`…_reason`). They differ only for a model that is still
    /// starting: `no_model` in the old field, which webs that read only it
    /// (v0.13.0-19 and the wave-1 release) draw as "Athenos AI startet …"
    /// (any value they do not know reads "bewertet gerade nicht"), and
    /// [`Self::ModelStarting`] in the exact one. Read the exact field first;
    /// a core of v0.13.0-12 or older sends only the old one.
    AssistanceUnavailable {
        /// The workspace chose "Nur Regeln", or the platform's model is off.
        RulesOnly = "rules_only",
        /// The old field's value for a model that is still starting (the
        /// exact field says [`Self::ModelStarting`]). From cores of
        /// v0.13.0-12 and older: no model is active (not installed, being
        /// checked, a failed activation), all alike.
        NoModel = "no_model",
        /// The active model has no `athenos-quality-assistance-v1`.
        ModelWithoutAssistance = "model_without_assistance",
        /// The ticket's type is none of the model's four.
        TypeNotSupported = "type_not_supported",
        /// The inference failed or timed out; or no model answers and none
        /// is coming up (its activation failed, the chosen version is not
        /// installed, no models directory).
        Failed = "failed",
        /// The exact field only (additive, K4): Athenos AI rates here and
        /// its model is still coming up (the check after a start, or an
        /// admin's switch to another version, about 4 minutes); the old
        /// field says `no_model` meanwhile.
        ModelStarting = "model_starting",
    }
}

wire_enum! {
    /// Who evaluated a backlog review row.
    ReviewEngine {
        /// The model and its assistance contract.
        Assistance = "assistance",
        /// The rule logic alone (the workspace chose "Nur Regeln", no
        /// model with assistance is active, or the type is not one of the
        /// model's four).
        Rules = "rules",
    }
}

/// One question or request for a criterion.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct AssistImprovement {
    pub criterion_id: QualityCriterion,
    /// The part of the ticket it is about ("Ist und Soll").
    pub section: String,
    /// The concrete question or request.
    pub prompt: String,
    /// The policy weight; the list is ordered by it.
    pub weight: u8,
    /// The model's calibrated confidence in the failure; `None` for a
    /// rule-based backlog row.
    pub confidence: Option<f64>,
}

/// `writing_assistance` for one draft, field for field as the package
/// answers it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct WritingAssistance {
    /// `athenos-quality-assistance-v1`.
    pub contract_version: String,
    /// SHA-256 (hex) of the UTF-8 model input text after NFC and secret
    /// masking, before tokenisation. Binds the answer to the text it is
    /// about; no security feature.
    pub input_fingerprint: String,
    pub model_version: String,
    pub locale: AssistLocale,
    pub state: AssistanceState,
    pub scope: AssistanceScope,
    /// The package's score (two decimals): `None` when partial or when a
    /// criterion is uncertain.
    pub displayed_score: Option<f64>,
    /// Lowest and highest possible score; `None` when partial.
    pub displayed_score_range: Option<[Option<f64>; 2]>,
    /// Confident failures, heaviest first; empty when partial.
    pub improvements: Vec<AssistImprovement>,
    /// Criteria the model is not sure about, in policy order.
    pub uncertain_criteria: Vec<QualityCriterion>,
    /// Why there is no score and no list (`partial` only).
    pub notice: Option<String>,
}

/// One side of an edit: what the model reads of the ticket.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Validate, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "intel/")]
pub struct EditSide {
    /// The ticket type's key.
    #[validate(length(max = 64))]
    pub ticket_type: String,
    #[validate(length(max = 500))]
    pub title: String,
    #[serde(default)]
    #[validate(length(max = 65536))]
    pub description: String,
}

/// `POST /work/workspaces/:workspace_id/ticket-check/compare`: a saved
/// ticket before and after an edit (the web keeps the version it had
/// loaded). Computes, stores nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Validate, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "intel/")]
pub struct CompareEditsRequest {
    #[validate(length(min = 1, max = 64))]
    pub ticket_id: String,
    #[validate(nested)]
    pub before: EditSide,
    #[validate(nested)]
    pub after: EditSide,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub locale: Option<AssistLocale>,
}

/// A criterion whose state changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct CriterionChange {
    pub criterion_id: QualityCriterion,
    pub before: ModelCriterionState,
    pub after: ModelCriterionState,
}

/// `compare_edits`, field for field as the package answers it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct EditComparison {
    pub contract_version: String,
    /// `false`: model, policy, type or ticket changed, or a text is
    /// partial; then every list is empty.
    pub comparable: bool,
    pub reason: Option<ComparisonReason>,
    pub before_fingerprint: String,
    pub after_fingerprint: String,
    /// fail → pass only.
    pub resolved_criteria: Vec<QualityCriterion>,
    /// Newly failed (from pass, uncertain or not applicable).
    pub new_flags: Vec<QualityCriterion>,
    /// Now not applicable; not counted as resolved.
    pub no_longer_applicable: Vec<QualityCriterion>,
    pub changed_criteria: Vec<CriterionChange>,
    /// After minus before, two decimals; `None` unless both scores are
    /// certain with the same applicability and weights.
    pub score_delta: Option<f64>,
    pub score_delta_unavailable_reason: Option<ComparisonReason>,
    pub before: WritingAssistance,
    pub after: WritingAssistance,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct CompareEditsResponse {
    /// `None` when there is no model assistance; `unavailable` says why.
    pub comparison: Option<EditComparison>,
    /// `no_model` for a model that is still starting ([`AssistanceUnavailable`]).
    pub unavailable: Option<AssistanceUnavailable>,
    /// [`Self::unavailable`], exact (K4): `model_starting` for a model that
    /// is still starting. `None` from cores of v0.13.0-12 and older (then
    /// read `unavailable`).
    #[serde(default)]
    #[ts(optional = nullable)]
    pub unavailable_reason: Option<AssistanceUnavailable>,
    /// The beta's comparison of the same two drafts ([`BetaEditComparison`]),
    /// when the active model carries [`BETA_FEEDBACK_CONTRACT`]; `None`
    /// otherwise and from cores before the beta.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub beta: Option<BetaEditComparison>,
}

// ---------------------------------------------------------------------
// Ticket quality beta (athenos-quality-beta-feedback-v1|v2): "Athenos AI
// Ticketqualität (Beta)", the model packages 0.8.3-local-beta1 (v1) and
// 0.8.4-local-beta1 (v2). The unchanged 0.8.1 graphs, then a deterministic
// overlay (title scope guard, formal description failure, open
// implementation choices, unread attachments, missing visual detail, an
// explicitly unknown expected behaviour (v2), open approval or scope
// choices) and one tip per failed or open criterion. v2 adds at most two
// optional clarifying questions ("Athenos fragt nach",
// [`ClarifyingQuestion`]) drawn from those failed or open criteria; they
// change no score and need no further model call. The field names are the
// package's own (`quality/beta_adapter.py`, `quality/beta_questions.py`,
// `quality/beta_assistance.py`); serde of these types gives exactly the v2
// JSON (without `latency_ms`), and a v1 answer or stored row reads with
// no questions. The tips and questions are the package's German or English
// sentences, sent as they are, like the writing assistance's. A local,
// supervised beta: `release_ready` is false, a score never rejects a
// ticket, `review` is an open question, never a certain error, and a
// question never blocks submitting.
// ---------------------------------------------------------------------

/// The beta's outer result contract ([`BetaQuality`]) of the current
/// package (0.8.4-local-beta1): with clarifying questions.
pub const BETA_FEEDBACK_CONTRACT: &str = "athenos-quality-beta-feedback-v2";
/// The outer result contract of 0.8.3-local-beta1, still read (a
/// rollback to that package): no clarifying questions.
pub const BETA_FEEDBACK_CONTRACT_V1: &str = "athenos-quality-beta-feedback-v1";
/// Every outer result contract a core reads, newest first.
pub const BETA_FEEDBACK_CONTRACTS: &[&str] = &[BETA_FEEDBACK_CONTRACT, BETA_FEEDBACK_CONTRACT_V1];
/// The beta's writing checklist and edit comparison
/// ([`BetaWritingChecklist`], [`BetaEditComparison`]) of the current
/// package: the checklist carries the clarifying questions.
pub const BETA_ASSISTANCE_CONTRACT: &str = "athenos-quality-beta-assistance-v2";
/// The checklist contract of 0.8.3-local-beta1, still read.
pub const BETA_ASSISTANCE_CONTRACT_V1: &str = "athenos-quality-beta-assistance-v1";
/// Every checklist contract a core reads, newest first.
pub const BETA_ASSISTANCE_CONTRACTS: &[&str] =
    &[BETA_ASSISTANCE_CONTRACT, BETA_ASSISTANCE_CONTRACT_V1];
/// [`BetaQuality::question_policy_version`] of a v2 result: how the
/// clarifying questions are chosen (`quality/beta_questions.py`).
pub const BETA_QUESTION_POLICY: &str = "athenos-clarifying-questions-v1";
/// At most this many clarifying questions per evaluation.
pub const BETA_MAX_CLARIFYING_QUESTIONS: usize = 2;
/// [`BetaCriterion::decision_source`] when no overlay rule decided: the
/// 0.8.1 graphs' verdict.
pub const BETA_MODEL_DECISION: &str = "onnx_0.8.1";

wire_enum! {
    /// A criterion's state in the beta's outer contract.
    BetaCriterionState {
        Pass = "pass",
        Fail = "fail",
        /// The model is not sure, or an overlay rule found an open
        /// question: shown as a question, never as a certain error.
        Review = "review",
        NotApplicable = "not_applicable",
    }
}

wire_enum! {
    /// What the beta's writing checklist found.
    BetaChecklistState {
        /// At least one criterion fails: there are improvements.
        NeedsDetails = "needs_details",
        /// No failure, but open questions.
        Review = "review",
        /// Nothing flagged, which is no approval.
        NoFlags = "no_flags",
        /// The text was truncated: no reliable rating, no lists.
        Partial = "partial",
    }
}

wire_enum! {
    /// Why the beta does not compare two evaluations.
    BetaComparisonReason {
        /// Package version or policy differ.
        EvaluationVersionChanged = "evaluation_version_changed",
        TicketIdentityChanged = "ticket_identity_changed",
        TicketTypeChanged = "ticket_type_changed",
        /// Either text was truncated.
        PartialInput = "partial_input",
    }
}

wire_enum! {
    /// The criterion state a clarifying question comes from: only failed
    /// or open criteria ask.
    ClarifyingQuestionState {
        Fail = "fail",
        /// An open question, never a certain error.
        Review = "review",
    }
}

wire_enum! {
    /// The visible ticket field a clarifying question is answered in: the
    /// web focuses it, the answer is the ticket's own text.
    ClarifyingQuestionTarget {
        /// The question is about `title_informative`.
        Title = "title",
        /// Every other criterion.
        Description = "description",
    }
}

wire_enum! {
    /// What decided the criterion a clarifying question comes from.
    ClarifyingQuestionOrigin {
        /// An overlay rule ([`BetaCriterion::decision_source`] is not
        /// [`BETA_MODEL_DECISION`]).
        FormalRule = "formal_rule",
        /// The 0.8.1 graphs' verdict.
        ModelVerdict = "model_verdict",
    }
}

/// One criterion of [`BetaQuality`], field for field as the package
/// answers it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct BetaCriterion {
    pub id: QualityCriterion,
    pub state: BetaCriterionState,
    /// The policy weight (also for `not_applicable`).
    pub weight: u8,
    /// The 0.8.1 graphs' calibrated confidence; `None` when an overlay
    /// rule decided.
    pub confidence: Option<f64>,
    /// [`BETA_MODEL_DECISION`], or the overlay rule that decided:
    /// `generic_two_word_test`, `generic_short_improvement`,
    /// `topic_only_short_title`, `formal_description_failure`,
    /// `explicit_implementation_choice_open`, `decisive_attachment_unread`,
    /// `visual_manifestation_explicitly_missing`,
    /// `expected_behavior_explicitly_missing` (v2: a bug whose expected
    /// behaviour is explicitly unknown, `expected_actual` pass → review),
    /// `essential_choice_not_specified`, `approved_standard_defines_outcome`.
    pub decision_source: String,
    /// `pass`: the weight, `fail`: 0, otherwise `None` (not assessed).
    pub points_earned: Option<u8>,
    /// `None` for `not_applicable`, else the weight.
    pub points_possible: Option<u8>,
    /// `PASS`, `NOT_APPLICABLE`, or what the tip is about
    /// (`TITLE_DATABASE_ROW_TEST_SCOPE`, `CONTEXT_STAGE_UNRESOLVED`, …).
    pub reason_code: String,
    /// The tip's theme (`title_specificity`, …); `None` without a tip.
    pub tip_theme: Option<String>,
    /// The package's German or English question; `None` for `pass` and
    /// `not_applicable`.
    pub tip: Option<String>,
}

/// One optional clarifying question of [`BetaQuality`] (v2, policy
/// [`BETA_QUESTION_POLICY`]), field for field as the package answers it:
/// drawn from a failed or open criterion, answered by the user in the
/// visible `target_field`, never stored apart from the ticket and never a
/// certain fact.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct ClarifyingQuestion {
    /// `<criterion_id>:<reason_code>` (`context_sufficient:CONTEXT_STAGE_UNRESOLVED`).
    pub id: String,
    pub criterion_id: QualityCriterion,
    /// The criterion's [`BetaCriterion::reason_code`]
    /// (`TITLE_DATABASE_ROW_TEST_SCOPE`, `CONTEXT_STAGE_UNRESOLVED`,
    /// `DESCRIPTION_FILLER`, …).
    pub reason_code: String,
    /// What the question is about; two questions never share one. Known:
    /// `audience`, `period`, `approval_stage`, `scope`, `attachment_facts`,
    /// otherwise the criterion's id (`title_informative`, …).
    pub topic: String,
    pub state: ClarifyingQuestionState,
    /// The package's German or English question.
    pub question: String,
    pub target_field: ClarifyingQuestionTarget,
    /// Always `true`: a question never blocks submitting.
    pub optional: bool,
    pub origin: ClarifyingQuestionOrigin,
}

/// The beta's evaluation of one draft (`BetaQualityModel.predict`
/// without `latency_ms`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct BetaQuality {
    /// The ticket's id, when the check is about a saved one.
    pub id: Option<String>,
    /// `athenos-quality`.
    pub model: String,
    /// The package version (`0.8.4-local-beta1`, `0.8.3-local-beta1`).
    pub version: String,
    /// The unchanged graphs' version (`0.8.1-preview1`).
    pub model_core_version: String,
    /// One of [`BETA_FEEDBACK_CONTRACTS`]: [`BETA_FEEDBACK_CONTRACT`]
    /// (v2), or [`BETA_FEEDBACK_CONTRACT_V1`] (0.8.3, no questions).
    pub contract_version: String,
    pub policy_version: String,
    /// Always `false`: a supervised local beta.
    pub release_ready: bool,
    /// Always `true`.
    pub local_beta: bool,
    /// SHA-256 (hex) of the model input text (NFC, secrets masked): tips
    /// belong to the draft with this fingerprint only.
    pub input_fingerprint: String,
    /// The text was cut: no reliable rating (no score, no range).
    pub input_truncated: bool,
    /// Always `false`: attachments are counted, never read.
    pub attachment_contents_evaluated: bool,
    /// The eight criteria in policy order.
    pub criteria: Vec<BetaCriterion>,
    /// [`BETA_QUESTION_POLICY`] (v2); `None` for a v1 result and a row
    /// stored before.
    #[serde(default)]
    #[ts(optional = nullable)]
    pub question_policy_version: Option<String>,
    /// "Athenos fragt nach": at most [`BETA_MAX_CLARIFYING_QUESTIONS`]
    /// optional questions, in priority order (not criterion order). Empty
    /// for a truncated text, without a fitting gap, and for a v1 result.
    #[serde(default)]
    #[schema(required = true)]
    pub clarifying_questions: Vec<ClarifyingQuestion>,
    /// Two decimals; only without review weight and without truncation.
    pub score: Option<f64>,
    /// "Mögliche Punktespanne": lowest and highest score once the open
    /// questions are answered; `None` for a truncated text.
    pub score_range: Option<[Option<f64>; 2]>,
    pub earned_weight: u32,
    pub possible_weight: u32,
    pub review_weight: u32,
    /// Always 0: no external model call.
    pub model_calls: u32,
    /// The graphs that ran (3).
    pub onnx_graphs: u32,
}

/// One entry of [`BetaWritingChecklist`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct BetaChecklistItem {
    pub criterion_id: QualityCriterion,
    pub weight: u8,
    pub tip: Option<String>,
    pub reason_code: String,
    /// `None` when an overlay rule decided.
    pub confidence: Option<f64>,
}

/// `writing_checklist` (one of [`BETA_ASSISTANCE_CONTRACTS`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct BetaWritingChecklist {
    pub contract_version: String,
    /// The package version.
    pub model_version: String,
    pub input_fingerprint: String,
    pub state: BetaChecklistState,
    pub score: Option<f64>,
    pub score_range: Option<[Option<f64>; 2]>,
    /// "Sicher fehlt": the failed criteria, heaviest first.
    pub improvements: Vec<BetaChecklistItem>,
    /// "Offene Fragen": the criteria under review, in policy order.
    pub review_items: Vec<BetaChecklistItem>,
    /// The same list as [`BetaQuality::clarifying_questions`] (v2); empty
    /// for `partial`, a v1 checklist and a row stored before.
    #[serde(default)]
    #[schema(required = true)]
    pub clarifying_questions: Vec<ClarifyingQuestion>,
    /// Why there is no rating (`partial` only).
    pub notice: Option<String>,
}

/// A criterion whose beta state changed between two drafts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct BetaCriterionChange {
    pub criterion_id: QualityCriterion,
    pub before: BetaCriterionState,
    pub after: BetaCriterionState,
}

/// `compare_edits` of the beta (one of [`BETA_ASSISTANCE_CONTRACTS`]).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct BetaEditComparison {
    pub contract_version: String,
    pub comparable: bool,
    pub reason: Option<BetaComparisonReason>,
    /// Empty unless comparable.
    pub changes: Vec<BetaCriterionChange>,
    /// After minus before, two decimals; only with two exact scores over
    /// the same possible weight.
    pub score_delta: Option<f64>,
    pub before: BetaWritingChecklist,
    pub after: BetaWritingChecklist,
}

/// `GET /work/workspaces/:workspace_id/projects/:project_id/quality-review`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "intel/")]
pub struct BacklogReviewQuery {
    /// Position in the project's open tickets (oldest first), default 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub offset: Option<u32>,
    /// 1..=50 (default 25).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub limit: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub locale: Option<AssistLocale>,
}

/// One reviewed ticket.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct BacklogReviewItem {
    pub ticket_id: String,
    /// `WEB-12`.
    pub key: String,
    /// The title as the backlog shows it.
    pub title: String,
    pub ticket_type: String,
    /// 1-based position in the project's open tickets (the tie-break).
    pub source_row: u32,
    pub engine: ReviewEngine,
    /// The weights of `improvements` together.
    pub flagged_weight: u32,
    pub state: AssistanceState,
    /// `engine = assistance`: the package's score (two decimals, `None`
    /// when uncertain or partial). `rules`: the rules' metascore.
    pub displayed_score: Option<f64>,
    pub displayed_score_range: Option<[Option<f64>; 2]>,
    pub improvements: Vec<AssistImprovement>,
    pub uncertain_criteria: Vec<QualityCriterion>,
    pub notice: Option<String>,
    /// `engine = assistance` only.
    pub input_fingerprint: Option<String>,
    /// The applicable criteria in policy order (pass ✓, fail ✗, uncertain
    /// ?), with their weights: the row's checklist. Empty when partial.
    #[serde(default)]
    #[schema(required = true)]
    pub criteria: Vec<ReviewCriterion>,
    /// The ticket's `version` when it was reviewed (3.7).
    #[serde(default)]
    #[schema(required = true)]
    pub ticket_version: i64,
    #[serde(default)]
    pub assignee_id: Option<String>,
    #[serde(default)]
    #[schema(required = true)]
    pub reporter_id: String,
    #[serde(default)]
    pub sprint_id: Option<String>,
    /// Stored results only: the ticket was written since it was reviewed
    /// ("seitdem geändert"); the row is still the old evaluation.
    #[serde(default)]
    #[schema(required = true)]
    pub changed_since: bool,
    /// Stored results only: when someone asked the reporter for the
    /// missing details from this review ("Nachgefragt"), RFC 3339.
    #[serde(default)]
    pub asked_at: Option<String>,
    /// Stored results with a comparable previous run only: how the row
    /// moved since then.
    #[serde(default)]
    pub trend: Option<ReviewTrendMark>,
    /// A beta's row (AI-1, from the core after v0.13.0-12): "Athenos fragt
    /// nach", the same optional questions the ticket's check asks for this
    /// text ([`BetaWritingChecklist::clarifying_questions`], at most
    /// [`BETA_MAX_CLARIFYING_QUESTIONS`], in priority order). Empty for a
    /// rules or base model row, a partial one, a v1 beta (0.8.3), and in a
    /// stored review (`quality-review/last`: no ticket text is stored);
    /// absent from older cores.
    #[serde(default)]
    #[ts(as = "Option<Vec<ClarifyingQuestion>>", optional)]
    pub clarifying_questions: Vec<ClarifyingQuestion>,
}

/// One applicable criterion of a review row.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct ReviewCriterion {
    pub criterion: QualityCriterion,
    /// `pass`, `fail` or `uncertain` (not applicable ones are left out).
    pub state: ModelCriterionState,
    /// The policy weight; a pass earns it.
    pub weight: u8,
}

wire_enum! {
    /// How a ticket's review moved against the previous run (same model).
    ReviewTrendMark {
        Better = "better",
        Worse = "worse",
        Same = "same",
        /// Not in the previous run.
        New = "new",
    }
}

wire_enum! {
    /// Why a stored review has no comparison with the run before it.
    ReviewTrendUnavailable {
        /// There is no earlier run of this project.
        NoPrevious = "no_previous",
        /// The earlier run used another engine, model or policy version.
        DifferentModel = "different_model",
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct BacklogReviewCounts {
    pub needs_details: u32,
    pub uncertain: u32,
    pub partial: u32,
    pub no_flags: u32,
}

/// The rows by state. `needs_details` is ordered by the flagged weight,
/// heaviest first, then by position: quality feedback only, not business
/// urgency or ticket priority. The others keep the position order.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct BacklogReviewGroups {
    pub needs_details: Vec<BacklogReviewItem>,
    pub uncertain: Vec<BacklogReviewItem>,
    pub partial: Vec<BacklogReviewItem>,
    pub no_flags: Vec<BacklogReviewItem>,
}

/// One page of a backlog review: read-only, nothing is written back and
/// nobody is notified.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct BacklogReviewPage {
    /// Who evaluated the page: `assistance` (model rows, plus rule rows
    /// for types the model does not read) or `rules` throughout.
    pub engine: ReviewEngine,
    /// Why the page is rules only (`None` with the model); `no_model` for a
    /// model that is still starting ([`AssistanceUnavailable`]).
    pub unavailable: Option<AssistanceUnavailable>,
    /// [`Self::unavailable`], exact (K4): `model_starting` for a model that
    /// is still starting. `None` with the model, and from cores of
    /// v0.13.0-12 and older (then read `unavailable`).
    #[serde(default)]
    #[ts(optional = nullable)]
    pub unavailable_reason: Option<AssistanceUnavailable>,
    /// The rows' contract: `athenos-quality-assistance-v1` with the model;
    /// with a quality beta (AI-1, from the core after v0.13.0-12) its
    /// writing checklist's ([`BETA_ASSISTANCE_CONTRACTS`]: the rows are the
    /// beta's rating, as the ticket's check shows it); `None` for the rules.
    pub contract_version: Option<String>,
    pub model_version: Option<String>,
    pub policy_version: Option<String>,
    /// Open tickets of the project the viewer can see.
    pub total_open: u32,
    pub offset: u32,
    pub limit: u32,
    /// Rows on this page.
    pub tickets: u32,
    pub counts: BacklogReviewCounts,
    /// "quality feedback weight only; not business urgency or ticket
    /// priority".
    pub ordering: String,
    pub groups: BacklogReviewGroups,
    /// `POST …/quality-review/runs` only: the stored run this page was
    /// added to (send it with the next page). `None` from the read-only
    /// `GET`, or when the page could not be stored.
    #[serde(default)]
    pub run_id: Option<String>,
}

/// `POST /work/workspaces/:workspace_id/projects/:project_id/quality-review/runs`:
/// one page of a backlog review that is remembered. The first page
/// (without `run_id`) starts a run; the next ones name it. A run is the
/// project's last result once its last page (`MAX_REVIEW_RUN` tickets or
/// the end of the open tickets) arrived. Stored per ticket: ids, version,
/// score, group and criterion states; no ticket text.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Validate, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "intel/")]
pub struct BacklogReviewRunRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub offset: Option<u32>,
    /// 1..=50 (default 25).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub limit: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub locale: Option<AssistLocale>,
    /// The run of the earlier pages; absent on the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    #[validate(length(min = 36, max = 36))]
    pub run_id: Option<String>,
}

/// `GET …/quality-review/last?locale`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "intel/")]
pub struct BacklogReviewLastQuery {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub locale: Option<AssistLocale>,
}

/// Who ran a stored review, when, with what.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct StoredReviewHead {
    pub run_id: String,
    /// When the last page arrived, RFC 3339.
    pub reviewed_at: String,
    pub reviewed_by: String,
    pub engine: ReviewEngine,
    pub model_version: Option<String>,
    pub policy_version: Option<String>,
    pub contract_version: Option<String>,
    /// Position of the run's first ticket in the open tickets (0, 200, …).
    pub start: u32,
    /// Tickets the run reviewed.
    pub tickets: u32,
    /// Open tickets of the project when it ran.
    pub total_open: u32,
}

/// The comparison with the run before (same engine, model and policy).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct BacklogReviewTrend {
    pub better: u32,
    pub worse: u32,
    pub same: u32,
    /// Reviewed now, not then.
    pub new: u32,
    /// When the earlier run finished, RFC 3339.
    pub previous_at: String,
}

/// The project's last remembered review, rebuilt for today's tickets:
/// titles and keys are read now (no text is stored), the questions come
/// from the package in `locale`, deleted or closed tickets are left out.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct BacklogReviewLast {
    /// `None`: the project was never reviewed (or its run is unfinished).
    pub review: Option<StoredReviewHead>,
    pub counts: BacklogReviewCounts,
    pub ordering: String,
    pub groups: BacklogReviewGroups,
    pub trend: Option<BacklogReviewTrend>,
    pub trend_unavailable: Option<ReviewTrendUnavailable>,
}

/// The most comments one "Reporter um Ergänzung bitten" posts.
pub const MAX_ASK_REPORTER: usize = 20;

/// One comment of "Reporter um Ergänzung bitten".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Validate, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "intel/")]
pub struct AskReporterItem {
    #[validate(length(min = 36, max = 36))]
    pub ticket_id: String,
    /// The text the person confirmed (Markdown, mentions as
    /// `[@Name](mention:<id>)`). The server puts the label line
    /// "Athenos AI · Vorschlag" above it.
    #[validate(length(min = 1, max = 4000))]
    pub body: String,
}

/// `POST /work/workspaces/:workspace_id/projects/:project_id/quality-review/requests`:
/// posts each confirmed comment as the current person (`comment.create`
/// on the ticket), at most [`MAX_ASK_REPORTER`] at once; never sent
/// without the person's confirmation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Validate, ToSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export_to = "intel/")]
pub struct AskReporterRequest {
    #[validate(length(min = 1, max = 20), nested)]
    pub items: Vec<AskReporterItem>,
    /// The label line's language (`de` when absent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub locale: Option<AssistLocale>,
}

wire_enum! {
    /// What happened to one comment.
    AskReporterOutcome {
        Sent = "sent",
        /// No `comment.create` on that ticket.
        Forbidden = "forbidden",
        /// Not a ticket of this project (or gone).
        NotFound = "not_found",
        /// Listed twice in the request: sent once.
        Duplicate = "duplicate",
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct AskReporterResult {
    pub ticket_id: String,
    pub outcome: AskReporterOutcome,
    /// `sent`: the new comment.
    pub comment_id: Option<String>,
    /// `sent`: "Nachgefragt" since, RFC 3339.
    pub asked_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, ToSchema, TS)]
#[ts(export_to = "intel/")]
pub struct AskReporterResponse {
    pub results: Vec<AskReporterResult>,
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn wire_names_round_trip_through_serde() {
        for rule in QualityRule::ALL {
            let json = serde_json::to_string(rule).unwrap();
            assert_eq!(json, format!("\"{}\"", rule.as_str()));
            assert_eq!(QualityRule::parse(rule.as_str()), Some(*rule));
        }
        for kind in SecretKind::ALL {
            let back: SecretKind = serde_json::from_str(&format!("\"{}\"", kind.as_str())).unwrap();
            assert_eq!(back, *kind);
        }
        assert_eq!(QualityRule::ALL.len(), 10);
        assert_eq!(SecretKind::ALL.len(), 16);
    }

    #[test]
    fn every_wire_enum_schema_matches_serialized_values() {
        fn assert_schema<T: Serialize + utoipa::PartialSchema>(values: &[T]) {
            let schema = serde_json::to_value(T::schema()).unwrap();
            let serialized = serde_json::to_value(values).unwrap();
            assert_eq!(schema["type"], "string", "{}", std::any::type_name::<T>());
            assert_eq!(schema["enum"], serialized, "{}", std::any::type_name::<T>());
        }

        assert_schema(TicketCheckFeature::ALL);
        assert_schema(SwitchLevel::ALL);
        assert_schema(QualityRule::ALL);
        assert_schema(HintSeverity::ALL);
        assert_schema(SecretKind::ALL);
        assert_schema(FixAction::ALL);
        assert_schema(CheckField::ALL);
        assert_schema(ReasonCode::ALL);
        assert_schema(Strength::ALL);
        assert_schema(ScoreBand::ALL);
        assert_schema(SuggestionKind::ALL);
        assert_schema(AbstainReason::ALL);
        assert_schema(Verdict::ALL);
        assert_schema(QualityEvidenceCode::ALL);
        assert_schema(QualityCriterion::ALL);
        assert_schema(CriterionState::ALL);
        assert_schema(CriterionSource::ALL);
        assert_schema(AssistLocale::ALL);
        assert_schema(AssistanceState::ALL);
        assert_schema(AssistanceScope::ALL);
        assert_schema(ModelCriterionState::ALL);
        assert_schema(ComparisonReason::ALL);
        assert_schema(AssistanceUnavailable::ALL);
        assert_schema(ReviewEngine::ALL);
        assert_schema(TriageField::ALL);
        assert_schema(TriageReasonCode::ALL);
        assert_schema(BetaCriterionState::ALL);
        assert_schema(BetaChecklistState::ALL);
        assert_schema(BetaComparisonReason::ALL);
        assert_schema(ClarifyingQuestionState::ALL);
        assert_schema(ClarifyingQuestionTarget::ALL);
        assert_schema(ClarifyingQuestionOrigin::ALL);
        assert_schema(CheckPhase::ALL);
    }

    #[test]
    fn triage_and_the_attachment_count_are_additive() {
        // An older core's answer has no triage; an older web sends no count.
        let answer: TicketCheckResponse = serde_json::from_value(serde_json::json!({
            "draft_hash": "h",
            "model": { "version": 3, "revision": 0, "pipeline_version": 3, "as_of": "x" },
            "quality": null,
            "secrets": [],
            "duplicates": [],
            "docs": [],
            "abstained": [],
        }))
        .unwrap();
        assert!(answer.triage.is_empty());
        let req: TicketCheckRequest =
            serde_json::from_value(serde_json::json!({ "title": "t" })).unwrap();
        assert_eq!(req.attachment_count, None);
        let counted: TicketCheckRequest =
            serde_json::from_value(serde_json::json!({ "title": "t", "attachment_count": 2 }))
                .unwrap();
        assert!(counted.validate().is_ok());
        let many = TicketCheckRequest {
            attachment_count: Some(1001),
            ..counted
        };
        assert!(many.validate().is_err());
        assert_eq!(TriageField::Assignee.as_str(), "assignee");
    }

    #[test]
    fn criteria_keep_the_policy_order() {
        let ids: Vec<&str> = QualityCriterion::ALL.iter().map(|c| c.as_str()).collect();
        assert_eq!(
            ids,
            [
                "title_informative",
                "description_informative",
                "goal_clear",
                "context_sufficient",
                "reproduction_sufficient",
                "expected_actual",
                "completion_criteria",
                "evidence_sufficient",
            ]
        );
    }

    #[test]
    fn evidence_is_required_in_output_schema_but_defaults_for_older_input() {
        use utoipa::PartialSchema;

        let report: QualityReport = serde_json::from_value(serde_json::json!({
            "score": 10,
            "band": "thin",
            "hints": [],
        }))
        .unwrap();
        assert!(report.evidence.is_empty());
        assert!(report.metascore.is_none());
        let serialized = serde_json::to_value(report).unwrap();
        assert_eq!(serialized["evidence"], serde_json::json!([]));

        let schema = serde_json::to_value(QualityReport::schema()).unwrap();
        let required = schema["required"].as_array().unwrap();
        assert!(required.contains(&serde_json::json!("evidence")));
    }

    #[test]
    fn requests_refuse_unknown_fields_and_bound_their_size() {
        assert!(serde_json::from_str::<TicketCheckRequest>(r#"{"title":"x","nope":1}"#).is_err());
        let ok: TicketCheckRequest = serde_json::from_str(r#"{"title":"Login fails"}"#).unwrap();
        assert!(ok.validate().is_ok());
        let long = TicketCheckRequest {
            title: "x".repeat(501),
            ..TicketCheckRequest::default()
        };
        assert!(long.validate().is_err());
        let none = RecordDecisionsRequest { decisions: vec![] };
        assert!(none.validate().is_err());
    }
    #[test]
    fn assistance_keeps_the_package_shape() {
        let wire = serde_json::json!({
            "contract_version": "athenos-quality-assistance-v1",
            "input_fingerprint": "2fb05a6bf1417b283b79d000da746273968aab8a15f4ebfa008ecb412b929608",
            "model_version": "0.5.0-beta4", "locale": "de", "state": "needs_details",
            "scope": "complete", "displayed_score": 66.67, "displayed_score_range": [66.67, 66.67],
            "improvements": [{"criterion_id": "goal_clear", "section": "Ziel",
                "prompt": "Beschreibe ein eindeutiges gewünschtes Ergebnis; kläre widersprüchliche Anforderungen.",
                "weight": 3, "confidence": 0.8217225121019534}],
            "uncertain_criteria": [], "notice": null
        });
        let back: WritingAssistance = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(back.state, AssistanceState::NeedsDetails);
        assert_eq!(serde_json::to_value(&back).unwrap(), wire);
        let partial: WritingAssistance = serde_json::from_value(serde_json::json!({
            "contract_version": ASSISTANCE_CONTRACT, "input_fingerprint": "x",
            "model_version": "v", "locale": "en", "state": "partial", "scope": "partial",
            "displayed_score": null, "displayed_score_range": null, "improvements": [],
            "uncertain_criteria": ["goal_clear"], "notice": "n"
        }))
        .unwrap();
        assert!(partial.displayed_score_range.is_none());
    }

    #[test]
    fn compare_requests_validate_both_sides() {
        let ok: CompareEditsRequest = serde_json::from_value(serde_json::json!({
            "ticket_id": "t", "before": {"ticket_type": "task", "title": "a", "description": ""},
            "after": {"ticket_type": "task", "title": "b"}, "locale": "en"
        }))
        .unwrap();
        assert!(ok.validate().is_ok());
        let long = CompareEditsRequest {
            after: EditSide {
                title: "x".repeat(501),
                ..EditSide::default()
            },
            ..ok.clone()
        };
        assert!(long.validate().is_err());
        assert!(
            serde_json::from_value::<CompareEditsRequest>(serde_json::json!({
                "ticket_id": "t", "before": {"ticket_type": "task", "title": "a", "x": 1},
                "after": {"ticket_type": "task", "title": "b"}
            }))
            .is_err()
        );
        let older: QualityReport = serde_json::from_value(serde_json::json!({
            "score": 10, "band": "thin", "hints": [], "metascore": null
        }))
        .unwrap();
        assert!(older.assistance.is_none() && older.assistance_unavailable.is_none());
    }

    /// One golden criterion of the package (0.8.3-local-beta1, F07) and
    /// its checklist read as they were (contract v1, no questions): the
    /// question fields default, so a v1 answer and a stored row still
    /// read, and write back as an empty list. Older answers read without
    /// beta.
    #[test]
    fn the_v1_beta_still_reads_without_questions() {
        let review = serde_json::json!({
            "id": "context_sufficient", "state": "review", "weight": 2,
            "confidence": 0.5891142756824641, "decision_source": "onnx_0.8.1",
            "points_earned": null, "points_possible": 2,
            "reason_code": "CONTEXT_STAGE_UNRESOLVED", "tip_theme": "context_open_choice",
            "tip": "Welche Genehmigungsstufe gehört zu diesem Ticket?"
        });
        let back: BetaCriterion = serde_json::from_value(review.clone()).unwrap();
        assert_eq!(back.state, BetaCriterionState::Review);
        assert_eq!(serde_json::to_value(&back).unwrap(), review);
        let mut quality = serde_json::json!({
            "id": "F07", "model": "athenos-quality", "version": "0.8.3-local-beta1",
            "model_core_version": "0.8.1-preview1", "contract_version": BETA_FEEDBACK_CONTRACT_V1,
            "policy_version": "quality-v1", "release_ready": false, "local_beta": true,
            "input_fingerprint": "d696ef9af40be80f6f550a0c9f3ee0453f930faad95645581aecae91de3e0b69",
            "input_truncated": false, "attachment_contents_evaluated": false,
            "criteria": [review, {
                "id": "completion_criteria", "state": "fail", "weight": 3, "confidence": null,
                "decision_source": "essential_choice_not_specified", "points_earned": 0,
                "points_possible": 3, "reason_code": "END_STATE_APPROVAL_STAGE_UNSET",
                "tip_theme": "completion_choice",
                "tip": "Welche Genehmigungsstufe soll abgedeckt werden, damit das fertige Ergebnis überprüfbar ist?"
            }],
            "score": null, "score_range": [66.67, 80.0], "earned_weight": 10,
            "possible_weight": 15, "review_weight": 2, "model_calls": 0, "onnx_graphs": 3
        });
        let back: BetaQuality = serde_json::from_value(quality.clone()).unwrap();
        assert_eq!(back.score_range, Some([Some(66.67), Some(80.0)]));
        assert!(back.question_policy_version.is_none() && back.clarifying_questions.is_empty());
        quality["question_policy_version"] = serde_json::Value::Null;
        quality["clarifying_questions"] = serde_json::json!([]);
        assert_eq!(serde_json::to_value(&back).unwrap(), quality);
        let mut partial = serde_json::json!({
            "contract_version": BETA_ASSISTANCE_CONTRACT_V1, "model_version": "0.8.3-local-beta1",
            "input_fingerprint": "x", "state": "partial", "score": null, "score_range": null,
            "improvements": [], "review_items": [],
            "notice": "Ticket text was truncated; edit it before relying on quality feedback."
        });
        let back: BetaWritingChecklist = serde_json::from_value(partial.clone()).unwrap();
        assert_eq!(back.state, BetaChecklistState::Partial);
        assert!(back.clarifying_questions.is_empty());
        let comparison = serde_json::json!({
            "contract_version": BETA_ASSISTANCE_CONTRACT_V1, "comparable": false,
            "reason": "partial_input", "changes": [], "score_delta": null,
            "before": partial.clone(), "after": partial.clone()
        });
        let back_comparison: BetaEditComparison =
            serde_json::from_value(comparison.clone()).unwrap();
        assert_eq!(
            back_comparison.reason,
            Some(BetaComparisonReason::PartialInput)
        );
        partial["clarifying_questions"] = serde_json::json!([]);
        assert_eq!(serde_json::to_value(&back).unwrap(), partial);
        assert_eq!(
            serde_json::to_value(&back_comparison).unwrap()["after"],
            partial
        );
        // A stored report of the v1 beta reads as well.
        let stored: QualityReport = serde_json::from_value(serde_json::json!({
            "score": 10, "band": "thin", "hints": [], "metascore": null,
            "beta": quality, "beta_checklist": partial
        }))
        .unwrap();
        assert!(stored
            .beta
            .is_some_and(|b| b.clarifying_questions.is_empty()));
        // Answers of cores before the beta.
        let older: QualityReport = serde_json::from_value(serde_json::json!({
            "score": 10, "band": "thin", "hints": [], "metascore": null
        }))
        .unwrap();
        assert!(older.beta.is_none() && older.beta_checklist.is_none());
        let older: CompareEditsResponse = serde_json::from_value(
            serde_json::json!({"comparison": null, "unavailable": "no_model"}),
        )
        .unwrap();
        assert!(older.beta.is_none());
        assert_eq!(BETA_MODEL_DECISION, "onnx_0.8.1");
        assert_eq!(
            BETA_FEEDBACK_CONTRACTS,
            [
                "athenos-quality-beta-feedback-v2",
                "athenos-quality-beta-feedback-v1"
            ]
        );
        assert_eq!(
            BETA_ASSISTANCE_CONTRACTS,
            [
                "athenos-quality-beta-assistance-v2",
                "athenos-quality-beta-assistance-v1"
            ]
        );
    }

    /// The golden result and checklist of 0.8.4-local-beta1 (F04: a fail
    /// from a rule and an open model verdict, two questions in priority
    /// order) round-trip exactly, every question field included.
    #[test]
    fn the_v2_beta_keeps_the_package_shape_with_questions() {
        let questions = serde_json::json!([{
            "id": "title_informative:TITLE_CHANGE_UNSPECIFIED",
            "criterion_id": "title_informative", "reason_code": "TITLE_CHANGE_UNSPECIFIED",
            "topic": "title_informative", "state": "fail",
            "question": "Welche konkrete Änderung soll am genannten Bereich erfolgen?",
            "target_field": "title", "optional": true, "origin": "formal_rule"
        }, {
            "id": "goal_clear:GOAL_CHANGE_UNSPECIFIED",
            "criterion_id": "goal_clear", "reason_code": "GOAL_CHANGE_UNSPECIFIED",
            "topic": "goal_clear", "state": "review",
            "question": "Welche konkrete Änderung soll umgesetzt werden, statt nur allgemein zu verbessern?",
            "target_field": "description", "optional": true, "origin": "model_verdict"
        }]);
        let quality = serde_json::json!({
            "id": "F04", "model": "athenos-quality", "version": "0.8.4-local-beta1",
            "model_core_version": "0.8.1-preview1", "contract_version": BETA_FEEDBACK_CONTRACT,
            "policy_version": "quality-v1", "release_ready": false, "local_beta": true,
            "input_fingerprint": "42604c8dfe92a7ac951be7b3349d1c91b2074c913759153c2f2d78e3609da063",
            "input_truncated": false, "attachment_contents_evaluated": false,
            "criteria": [{
                "id": "title_informative", "state": "fail", "weight": 3, "confidence": null,
                "decision_source": "generic_short_improvement", "points_earned": 0,
                "points_possible": 3, "reason_code": "TITLE_CHANGE_UNSPECIFIED",
                "tip_theme": "title_specificity",
                "tip": "Welche konkrete Änderung soll am genannten Bereich erfolgen? Nenne sie im Titel."
            }, {
                "id": "description_informative", "state": "pass", "weight": 4,
                "confidence": 0.7420192004404522, "decision_source": "onnx_0.8.1",
                "points_earned": 4, "points_possible": 4, "reason_code": "PASS",
                "tip_theme": null, "tip": null
            }, {
                "id": "goal_clear", "state": "review", "weight": 3,
                "confidence": 0.5127480343139236, "decision_source": "onnx_0.8.1",
                "points_earned": null, "points_possible": 3,
                "reason_code": "GOAL_CHANGE_UNSPECIFIED", "tip_theme": "goal_outcome",
                "tip": "Welche konkrete Änderung soll umgesetzt werden, statt nur allgemein zu verbessern?"
            }, {
                "id": "context_sufficient", "state": "pass", "weight": 2,
                "confidence": 0.776473418031561, "decision_source": "onnx_0.8.1",
                "points_earned": 2, "points_possible": 2, "reason_code": "PASS",
                "tip_theme": null, "tip": null
            }, {
                "id": "reproduction_sufficient", "state": "not_applicable", "weight": 3,
                "confidence": 0.6061386898569743, "decision_source": "onnx_0.8.1",
                "points_earned": null, "points_possible": null, "reason_code": "NOT_APPLICABLE",
                "tip_theme": null, "tip": null
            }, {
                "id": "expected_actual", "state": "not_applicable", "weight": 3,
                "confidence": 0.876628661539654, "decision_source": "onnx_0.8.1",
                "points_earned": null, "points_possible": null, "reason_code": "NOT_APPLICABLE",
                "tip_theme": null, "tip": null
            }, {
                "id": "completion_criteria", "state": "fail", "weight": 3,
                "confidence": 0.9917292986547224, "decision_source": "onnx_0.8.1",
                "points_earned": 0, "points_possible": 3, "reason_code": "END_STATE_UNCHECKABLE",
                "tip_theme": "completion_condition",
                "tip": "Welcher konkrete Zustand muss am Ende überprüfbar erreicht sein?"
            }, {
                "id": "evidence_sufficient", "state": "not_applicable", "weight": 1,
                "confidence": 0.9998654586548928, "decision_source": "onnx_0.8.1",
                "points_earned": null, "points_possible": null, "reason_code": "NOT_APPLICABLE",
                "tip_theme": null, "tip": null
            }],
            "question_policy_version": BETA_QUESTION_POLICY,
            "clarifying_questions": questions.clone(),
            "score": null, "score_range": [40.0, 60.0], "earned_weight": 6,
            "possible_weight": 15, "review_weight": 3, "model_calls": 0, "onnx_graphs": 3
        });
        let back: BetaQuality = serde_json::from_value(quality.clone()).unwrap();
        assert_eq!(
            back.question_policy_version.as_deref(),
            Some(BETA_QUESTION_POLICY)
        );
        assert!(back.clarifying_questions.len() <= BETA_MAX_CLARIFYING_QUESTIONS);
        let first = &back.clarifying_questions[0];
        assert_eq!(first.criterion_id, QualityCriterion::TitleInformative);
        assert_eq!(first.state, ClarifyingQuestionState::Fail);
        assert_eq!(first.target_field, ClarifyingQuestionTarget::Title);
        assert_eq!(first.origin, ClarifyingQuestionOrigin::FormalRule);
        assert!(first.optional);
        let second = &back.clarifying_questions[1];
        assert_eq!(second.state, ClarifyingQuestionState::Review);
        assert_eq!(second.target_field, ClarifyingQuestionTarget::Description);
        assert_eq!(second.origin, ClarifyingQuestionOrigin::ModelVerdict);
        assert_eq!(
            back.criteria[0].decision_source, "generic_short_improvement",
            "a rule's fail asks as formal_rule"
        );
        assert_eq!(serde_json::to_value(&back).unwrap(), quality);
        let checklist = serde_json::json!({
            "contract_version": BETA_ASSISTANCE_CONTRACT, "model_version": "0.8.4-local-beta1",
            "input_fingerprint": "42604c8dfe92a7ac951be7b3349d1c91b2074c913759153c2f2d78e3609da063",
            "state": "needs_details", "score": null, "score_range": [40.0, 60.0],
            "improvements": [{
                "criterion_id": "title_informative", "weight": 3,
                "tip": "Welche konkrete Änderung soll am genannten Bereich erfolgen? Nenne sie im Titel.",
                "reason_code": "TITLE_CHANGE_UNSPECIFIED", "confidence": null
            }, {
                "criterion_id": "completion_criteria", "weight": 3,
                "tip": "Welcher konkrete Zustand muss am Ende überprüfbar erreicht sein?",
                "reason_code": "END_STATE_UNCHECKABLE", "confidence": 0.9917292986547224
            }],
            "review_items": [{
                "criterion_id": "goal_clear", "weight": 3,
                "tip": "Welche konkrete Änderung soll umgesetzt werden, statt nur allgemein zu verbessern?",
                "reason_code": "GOAL_CHANGE_UNSPECIFIED", "confidence": 0.5127480343139236
            }],
            "clarifying_questions": questions, "notice": null
        });
        let back_checklist: BetaWritingChecklist =
            serde_json::from_value(checklist.clone()).unwrap();
        assert_eq!(
            back_checklist.clarifying_questions,
            back.clarifying_questions
        );
        assert_eq!(serde_json::to_value(&back_checklist).unwrap(), checklist);
        // A truncated text: no questions, an empty policy-versioned list.
        let partial = serde_json::json!({
            "contract_version": BETA_ASSISTANCE_CONTRACT, "model_version": "0.8.4-local-beta1",
            "input_fingerprint": "x", "state": "partial", "score": null, "score_range": null,
            "improvements": [], "review_items": [], "clarifying_questions": [],
            "notice": "Ticket text was truncated; edit it before relying on quality feedback."
        });
        let back: BetaWritingChecklist = serde_json::from_value(partial.clone()).unwrap();
        assert_eq!(serde_json::to_value(&back).unwrap(), partial);
        // Only the documented values of the closed fields read.
        for (field, value) in [
            ("state", "pass"),
            ("target_field", "goal"),
            ("origin", "onnx_0.8.1"),
        ] {
            let mut wrong = checklist["clarifying_questions"][0].clone();
            wrong[field] = serde_json::json!(value);
            assert!(
                serde_json::from_value::<ClarifyingQuestion>(wrong).is_err(),
                "{field}={value}"
            );
        }
    }

    #[test]
    fn asking_reporters_is_bounded_and_older_review_rows_still_read() {
        let id = "0b9f3f3e-8f0e-4a43-9a52-1c0d6e1d2a10";
        let item = AskReporterItem {
            ticket_id: id.into(),
            body: "Kannst du das ergänzen?".into(),
        };
        let ok = AskReporterRequest {
            items: vec![item.clone(); MAX_ASK_REPORTER],
            locale: None,
        };
        assert!(ok.validate().is_ok());
        let many = AskReporterRequest {
            items: vec![item.clone(); MAX_ASK_REPORTER + 1],
            locale: None,
        };
        assert!(many.validate().is_err(), "at most 20 per action");
        let empty_body = AskReporterRequest {
            items: vec![AskReporterItem {
                body: String::new(),
                ..item
            }],
            locale: None,
        };
        assert!(empty_body.validate().is_err());
        assert!(serde_json::from_value::<BacklogReviewRunRequest>(
            serde_json::json!({ "offset": 0, "run_id": id, "x": 1 })
        )
        .is_err());
        let short = BacklogReviewRunRequest {
            run_id: Some("nope".into()),
            ..BacklogReviewRunRequest::default()
        };
        assert!(short.validate().is_err());
        // A row from before review2 (no checklist, no version) still reads.
        let older: BacklogReviewItem = serde_json::from_value(serde_json::json!({
            "ticket_id": id, "key": "WEB-1", "title": "t", "ticket_type": "bug",
            "source_row": 1, "engine": "rules", "flagged_weight": 0, "state": "no_flags",
            "displayed_score": null, "displayed_score_range": null, "improvements": [],
            "uncertain_criteria": [], "notice": null, "input_fingerprint": null
        }))
        .unwrap();
        assert!(older.criteria.is_empty() && !older.changed_since && older.trend.is_none());
        assert!(older.clarifying_questions.is_empty());
    }

    /// K4 and AI-1 are additive: `model_starting` is a value of its own,
    /// the exact reasons and a backlog row's questions default when an
    /// older core leaves them out, and a new answer still carries the old
    /// field the webs of v0.13.0-19 and the wave-1 release read.
    #[test]
    fn the_exact_reason_and_the_rows_questions_are_additive() {
        assert_eq!(
            AssistanceUnavailable::parse("model_starting"),
            Some(AssistanceUnavailable::ModelStarting)
        );
        assert_eq!(AssistanceUnavailable::ALL.len(), 6);
        assert_eq!(
            AssistanceUnavailable::ALL.last(),
            Some(&AssistanceUnavailable::ModelStarting),
            "appended: the older values keep their place"
        );
        // Answers of cores of v0.13.0-12 and older.
        let older: QualityReport = serde_json::from_value(serde_json::json!({
            "score": 10, "band": "thin", "hints": [], "metascore": null,
            "assistance_unavailable": "no_model"
        }))
        .unwrap();
        assert_eq!(
            older.assistance_unavailable,
            Some(AssistanceUnavailable::NoModel)
        );
        assert_eq!(older.assistance_unavailable_reason, None);
        let older: CompareEditsResponse = serde_json::from_value(
            serde_json::json!({"comparison": null, "unavailable": "no_model"}),
        )
        .unwrap();
        assert_eq!(older.unavailable_reason, None);
        // A new answer while the model starts: both fields.
        let starting = CompareEditsResponse {
            comparison: None,
            unavailable: Some(AssistanceUnavailable::NoModel),
            unavailable_reason: Some(AssistanceUnavailable::ModelStarting),
            beta: None,
        };
        let wire = serde_json::to_value(&starting).unwrap();
        assert_eq!(wire["unavailable"], "no_model");
        assert_eq!(wire["unavailable_reason"], "model_starting");
        assert_eq!(
            serde_json::from_value::<CompareEditsResponse>(wire).unwrap(),
            starting
        );
        let page: BacklogReviewPage = serde_json::from_value(serde_json::json!({
            "engine": "rules", "unavailable": "failed", "contract_version": null,
            "model_version": null, "policy_version": null, "total_open": 0, "offset": 0,
            "limit": 25, "tickets": 0,
            "counts": {"needs_details": 0, "uncertain": 0, "partial": 0, "no_flags": 0},
            "ordering": "o",
            "groups": {"needs_details": [], "uncertain": [], "partial": [], "no_flags": []}
        }))
        .unwrap();
        assert_eq!(page.unavailable_reason, None);
        assert_eq!(page.unavailable, Some(AssistanceUnavailable::Failed));
    }

    fn older_answer() -> serde_json::Value {
        serde_json::json!({
            "draft_hash": "h",
            "model": { "version": 3, "revision": 0, "pipeline_version": 3, "as_of": "x" },
            "quality": null,
            "secrets": [],
            "duplicates": [],
            "docs": [],
            "abstained": [],
            "triage": [],
        })
    }

    /// P10 is additive: a request without `phase` reads and writes as
    /// before, an answer of an older core has no `phases` and writes none
    /// back, and the request still refuses what it does not know (a value
    /// of `phase` included).
    #[test]
    fn phases_are_additive() {
        let plain: TicketCheckRequest =
            serde_json::from_value(serde_json::json!({ "title": "t" })).unwrap();
        assert_eq!(plain.phase, None);
        assert_eq!(
            serde_json::to_value(&plain).unwrap(),
            serde_json::json!({ "title": "t", "description": "" })
        );
        let fast: TicketCheckRequest =
            serde_json::from_value(serde_json::json!({ "title": "t", "phase": "fast" })).unwrap();
        assert_eq!(fast.phase, Some(CheckPhase::Fast));
        assert!(fast.validate().is_ok());
        assert_eq!(serde_json::to_value(&fast).unwrap()["phase"], "fast");
        assert!(serde_json::from_value::<TicketCheckRequest>(
            serde_json::json!({ "title": "t", "phase": "slow" })
        )
        .is_err());
        assert_eq!(
            CheckPhase::ALL
                .iter()
                .map(|p| p.as_str())
                .collect::<Vec<_>>(),
            ["fast", "model"]
        );

        let older: TicketCheckResponse = serde_json::from_value(older_answer()).unwrap();
        assert_eq!(older.phases, None);
        assert!(!older.has_phases());
        assert_eq!(serde_json::to_value(&older).unwrap(), older_answer());
    }

    /// A core with phases says so on every answer: the signal is the list.
    #[test]
    fn the_capability_signal_is_the_phase_list() {
        let mut wire = older_answer();
        wire["phases"] = serde_json::json!(["fast", "model"]);
        let answer: TicketCheckResponse = serde_json::from_value(wire.clone()).unwrap();
        assert_eq!(answer.phases.as_deref(), Some(CheckPhase::ALL));
        assert!(answer.has_phases());
        assert_eq!(serde_json::to_value(&answer).unwrap(), wire);
        let none = TicketCheckResponse {
            phases: Some(vec![]),
            ..answer
        };
        assert!(!none.has_phases());
    }

    /// The fallback after a `400` to a request with `phase` is part of the
    /// client contract (P10 of the speed plan, "Rückfall"), in both places
    /// a client reads it: the generated TypeScript and the OpenAPI
    /// description. `phase` stays off for the page session only when the
    /// retry without it succeeds; when the retry fails with `400` too, the
    /// draft was refused and the signal stays on. An unconditional "off for
    /// the rest of the page session" would let one bad draft cost every
    /// later save its fast phase until a reload.
    #[test]
    fn the_phase_fallback_turns_phases_off_only_after_a_successful_retry() {
        use utoipa::PartialSchema;

        fn flat(text: &str) -> String {
            text.lines()
                .map(|line| line.trim().trim_start_matches('*').trim())
                .collect::<Vec<_>>()
                .join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        }
        fn assert_conditional(source: &str, doc: &str) {
            let at = |needle: &str| {
                doc.find(needle)
                    .unwrap_or_else(|| panic!("{source}: no {needle:?} in {doc:?}"))
            };
            let succeeds = at("The retry succeeds:");
            let off = at("off for the rest of the page session");
            let fails = at("The retry fails with `400` too:");
            let stays = at("The signal stays on");
            assert!(
                succeeds < off && off < fails && fails < stays,
                "{source}: the switch-off must belong to the successful retry: {doc:?}"
            );
            assert_eq!(
                doc.matches("rest of the page session").count(),
                1,
                "{source}: {doc:?}"
            );
        }

        let ts = TicketCheckRequest::export_to_string(&ts_rs::Config::new()).unwrap();
        let field = ts.find("phase?: CheckPhase").unwrap();
        let open = ts[..field].rfind("/**").unwrap();
        let close = open + ts[open..field].find("*/").unwrap();
        assert_conditional("TypeScript", &flat(&ts[open + 3..close]));

        // An optional `$ref` field is `oneOf: [{$ref, description}, null]`.
        let schema = serde_json::to_value(TicketCheckRequest::schema()).unwrap();
        let property = &schema["properties"]["phase"];
        let description = property["description"]
            .as_str()
            .or_else(|| {
                property["oneOf"]
                    .as_array()?
                    .iter()
                    .find_map(|member| member["description"].as_str())
            })
            .unwrap_or_else(|| panic!("no description of `phase`: {property}"));
        assert_conditional("OpenAPI", &flat(description));
    }

    /// The `422` of a create with a secret: a code every edge passes on
    /// (`ATH-<AREA>-<NNN>`), its reason, and the findings as a check
    /// answers them.
    #[test]
    fn a_secret_refusal_names_its_findings() {
        let (area, number) = SECRETS_FOUND_CODE
            .strip_prefix("ATH-")
            .and_then(|rest| rest.rsplit_once('-'))
            .unwrap();
        assert!(!area.is_empty() && area.chars().all(|c| c.is_ascii_uppercase()));
        assert!(number.len() == 3 && number.chars().all(|c| c.is_ascii_digit()));
        let finding = SecretFinding {
            kind: SecretKind::ALL[0],
            severity: HintSeverity::ALL[0],
            field: CheckField::ALL[0],
            start: 0,
            end: 20,
            preview: "AKIA…YZ".into(),
            fingerprint: "0123456789abcdef".into(),
        };
        let details = SecretsFoundDetails::new(vec![finding]);
        let wire = serde_json::to_value(&details).unwrap();
        assert_eq!(wire["reason"], SECRETS_FOUND_REASON);
        assert_eq!(wire["secrets"][0]["preview"], "AKIA…YZ");
        assert_eq!(
            serde_json::from_value::<SecretsFoundDetails>(wire).unwrap(),
            details
        );
    }
}
