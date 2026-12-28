use laravel::console::{Console, command};
use laravel::hash;
use laravel::model::{create, update};
use laravel::str;

use crate::models::{Node, NodeCredential};
use crate::support::audit;

async fn active_for_node(node_id: u64) -> laravel::Result<Vec<NodeCredential>> {
    NodeCredential::query()
        .filter(NodeCredential::node_id.eq(node_id) & NodeCredential::status.eq("active"))
        .get()
        .await
}

async fn revoke_all(credentials: Vec<NodeCredential>) -> laravel::Result<()> {
    for mut credential in credentials {
        update!(credential {
            status: "revoked",
            revoked_at: Some(laravel::now()),
        })
        .await?;
    }

    Ok(())
}

/// Revoke every active credential of a node and print a new one-time bootstrap token.
/// The current agent stops authenticating until it enrolls again with the new token.
#[command("veehost:rotate-node-token")]
pub async fn rotate_node_token(
    /// The name of the node.
    name: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let name = name.trim().to_owned();
    let Some(node) = Node::query().filter(Node::name.eq(&name)).first().await? else {
        console.error(format!("No node named {name} exists."));

        return Ok(());
    };

    revoke_all(active_for_node(node.id).await?).await?;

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

    audit::record(
        None,
        "nodes.credentials_rotated",
        &format!("Credentials rotated for node '{name}'"),
    )
    .await?;

    console.success(format!("All credentials for node {name} were revoked."));
    console.info(format!("New bootstrap token (shown once): {token}"));

    Ok(())
}

/// Revoke every active credential of a node without issuing a new token.
#[command("veehost:revoke-node-credentials")]
pub async fn revoke_node_credentials(
    /// The name of the node.
    name: String,
    console: &mut Console,
) -> laravel::Result<()> {
    let name = name.trim().to_owned();
    let Some(node) = Node::query().filter(Node::name.eq(&name)).first().await? else {
        console.error(format!("No node named {name} exists."));

        return Ok(());
    };

    revoke_all(active_for_node(node.id).await?).await?;

    audit::record(
        None,
        "nodes.credentials_revoked",
        &format!("Credentials revoked for node '{name}'"),
    )
    .await?;

    console.success(format!("All credentials for node {name} were revoked."));

    Ok(())
}
