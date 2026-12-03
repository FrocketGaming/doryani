//! The official trade site: its league list, and opening a search in the player's browser.

use tauri::AppHandle;

/// The Path of Exile 2 leagues the trade site lists, in its order. Asked for when the trade
/// search panel opens; without the network the panel takes a typed name.
#[tauri::command]
pub async fn trade_leagues() -> Result<Vec<String>, String> {
    let resp = reqwest::Client::builder()
        .user_agent(concat!("Doryani/", env!("CARGO_PKG_VERSION")))
        .timeout(std::time::Duration::from_secs(10))
        .build()
        .map_err(|e| e.to_string())?
        .get("https://www.pathofexile.com/api/trade2/data/leagues")
        .send()
        .await
        .map_err(|e| format!("Couldn't reach the trade site: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("The trade site answered {}.", resp.status()));
    }
    let body: serde_json::Value = serde_json::from_str(&resp.text().await.map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let leagues: Vec<String> = body["result"]
        .as_array()
        .map(|list| list.iter().filter(|l| l["realm"] == "poe2").filter_map(|l| l["id"].as_str().map(str::to_owned)).collect())
        .unwrap_or_default();
    if leagues.is_empty() {
        return Err("The trade site listed no leagues.".into());
    }
    Ok(leagues)
}

/// Open a trade search in the player's browser. Only links pob-core's `trade_url` makes.
#[tauri::command]
pub fn open_trade(app: AppHandle, url: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    if !pob_core::trade::is_search_url(&url) {
        return Err("That isn't a trade site search.".into());
    }
    app.opener().open_url(url, None::<&str>).map_err(|e| format!("Couldn't open the browser: {e}"))
}
