//! The shared declaration for runtime classification and build-time inventory checks.

macro_rules! classification_table {
    ($consumer:ident) => {
        $consumer! {
            Agent => "agent" {
                leaves {
                    Exited => "exited",
                    LaunchFailed => "launch-failed",
                    Malformed => "malformed",
                    Missing => "missing",
                    NotInstalled => "not-installed",
                    OutOfCredit => "out-of-credit",
                    RateLimited => "rate-limited",
                    Unknown => "unknown",
                    Unsupported => "unsupported",
                }
                optional {
                    NotAuthorized(AuthorizationKind) => "not-authorized" {
                        Forbidden => "forbidden",
                        InvalidKey => "invalid-key",
                        LoggedOut => "logged-out",
                        MissingKey => "missing-key",
                    }
                    PlanCapped(PlanWindow) => "plan-capped" {
                        FiveHour => "5-hour",
                        Weekly => "weekly",
                    }
                }
                groups {
                }
            }
            BlastRadius => "blast-radius" {
                leaves {
                    AmbiguousSymbol => "ambiguous-symbol",
                    GitObservationFailed => "git-observation-failed",
                    InvalidBase => "invalid-base",
                    InvalidDocumentRoot => "invalid-document-root",
                    InvalidSymbolQuery => "invalid-symbol-query",
                    ListingInvalid => "listing-invalid",
                    MalformedEntry => "malformed-entry",
                    MissingPath => "missing-path",
                    MissingSymbol => "missing-symbol",
                    NoCheckout => "no-checkout",
                    OutdatedEntry => "outdated-entry",
                    SymbolIndexUnavailable => "symbol-index-unavailable",
                    UncheckableEntry => "uncheckable-entry",
                }
                optional {
                }
                groups {
                }
            }
            Body => "body" {
                leaves {
                    Empty => "empty",
                }
                optional {
                }
                groups {
                }
            }
            Changes => "changes" {
                leaves {
                    Missing => "missing",
                    Unexpected => "unexpected",
                }
                optional {
                }
                groups {
                }
            }
            CodeBlock => "code-block" {
                leaves {
                    Unknown => "unknown",
                }
                optional {
                }
                groups {
                }
            }
            Collection => "collection" {
                leaves {
                    InvalidType => "invalid-type",
                    NotIterable => "not-iterable",
                    UntypedSource => "untyped-source",
                }
                optional {
                }
                groups {
                }
            }
            Command => "command" {
                leaves {
                    MalformedUrl => "malformed-url",
                    InvalidType => "invalid-type",
                    InvalidValue => "invalid-value",
                    Malformed => "malformed",
                }
                optional {
                }
                groups {
                }
            }
            Condition => "condition" {
                leaves {
                    AlwaysFalse => "always-false",
                    AlwaysTrue => "always-true",
                    UndefinedUntyped => "undefined-untyped",
                }
                optional {
                }
                groups {
                }
            }
            Config => "config" {
                leaves {
                    InvalidValue => "invalid-value",
                    Malformed => "malformed",
                    MalformedPath => "malformed-path",
                    MissingFile => "missing-file",
                }
                optional {
                }
                groups {
                }
            }
            Data => "data" {
                leaves {
                    Ambiguous => "ambiguous",
                    InvalidOption => "invalid-option",
                    InvalidType => "invalid-type",
                    Malformed => "malformed",
                    NotAllowed => "not-allowed",
                    Unsupported => "unsupported",
                }
                optional {
                }
                groups {
                }
            }
            Directive => "directive" {
                leaves {
                    InvalidOption => "invalid-option",
                    Malformed => "malformed",
                    NotAllowed => "not-allowed",
                    Unclosed => "unclosed",
                    Unknown => "unknown",
                    Unopened => "unopened",
                }
                optional {
                }
                groups {
                }
            }
            Expression => "expression" {
                leaves {
                    InvalidType => "invalid-type",
                    Malformed => "malformed",
                    NotAllowed => "not-allowed",
                    Runaway => "runaway",
                    Unknown => "unknown",
                }
                optional {
                }
                groups {
                    Arguments(ExpressionArguments) => "arguments" {
                        Ambiguous => "ambiguous",
                        InvalidType => "invalid-type",
                        InvalidValue => "invalid-value",
                        Missing => "missing",
                        TooMany => "too-many",
                    }
                }
            }
            Frontmatter => "frontmatter" {
                leaves {
                    Malformed => "malformed",
                }
                optional {
                }
                groups {
                }
            }
            Heading => "heading" {
                leaves {
                    Conflict => "conflict",
                    InvalidValue => "invalid-value",
                }
                optional {
                }
                groups {
                }
            }
            Image => "image" {
                leaves {
                    Empty => "empty",
                    MalformedUrl => "malformed-url",
                    MissingFile => "missing-file",
                    Unsupported => "unsupported",
                }
                optional {
                }
                groups {
                }
            }
            Integration => "integration" {
                leaves {
                    AlwaysTrue => "always-true",
                    Ambiguous => "ambiguous",
                    Conflict => "conflict",
                    Malformed => "malformed",
                    MissingFile => "missing-file",
                }
                optional {
                    NotApproved(IntegrationApprovalKind) => "not-approved" {
                        NonInteractive => "non-interactive",
                        Rejected => "rejected",
                    }
                }
                groups {
                }
            }
            Internal => "internal" {
                leaves {
                    Bug => "bug",
                }
                optional {
                }
                groups {
                }
            }
            Interpolate => "interpolate" {
                leaves {
                    NotAllowed => "not-allowed",
                    UndefinedUntyped => "undefined-untyped",
                }
                optional {
                }
                groups {
                }
            }
            Lifecycle => "lifecycle" {
                leaves {
                    Conflict => "conflict",
                    Failed => "failed",
                    InvalidType => "invalid-type",
                    Removed => "removed",
                    Unknown => "unknown",
                }
                optional {
                    InvalidValue(LifecycleInvalidValueKind) => "invalid-value" {
                        CallShape => "call-shape",
                        Duration => "duration",
                        SetDestination => "set-destination",
                    }
                    NotAllowed(LifecycleRefusalKind) => "not-allowed" {
                        Resume => "resume",
                        ResumeSetting => "resume-setting",
                        Shell => "shell",
                        ShellCall => "shell-call",
                    }
                }
                groups {
                }
            }
            Link => "link" {
                leaves {
                    Deprecated => "deprecated",
                    Empty => "empty",
                    Malformed => "malformed",
                    MalformedUrl => "malformed-url",
                    MissingAnchor => "missing-anchor",
                    MissingFile => "missing-file",
                    NotPortable => "not-portable",
                }
                optional {
                }
                groups {
                }
            }
            List => "list" {
                leaves {
                    Cycle => "cycle",
                    Empty => "empty",
                    InvalidType => "invalid-type",
                    InvalidValue => "invalid-value",
                    Malformed => "malformed",
                    Missing => "missing",
                    NotAllowed => "not-allowed",
                    Runaway => "runaway",
                    Unknown => "unknown",
                }
                optional {
                }
                groups {
                }
            }
            Loop => "loop" {
                leaves {
                    NeverEnds => "never-ends",
                    NeverRuns => "never-runs",
                }
                optional {
                }
                groups {
                }
            }
            Output => "output" {
                leaves {
                    Empty => "empty",
                    InvalidValue => "invalid-value",
                    Missing => "missing",
                    RequiredProperty => "required-property",
                    Unchanged => "unchanged",
                }
                optional {
                }
                groups {
                }
            }
            Parameters => "parameters" {
                leaves {
                    Ambiguous => "ambiguous",
                    Deprecated => "deprecated",
                    InvalidType => "invalid-type",
                    InvalidValue => "invalid-value",
                    MalformedPath => "malformed-path",
                    Missing => "missing",
                    MissingFile => "missing-file",
                    Removed => "removed",
                    Unknown => "unknown",
                }
                optional {
                }
                groups {
                }
            }
            Schema => "schema" {
                leaves {
                    Conflict => "conflict",
                    Cycle => "cycle",
                    Empty => "empty",
                    InvalidType => "invalid-type",
                    Malformed => "malformed",
                    MalformedPath => "malformed-path",
                    Missing => "missing",
                    MissingFile => "missing-file",
                    NotAllowed => "not-allowed",
                    NotReadable => "not-readable",
                    Unknown => "unknown",
                }
                optional {
                    NotApproved(SchemaApprovalKind) => "not-approved" {
                        NonInteractive => "non-interactive",
                        Rejected => "rejected",
                    }
                }
                groups {
                }
            }
            Sequence => "sequence" {
                leaves {
                    Conflict => "conflict",
                    InvalidType => "invalid-type",
                    Missing => "missing",
                    MissingFile => "missing-file",
                    NotAllowed => "not-allowed",
                }
                optional {
                }
                groups {
                }
            }
            Session => "session" {
                leaves {
                    Conflict => "conflict",
                    Incomplete => "incomplete",
                    Interrupted => "interrupted",
                }
                optional {
                    Runaway(SessionRunawayKind) => "runaway" {
                        ExitPattern => "exit-pattern",
                        Repeating => "repeating",
                        TooMuchOutput => "too-much-output",
                    }
                    TimedOut(SessionTimeoutKind) => "timed-out" {
                        Silence => "silence",
                        WallClock => "wall-clock",
                    }
                }
                groups {
                    Context(SessionContext) => "context" {
                        Low => "low",
                    }
                }
            }
            Shell => "shell" {
                leaves {
                    Failed => "failed",
                    Malformed => "malformed",
                    TimedOut => "timed-out",
                }
                optional {
                    NotApproved(ShellApprovalKind) => "not-approved" {
                        NonInteractive => "non-interactive",
                        Rejected => "rejected",
                    }
                }
                groups {
                    Allowlist(ShellAllowlist) => "allowlist" {
                        Malformed => "malformed",
                        MissingFile => "missing-file",
                    }
                }
            }
            Style => "style" {
                leaves {
                    Conflict => "conflict",
                    Deprecated => "deprecated",
                    Empty => "empty",
                    InvalidType => "invalid-type",
                    InvalidValue => "invalid-value",
                    Unknown => "unknown",
                }
                optional {
                }
                groups {
                }
            }
            System => "system" {
                leaves {
                }
                optional {
                }
                groups {
                    Cpu(SystemCpu) => "cpu" {
                        Critical => "critical",
                        High => "high",
                        Unstable => "unstable",
                    }
                    File(SystemFile) => "file" {
                        NotAllowed => "not-allowed",
                        NotReadable => "not-readable",
                        NotWritable => "not-writable",
                        UnrepresentableReference => "unrepresentable-reference",
                    }
                    Network(SystemNetwork) => "network" {
                        Failed => "failed",
                        ErrorResponse => "error-response",
                        Slow => "slow",
                        Unreachable => "unreachable",
                    }
                    Program(SystemProgram) => "program" {
                        LaunchFailed => "launch-failed",
                    }
                    Storage(SystemStorage) => "storage" {
                        Full => "full",
                        Low => "low",
                    }
                }
            }
            Transclude => "transclude" {
                leaves {
                    Conflict => "conflict",
                    Cycle => "cycle",
                    InvalidOption => "invalid-option",
                    MalformedPath => "malformed-path",
                    MalformedUrl => "malformed-url",
                    Missing => "missing",
                    MissingFile => "missing-file",
                    NotReadable => "not-readable",
                    NotReady => "not-ready",
                }
                optional {
                    NotApproved(TranscludeApprovalKind) => "not-approved" {
                        NonInteractive => "non-interactive",
                        Rejected => "rejected",
                    }
                }
                groups {
                }
            }
        }
    };
}

pub(crate) use classification_table;
