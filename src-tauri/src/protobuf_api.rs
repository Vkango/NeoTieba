use serde_json::Value;

#[tauri::command]
pub async fn protobuf_call(
    endpoint: String,
    request: Value,
    proxy_url: Option<String>,
    bduss: Option<String>,
    stoken: Option<String>,
) -> Result<Value, String> {
    neotieba_core::protobuf_api::protobuf_call(endpoint, request, proxy_url, bduss, stoken).await
}
