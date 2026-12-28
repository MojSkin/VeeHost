use laravel::console::{Console, command};

/// Generate a new Ed25519 signing key for the control plane. Set the seed as AGENT_SIGNING_KEY.
#[command("veehost:agent-key")]
pub async fn agent_key(console: &mut Console) -> laravel::Result<()> {
    let (seed, public_key) =
        veehost_protocol::generate_keypair().map_err(|_| laravel::abort_with(500, "Could not generate a key."))?;

    console.success("New agent signing key generated.");
    console.info(format!("AGENT_SIGNING_KEY={seed}"));
    console.line(format!("Public key (agents receive this on enrollment): {public_key}"));
    console.line("Keep the seed secret. Rotating it changes the key agents verify jobs with.");

    Ok(())
}
