use laravel::console::{Console, command};

use crate::seeders;

/// Seed the Soklenn demo shop idempotently.
#[command("soklenn:seed")]
async fn seed_soklenn(console: &mut Console) -> laravel::Result<()> {
    seeders::soklenn().await?;
    console.success("Soklenn seeded.");

    Ok(())
}
