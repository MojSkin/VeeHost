use laravel::console::{Console, command};
use laravel::hash;
use laravel::model::create;
use laravel::str;

use crate::models::Node;

/// Register a server node and print its agent token. The token is shown once and stored hashed.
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

    let token = str::random(48);
    let token_hash = hash::make(&token).await?;

    create!(Node {
        name: &name,
        hostname,
        ip_address,
        token_hash: Some(token_hash.as_str().to_owned()),
        status: "pending",
        last_seen_at: None,
    })
    .await?;

    console.success(format!("Node {name} registered."));
    console.info(format!("Agent token (shown once): {token}"));
    console.line("Pass this token to veehost-agent with --node and --token.");

    Ok(())
}
