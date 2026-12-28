use laravel::console::{Console, command};
use laravel::hash;
use laravel::model::create;
use laravel::str;

use crate::models::{Node, NodeCredential};
use crate::support::audit;

/// Register a server node and print its one-time bootstrap token. The agent exchanges the token
/// for its own signing key on first start. The token is stored hashed.
#[command("veehost:register-node")]
pub async fn register_node(
    /// The unique name of the node, for example `node-eu-1`.
    name: String,
    /// The hostname reported to the panel.
    #[arg(long)]
    hostname: Option<String>,
    /// The IP address of the node.
    #[arg(long)]
    ip_address: Option<String>,
    console: &mut Console,
) -> laravel::Result<()> {
    let name = name.trim().to_owned();

    if name.is_empty() {
        console.error("The node name cannot be empty.");

        return Ok(());
    }

    if Node::query().filter(Node::name.eq(&name)).first().await?.is_some() {
        console.error(format!("A node named {name} already exists."));

        return Ok(());
    }

    let node = create!(Node {
        name: &name,
        hostname,
        ip_address,
        status: "pending",
        last_seen_at: None,
    })
    .await?;

    let token = str::random(48);
    let token_hash = hash::make(&token).await?;

    create!(NodeCredential {
        node_id: node.id,
        kind: "bootstrap_token",
        name: Some("Bootstrap token".to_owned()),
        secret_hash: Some(token_hash.as_str().to_owned()),
        public_key: None,
        fingerprint: None,
        status: "active",
        expires_at: None,
        revoked_at: None,
        last_used_at: None,
    })
    .await?;

    audit::record(None, "nodes.registered", &format!("Node '{name}' registered")).await?;

    console.success(format!("Node {name} registered."));
    console.info(format!("Bootstrap token (shown once): {token}"));
    console.line("Pass this token to veehost-agent with --node and --token on first start.");

    Ok(())
}
