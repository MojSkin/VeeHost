use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Agent {
    /// Ed25519 seed in base64 used to sign jobs for node agents. Generate it with `veehost:agent-key`.
    #[env("AGENT_SIGNING_KEY")]
    pub signing_key: Option<String>,

    /// Require an mTLS client certificate fingerprint header on node requests.
    #[env("AGENT_MTLS_REQUIRED", default = false)]
    pub mtls_required: bool,
}

#[derive(Debug, Clone, Section)]
pub struct FileManager {
    /// Optional local base folder that mirrors `/home/veehost` for development and tests.
    #[env("VEEHOST_FILE_MANAGER_ROOT")]
    pub root: Option<String>,
}
