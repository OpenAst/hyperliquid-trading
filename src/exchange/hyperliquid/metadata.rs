use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct PerpMetaResponse {
    pub universe: Vec<PerpAsset>,
}

#[derive(Debug, Deserialize)]
pub struct PerpAsset {
    pub name: String,

    #[serde(rename = "szDecimals")]
    pub sz_decimals: u32,
}

#[derive(Debug, PartialEq, Eq)]
pub struct PerpPrecision {
    pub price_decimals: u32,
    pub quantity_decimals: u32,
}

pub async fn fetch_perp_metadata(
) -> Result<PerpMetaResponse, Box<dyn std::error::Error + Send + Sync>> {
    let client = reqwest::Client::new();

    let response = client
        .post("https://api.hyperliquid.xyz/info")
        .json(&serde_json::json!({
            "type": "meta"
        }))
        .send()
        .await?
        .error_for_status()?;

    let metadata = response.json::<PerpMetaResponse>().await?;

    Ok(metadata)
}

pub fn find_perp_asset<'a>(metadata: &'a PerpMetaResponse, coin: &str) -> Option<&'a PerpAsset> {
    metadata.universe.iter().find(|asset| asset.name == coin)
}

pub fn get_perp_precision(asset: &PerpAsset) -> Option<PerpPrecision> {
    let price_decimals = 6u32.checked_sub(asset.sz_decimals)?;

    Some(PerpPrecision {
        price_decimals,
        quantity_decimals: asset.sz_decimals,
    })
}
