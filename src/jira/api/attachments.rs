use crate::client::{ApiClient, Service};
use crate::http_utils::{encode_path_segment, save_body};
use anyhow::Result;
use serde_json::Value;
use std::path::Path;

/// Download an attachment's content to `file`.
pub async fn download_attachment(
    attachment_id: &str,
    file: &Path,
    client: &ApiClient,
) -> Result<Value> {
    let path = format!(
        "/rest/api/3/attachment/content/{}",
        encode_path_segment(attachment_id)
    );
    let request = client
        .get(Service::Jira, &path)
        .await?
        // Jira then answers with the content itself rather than a redirect.
        .query(&[("redirect", "false")]);
    let response = client.execute("download attachment", request).await?;
    save_body(response, file).await
}
