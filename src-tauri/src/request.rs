pub use neotieba_core::request::{
    fetch_image, fetch_media_image, http_request, set_image_proxy, RequestSchema, ResponseData,
};

#[tauri::command]
pub async fn test_connection(proxy_url: Option<String>) -> Result<u16, String> {
    neotieba_core::request::test_connection(proxy_url).await
}
