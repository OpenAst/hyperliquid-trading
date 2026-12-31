use super::market_data::CandleSnapshot;
use super::market_data::L2BookResponse;

pub async fn fetch_l2_book(coin: &str) -> Result<L2BookResponse, Box<dyn std::error::Error>> {
    let client = reqwest::Client::new();

    let response = client
        .post("https://api.hyperliquid.xyz/info")
        .json(&serde_json::json!({
          "type": "l2Book",
          "coin": coin
        }))
        .send()
        .await?;
    let response = response.error_for_status()?;

    let book = response.json::<L2BookResponse>().await?;

    Ok(book)
}

pub async fn fetch_candles(
    coin: &str,
    interval: &str,
    start_time: u64,
    end_time: u64,
) -> Result<Vec<CandleSnapshot>, Box<dyn std::error::Error + Send + Sync>> {
    let client = reqwest::Client::new();

    let response = client
        .post("https://api.hyperliquid.xyz/info")
        .json(&serde_json::json!({
          "type": "candleSnapshot",
          "req": {
            "coin": coin,
            "interval": interval,
            "startTime": start_time,
            "endTime": end_time
          }
        }))
        .send()
        .await?;

    let response = response.error_for_status()?;

    let candles = response.json::<Vec<CandleSnapshot>>().await?;

    Ok(candles)
}
