use super::{fetch_all_v2_results, render_body, resolve_space_id, v2_list_envelope, web_url};
use crate::client::{ApiClient, Service};
use crate::filter;
use crate::http_utils::encode_path_segment;
use crate::response::{require_field, require_u64};
use anyhow::{Context, Result};
use serde::Deserialize;
use serde_json::{Value, json};

/// A page with its body, the address people open it at, and its version, the
/// one an update's `--base-version` names.
pub async fn get_page(page_id: &str, as_markdown: bool, client: &ApiClient) -> Result<Value> {
    let mut data = read_page(page_id, client).await?;
    let url = web_url(&data["_links"], &data["_links"]["webui"]);
    filter::apply(&mut data, client.config());
    render_body(&mut data, as_markdown);
    if let Some(url) = url {
        data["url"] = url.into();
    }
    Ok(data)
}

/// A page as Confluence returns it, its body in storage format.
async fn read_page(page_id: &str, client: &ApiClient) -> Result<Value> {
    let url = format!("/wiki/api/v2/pages/{}", encode_path_segment(page_id));

    let request = client
        .get(Service::Confluence, &url)
        .await?
        .header("Accept", "application/json")
        .query(&[("body-format", "storage"), ("include-version", "true")]);
    let response = client.execute("get page", request).await?;

    response.json().await.map_err(Into::into)
}

/// The page's direct children in the content tree: pages, folders,
/// whiteboards, databases and embeds, each carrying its `type`.
pub async fn get_page_children(page_id: &str, client: &ApiClient) -> Result<Value> {
    let path = format!(
        "/wiki/api/v2/pages/{}/direct-children",
        encode_path_segment(page_id)
    );
    let items = fetch_all_v2_results(client, "get page children", &path, &[]).await?;
    Ok(v2_list_envelope(items, client))
}

pub async fn create_page(
    space_key: &str,
    title: &str,
    content: &str,
    parent_id: Option<&str>,
    client: &ApiClient,
) -> Result<Value> {
    // Resolve the space key to its numeric id via the shared helper (also used
    // by the `space` discovery commands).
    let space_id = resolve_space_id(space_key, client).await?;

    let url = "/wiki/api/v2/pages";

    let mut body = json!({
        "spaceId": space_id,
        "title": title,
        "body": {
            "representation": "storage",
            "value": content
        }
    });
    // `parentId` nests the new page under an existing page; omitting it creates
    // the page at the space root.
    if let Some(parent) = parent_id {
        body["parentId"] = json!(parent);
    }

    let request = client
        .post(Service::Confluence, url)
        .await?
        .header("Content-Type", "application/json")
        .json(&body);
    let response = client.execute("create page", request).await?;

    let data: Value = response.json().await?;
    // `id` is the part the contract promises and the only one a follow-up
    // command needs, so it is the only one required. `title` and `url` ride
    // along because a create is where a caller learns what the page was
    // actually named and where people open it — and only where the response
    // said so: reporting `null` would say the page has no title, which a body
    // that carried no title never said.
    let mut created = json!({ "id": require_field(&data, "/id", "create page")? });
    if let Some(title) = data.get("title").filter(|t| !t.is_null()) {
        created["title"] = title.clone();
    }
    if let Some(url) = web_url(&data["_links"], &data["_links"]["webui"]) {
        created["url"] = url.into();
    }
    Ok(created)
}

/// Replace a page's title and body.
///
/// `base_version` is the version the new content was derived from. The update
/// claims the version after it, so Confluence refuses the write with a 409 when
/// someone else saved in between.
pub async fn update_page(
    page_id: &str,
    title: &str,
    content: &str,
    parent_id: Option<&str>,
    base_version: u64,
    client: &ApiClient,
) -> Result<Value> {
    let url = format!("/wiki/api/v2/pages/{}", encode_path_segment(page_id));
    let next_version = base_version
        .checked_add(1)
        .ok_or_else(|| anyhow::anyhow!("page version {base_version} has no successor"))?;

    // `status: "current"` is part of the v2 update contract and keeps the page
    // published; this CLI only edits live pages, so it is always "current".
    let mut body = json!({
        "id": page_id,
        "status": "current",
        "title": title,
        "body": {
            "representation": "storage",
            "value": content
        },
        "version": {
            "number": next_version
        }
    });
    // `parentId` re-parents the page when supplied. The v2 PUT preserves the
    // page's existing parent when the field is omitted, so a plain update never
    // detaches a child page.
    if let Some(parent) = parent_id {
        body["parentId"] = json!(parent);
    }

    let request = client
        .put(Service::Confluence, &url)
        .await?
        .header("Content-Type", "application/json")
        .json(&body);
    let response = client.execute("update page", request).await?;

    let data: Value = response.json().await?;
    Ok(json!({
        "id": require_field(&data, "/id", "update page")?,
        "version": { "number": require_u64(&data, "/version/number", "update page")? },
    }))
}

/// One replacement in a page's storage body.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PageEdit {
    pub old: String,
    pub new: String,
}

impl PageEdit {
    /// `body` with `old` replaced. Refused unless `old` names one place, since
    /// nothing else tells which of several was meant.
    fn apply(&self, body: &str) -> Result<String> {
        let Some(first) = self.old.chars().next() else {
            anyhow::bail!("`old` is empty");
        };
        let Some(start) = body.find(&self.old) else {
            anyhow::bail!("`old` is not in the page's storage format");
        };
        if body[start + first.len_utf8()..].contains(&self.old) {
            anyhow::bail!("`old` is in the page more than once; include more of what surrounds it");
        }
        let end = start + self.old.len();
        Ok(format!("{}{}{}", &body[..start], self.new, &body[end..]))
    }
}

/// Replace text in a page's storage body and leave everything else on the page
/// as it is. The edits apply in order and are saved as one version, or not at
/// all.
pub async fn edit_page(page_id: &str, edits: &[PageEdit], client: &ApiClient) -> Result<Value> {
    if edits.is_empty() {
        anyhow::bail!("Failed to edit page: no edits given");
    }
    let page = read_page(page_id, client).await?;
    let text = |pointer| match require_field(&page, pointer, "get page")? {
        Value::String(text) => Ok(text),
        other => anyhow::bail!("get page succeeded but its '{pointer}' was not a string: {other}"),
    };
    let title = text("/title")?;
    let version = require_u64(&page, "/version/number", "get page")?;
    let mut body = text("/body/storage/value")?;
    for (index, edit) in edits.iter().enumerate() {
        body = edit.apply(&body).with_context(|| {
            format!("Failed to edit page: edit {} of {}", index + 1, edits.len())
        })?;
    }
    update_page(page_id, &title, &body, None, version, client).await
}

/// Move a page to the Confluence trash (v2 `DELETE` is recoverable, unlike
/// Jira issue deletion). Still a whole-resource destruction, so the CLI layer
/// requires an explicit `--yes`.
pub async fn delete_page(page_id: &str, client: &ApiClient) -> Result<Value> {
    let url = format!("/wiki/api/v2/pages/{}", encode_path_segment(page_id));

    let request = client.delete(Service::Confluence, &url).await?;
    client.execute("delete page", request).await?;

    Ok(json!({}))
}
