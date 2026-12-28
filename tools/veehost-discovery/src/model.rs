use serde::Serialize;

/// Result of one read-only discovery run.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DiscoveryReport {
    pub schema_version: u32,
    pub host: HostInfo,
    pub services: Vec<ServiceInfo>,
    pub websites: Vec<WebsiteInfo>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct HostInfo {
    pub hostname: String,
    pub os: String,
    pub kernel: String,
    pub architecture: String,
    pub cpu_cores: usize,
    pub memory_total_mb: u64,
    pub disks: Vec<DiskInfo>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct DiskInfo {
    pub device: String,
    pub mount_point: String,
    pub file_system: String,
    pub total_mb: u64,
    pub available_mb: u64,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct ServiceInfo {
    pub name: String,
    pub installed: bool,
    pub version: Option<String>,
    pub active: Option<bool>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct WebsiteInfo {
    pub server_names: Vec<String>,
    pub listens: Vec<String>,
    pub kind: SiteKind,
    pub root: Option<String>,
    pub php_socket: Option<String>,
    pub upstreams: Vec<String>,
    pub certificate: Option<String>,
}

/// How VeeHost would run a website found on the server.
#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SiteKind {
    Static,
    Php,
    Laravel,
    Process,
    Unknown,
}
