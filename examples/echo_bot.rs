use awapi_client::{AwapiClient, AwapiEvent};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let base_url =
        std::env::var("AWAPI_URL").unwrap_or_else(|_| "http://localhost:8080".to_string());
    let token = std::env::var("AWAPI_TOKEN").expect("set AWAPI_TOKEN env var");

    let client = AwapiClient::new(base_url, token)?;
    let health = client.health().await?;
    println!("Connected to awapi-server {} ({})", health.version, health.status);

    let mut events = client.subscribe();
    while let Some(event) = events.next().await {
        match event? {
            AwapiEvent::Message(msg) if !msg.from_me => {
                if msg.text() == Some("!ping") {
                    msg.react(&client, "🏓").await?;
                    msg.reply(&client, "pong!").await?;
                    msg.mark_read(&client).await?;
                }
            }
            AwapiEvent::Call(call) if call.action == "offer" => {
                println!("Rejecting incoming call {} from {}", call.call_id, call.from_jid);
                call.reject(&client).await?;
            }
            AwapiEvent::SessionStatus { state, qr_code, .. } => {
                println!("Session state: {state:?}, qr={}", qr_code.is_some());
            }
            AwapiEvent::Lagged { skipped } => {
                eprintln!("Skipped {skipped} events");
            }
            _ => {}
        }
    }

    Ok(())
}
