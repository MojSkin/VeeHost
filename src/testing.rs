use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

const TEST_ENVS: &[(&str, &str)] = &[
    ("APP_ENV", "testing"),
    ("AGENT_SIGNING_KEY", "AQIDBAUGBwgJCgsMDQ4PEBESExQVFhcYGRobHB0eHyA="),
    ("APP_DEBUG", "true"),
    ("BCRYPT_ROUNDS", "4"),
    ("BROADCAST_CONNECTION", "discard"),
    ("CACHE_STORE", "memory"),
    ("FEATURE_STORE", "memory"),
    ("INERTIA_SSR", "false"),
    ("MAIL_MAILER", "log"),
    ("OTEL_SDK_DISABLED", "true"),
    ("QUEUE_CONNECTION", "sync"),
    ("SEARCH_ENGINE", "database"),
    ("SESSION_DRIVER", "memory"),
    ("SMS_SENDER", "log"),
    ("WORKFLOW_STORE", "memory"),
];

pub fn configure() -> ApplicationBuilder {
    let mut envs = TEST_ENVS.to_vec();
    envs.push((
        "VEEHOST_FILE_MANAGER_ROOT",
        concat!(env!("CARGO_MANIFEST_DIR"), "/target/test-files"),
    ));
    configure_with_envs(envs)
}

/// Configure a test application with `VEEHOST_FILE_MANAGER_ROOT` unset.
pub fn configure_without_file_manager_root() -> ApplicationBuilder {
    configure_with_envs(TEST_ENVS.to_vec())
}

/// Create a test application with `VEEHOST_FILE_MANAGER_ROOT` unset.
pub fn without_file_manager_root() -> Application {
    configure_without_file_manager_root().create()
}

fn configure_with_envs(envs: Vec<(&str, &str)>) -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs(envs)
        .refresh_database()
        .seed_once(crate::seeders::base)
}
