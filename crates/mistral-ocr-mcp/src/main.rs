mod input;
mod ocr;

use ocr::Ocr;
use rmcp::{ServiceExt, transport::stdio};
use std::env::var;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .with_writer(std::io::stderr)
        .init();
    let key =
        var("MISTRAL_API_KEY").inspect_err(|err| tracing::error!(?err, "error loading API key"))?;
    let ocr = Ocr::new(&key)?;
    let service = ocr.serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
