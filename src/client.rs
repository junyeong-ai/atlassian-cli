use crate::auth::{AuthMethod, AuthStrategy, MissingCredentials};
use crate::config::Config;
use anyhow::{Context, Result};
use reqwest::StatusCode;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

pub(crate) const ATLASSIAN_PROXY_BASE: &str = "https://api.atlassian.com";

/// Maximum automatic retries after a rate-limit response.
const MAX_RATE_LIMIT_RETRIES: u32 = 3;

/// Longer server-requested waits are returned to the caller as rate limits.
const RATE_LIMIT_DELAY_CAP: Duration = Duration::from_secs(60);

/// Base delay of the exponential backoff after a 429, doubling per attempt
/// (2s, 4s, 8s) as Atlassian's rate-limiting guidance describes. That
/// guidance treats `Retry-After` as the minimum, so a longer one prevails.
const RATE_LIMIT_BACKOFF_BASE: Duration = Duration::from_secs(2);

/// Up to this fraction of each wait is added at random, so clients limited
/// together do not retry together.
const RATE_LIMIT_JITTER: f64 = 0.3;

const NON_IDEMPOTENT_HINT: &str = "not retried automatically because repeating this request \
    could apply it twice; check whether it took effect before sending it again";

pub(crate) const UNREPLAYABLE_BODY_HINT: &str = "not retried automatically because the request \
    body cannot be resent; wait before sending it again";

const WAIT_OVER_CAP_HINT: &str = "Retry-After exceeds the 60-second automatic wait limit; wait \
    for the server's requested interval before trying again";

/// A non-2xx response from the Atlassian API.
///
/// Every API call surfaces failures through this type (via
/// [`ApiClient::execute`]) so the CLI layer can map the status to an exit
/// code and a structured error object. `Display` renders the canonical
/// `Failed to {operation} ({status}): {body}` message.
#[derive(Debug)]
pub struct ApiError {
    pub operation: String,
    pub status: StatusCode,
    pub body: String,
    /// Actionable remediation for failures whose cause is invisible in the
    /// server response (e.g. a scoped token used with basic auth). Surfaced
    /// as a discrete field in the CLI's structured error output.
    pub hint: Option<&'static str>,
    /// The wait a 429's `Retry-After` asked for.
    pub retry_after: Option<Duration>,
    /// A 429's `RateLimit-Reason`, naming the limit that was reached.
    pub rate_limit_reason: Option<String>,
}

/// The most of a non-JSON error body a message carries: enough for any error
/// Atlassian words in text, short of a whole HTML error page.
///
/// An HTML page stays markup rather than being rendered to text. Atlassian's
/// IP-allowlist refusal states its cause only in a `<meta>` tag whose
/// attributes are separated by U+00A0, which an HTML parser reads as part of
/// the tag name, so rendering drops the one sentence that says what happened.
const ERROR_TEXT_LIMIT: usize = 1000;

impl ApiError {
    /// The error body when Atlassian answered with JSON, which the CLI reports
    /// as structured `details` rather than inside the message.
    pub fn details(&self) -> Option<serde_json::Value> {
        serde_json::from_str::<serde_json::Value>(&self.body)
            .ok()
            .filter(|details| details.is_object() || details.is_array())
    }
}

impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Failed to {} ({})", self.operation, self.status)?;
        let text = self.body.trim();
        if text.is_empty() || self.details().is_some() {
            return Ok(());
        }
        match text.char_indices().nth(ERROR_TEXT_LIMIT) {
            Some((cut, _)) => {
                let omitted = text[cut..].chars().count();
                write!(f, ": {}… ({omitted} more characters)", &text[..cut])
            }
            None => write!(f, ": {text}"),
        }
    }
}

impl std::error::Error for ApiError {}

/// The wait `Retry-After` asks for, in either of its forms.
fn retry_after(headers: &reqwest::header::HeaderMap, now: SystemTime) -> Option<Duration> {
    let value = headers
        .get(reqwest::header::RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim();
    if !value.is_empty() && value.bytes().all(|byte| byte.is_ascii_digit()) {
        Some(
            value
                .parse::<u64>()
                .map(Duration::from_secs)
                .unwrap_or(Duration::MAX),
        )
    } else {
        httpdate::parse_http_date(value)
            .ok()
            .map(|deadline| deadline.duration_since(now).unwrap_or_default())
    }
}

/// The longer of `Retry-After` and the exponential backoff for this attempt.
/// `None` means the server requires a longer wait than automatic retries allow.
fn rate_limit_delay(
    headers: &reqwest::header::HeaderMap,
    attempt: u32,
    backoff_base: Duration,
    now: SystemTime,
) -> Option<Duration> {
    let backoff = backoff_base * 2u32.saturating_pow(attempt);
    let delay = retry_after(headers, now).map_or(backoff, |requested| requested.max(backoff));
    (delay <= RATE_LIMIT_DELAY_CAP).then_some(delay)
}

/// Borrow everything after the authority of an absolute URL — path, query and
/// fragment. `None` when the input carries no scheme or stops at the authority.
///
/// This is RFC 3986's own rule rather than an approximation of it: a scheme
/// cannot contain `:` or `/`, so the first `://` is the scheme separator, and
/// the authority runs to the first `/`, `?` or `#` that follows. A test pins
/// that agreement against the `url` crate.
///
/// The result borrows from the input so a pagination cursor survives byte for
/// byte. Round-tripping through a URL type instead would rewrite it — `url`
/// removes dot segments, turning `/a/./b` into `/a/b` — and a cursor is opaque
/// server state that must come back exactly as it was handed out.
pub(crate) fn extract_path_and_query(url: &str) -> Option<&str> {
    let after_scheme = url.find("://").map(|i| &url[i + 3..])?;
    let boundary = after_scheme.find(['/', '?', '#'])?;
    Some(&after_scheme[boundary..])
}

/// Build a request URL through the Atlassian proxy host. Shared by every
/// auth method that routes through `api.atlassian.com/ex/...` (scoped_token,
/// service_account, oauth) — the format is dictated by Atlassian, so the same
/// builder serves every variant.
pub(crate) fn proxy_url(service: Service, cloud_id: &str, path: &str) -> String {
    // Separator written here for the same reason as `BasicStrategy::build_url`:
    // `path` may only land in the path, never reach the authority.
    format!(
        "{}/ex/{}/{}/{}",
        ATLASSIAN_PROXY_BASE,
        service.path_segment(),
        cloud_id,
        path.strip_prefix('/').unwrap_or(path)
    )
}

#[derive(Debug, Clone, Copy)]
pub enum Service {
    Jira,
    Confluence,
}

impl Service {
    pub(crate) fn path_segment(self) -> &'static str {
        match self {
            Service::Jira => "jira",
            Service::Confluence => "confluence",
        }
    }
}

/// The HTTP client for every Atlassian and OAuth request.
#[expect(
    clippy::disallowed_methods,
    reason = "the one place the Atlassian client policy is built"
)]
pub fn http_client(timeout: Duration) -> Result<reqwest::Client> {
    let builder = reqwest::Client::builder()
        .timeout(timeout)
        .connect_timeout(Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none());
    // Tests reach only loopback mock servers, which an inherited HTTP(S)_PROXY would intercept.
    #[cfg(test)]
    let builder = builder.no_proxy();
    builder.build().context("Failed to create HTTP client")
}

pub struct ApiClient {
    http: reqwest::Client,
    strategy: Arc<dyn AuthStrategy>,
    config: Config,
    rate_limit_backoff: Duration,
}

impl ApiClient {
    /// Build a client from a validated `Config`.
    /// May make outbound calls (initial token, cloud_id discovery, token-store reads)
    /// — fails fast on bad credentials.
    pub async fn new(config: Config) -> Result<Self> {
        let auth_config = config
            .auth
            .clone()
            .ok_or_else(|| MissingCredentials("Authentication not configured".into()))?;

        let http = http_client(Duration::from_millis(config.performance.request_timeout_ms))?;

        let strategy: Arc<dyn AuthStrategy> = auth_config
            .into_strategy_with_timeout(
                config.domain.as_deref(),
                &config.profile,
                &http,
                Duration::from_millis(config.performance.request_timeout_ms),
            )
            .await?
            .into();

        Ok(Self {
            http,
            strategy,
            config,
            rate_limit_backoff: RATE_LIMIT_BACKOFF_BASE,
        })
    }

    #[cfg(test)]
    pub(crate) fn new_with_strategy(strategy: Arc<dyn AuthStrategy>, config: Config) -> Self {
        let http = http_client(Duration::from_millis(config.performance.request_timeout_ms))
            .expect("test HTTP client builds");
        // The retry path runs without waiting; `rate_limit_delay`'s own tests
        // hold the delays a real client takes.
        Self {
            http,
            strategy,
            config,
            rate_limit_backoff: Duration::ZERO,
        }
    }

    async fn request(
        &self,
        method: reqwest::Method,
        service: Service,
        path: &str,
    ) -> Result<reqwest::RequestBuilder> {
        let url = self.strategy.build_url(service, path);
        let header = sensitive_authorization(self.strategy.authorization(&self.http).await?)?;
        Ok(self
            .http
            .request(method, url)
            .header(reqwest::header::AUTHORIZATION, header))
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Access the underlying strategy for diagnostics / introspection.
    pub fn strategy(&self) -> &dyn AuthStrategy {
        self.strategy.as_ref()
    }

    pub fn cloud_id(&self) -> Option<&str> {
        self.strategy.cloud_id()
    }

    pub async fn get(&self, service: Service, path: &str) -> Result<reqwest::RequestBuilder> {
        self.request(reqwest::Method::GET, service, path).await
    }

    pub async fn post(&self, service: Service, path: &str) -> Result<reqwest::RequestBuilder> {
        self.request(reqwest::Method::POST, service, path).await
    }

    pub async fn put(&self, service: Service, path: &str) -> Result<reqwest::RequestBuilder> {
        self.request(reqwest::Method::PUT, service, path).await
    }

    pub async fn delete(&self, service: Service, path: &str) -> Result<reqwest::RequestBuilder> {
        self.request(reqwest::Method::DELETE, service, path).await
    }

    /// Send a prepared request and convert any non-2xx response into a typed
    /// [`ApiError`] named after `operation`.
    ///
    /// A 429 is retried only when the method makes the request idempotent, as
    /// Atlassian's rate-limiting guidance requires: it does not promise that a
    /// rate-limited request went unprocessed, so repeating a POST could apply
    /// it twice. Idempotent POSTs go through
    /// [`execute_idempotent`](Self::execute_idempotent).
    /// Other failures, 5xx included, are never retried. Each wait is the
    /// longer of `Retry-After` and the backoff, with jitter added, and each
    /// retry re-derives the `Authorization` header because the wait can cross
    /// a token's refresh threshold. Streaming bodies (multipart uploads) cannot be cloned and are
    /// sent once.
    pub async fn execute(
        &self,
        operation: &str,
        request: reqwest::RequestBuilder,
    ) -> Result<reqwest::Response> {
        let request = request.build()?;
        let idempotent = request.method().is_idempotent();
        self.send(operation, request, idempotent, StatusCode::is_success)
            .await
    }

    /// [`execute`](Self::execute) for a POST that is safe to repeat after a
    /// 429: a read such as a JQL search, or a write that sets a state rather
    /// than adding to one, such as moving issues to a sprint.
    pub async fn execute_idempotent(
        &self,
        operation: &str,
        request: reqwest::RequestBuilder,
    ) -> Result<reqwest::Response> {
        self.send(operation, request.build()?, true, StatusCode::is_success)
            .await
    }

    /// [`execute`](Self::execute) for a file's content, which Confluence serves
    /// by redirecting to its media host. That address is signed, so it is
    /// requested without this client's credential: the host is one a response
    /// named, and the credential would be reusable there.
    pub async fn execute_download(
        &self,
        operation: &str,
        request: reqwest::RequestBuilder,
    ) -> Result<reqwest::Response> {
        let answer = self
            .send(operation, request.build()?, true, |status| {
                status.is_success() || status.is_redirection()
            })
            .await?;
        if answer.status().is_success() {
            return Ok(answer);
        }
        let address = answer
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|location| location.to_str().ok())
            .and_then(|location| answer.url().join(location).ok())
            .ok_or_else(|| anyhow::anyhow!("Failed to {operation}: the redirect had no address"))?;
        // The address holds its signature, so no error may carry it.
        let content = self
            .http
            .get(address)
            .send()
            .await
            .map_err(reqwest::Error::without_url)?;
        let status = content.status();
        if status.is_success() {
            return Ok(content);
        }
        Err(ApiError {
            operation: operation.to_string(),
            status,
            body: content.text().await.unwrap_or_default(),
            hint: None,
            retry_after: None,
            rate_limit_reason: None,
        }
        .into())
    }

    async fn send(
        &self,
        operation: &str,
        mut request: reqwest::Request,
        idempotent: bool,
        accepts: fn(&StatusCode) -> bool,
    ) -> Result<reqwest::Response> {
        let mut attempt: u32 = 0;
        loop {
            let retry = if idempotent {
                request.try_clone()
            } else {
                None
            };
            let replayable = retry.is_some();
            let response = self.http.execute(request).await?;
            let status = response.status();
            if accepts(&status) {
                return Ok(response);
            }
            let rate_limited = status == StatusCode::TOO_MANY_REQUESTS;
            let delay = rate_limit_delay(
                response.headers(),
                attempt,
                self.rate_limit_backoff,
                SystemTime::now(),
            );
            if rate_limited
                && attempt < MAX_RATE_LIMIT_RETRIES
                && let Some(delay) = delay
                && let Some(mut next) = retry
            {
                let wait = delay.mul_f64(1.0 + RATE_LIMIT_JITTER * fastrand::f64());
                tracing::warn!(
                    operation,
                    attempt = attempt + 1,
                    delay_ms = wait.as_millis() as u64,
                    "rate limited (429), retrying"
                );
                tokio::time::sleep(wait).await;
                let authorization = self.strategy.authorization(&self.http).await?;
                next.headers_mut().insert(
                    reqwest::header::AUTHORIZATION,
                    sensitive_authorization(authorization)?,
                );
                request = next;
                attempt += 1;
                continue;
            }
            let (retry_after, rate_limit_reason) = if rate_limited {
                let headers = response.headers();
                (
                    retry_after(headers, SystemTime::now()),
                    headers
                        .get("RateLimit-Reason")
                        .and_then(|value| value.to_str().ok())
                        .map(str::to_string),
                )
            } else {
                (None, None)
            };
            let hint = match (rate_limited, idempotent, replayable, delay) {
                (true, false, _, _) => Some(NON_IDEMPOTENT_HINT),
                (true, true, false, _) => Some(UNREPLAYABLE_BODY_HINT),
                (true, true, true, None) => Some(WAIT_OVER_CAP_HINT),
                _ => self.error_hint(status),
            };
            let body = response.text().await.unwrap_or_default();
            return Err(ApiError {
                operation: operation.to_string(),
                status,
                body,
                hint,
                retry_after,
                rate_limit_reason,
            }
            .into());
        }
    }

    /// Remediation hint for failures whose cause the server response does not
    /// explain. An API token rejected for the wrong host produces a bare 401
    /// naming neither the token shape nor the host, and each of the two
    /// token-based methods accepts exactly the shape the other refuses.
    fn error_hint(&self, status: StatusCode) -> Option<&'static str> {
        if status != StatusCode::UNAUTHORIZED {
            return None;
        }
        match self.strategy.method() {
            AuthMethod::Basic => Some(
                "the token was rejected — verify it is valid and not expired, and note that \
                 the site host accepts only a classic (unscoped) API token: a token carrying \
                 scopes needs method = \"scoped_token\"",
            ),
            AuthMethod::ScopedToken => Some(
                "the token was rejected — the gateway answers 401 for an expired token, for a \
                 classic (unscoped) one (which needs method = \"basic\"), and for a token whose \
                 scopes do not cover this endpoint; a token missing only a scope still works \
                 elsewhere, so check its scopes before replacing it",
            ),
            AuthMethod::ServiceAccount | AuthMethod::OAuth => None,
        }
    }
}

fn sensitive_authorization(value: String) -> Result<reqwest::header::HeaderValue> {
    let mut header = reqwest::header::HeaderValue::from_str(&value)
        .context("Authorization header is not a valid header value")?;
    header.set_sensitive(true);
    Ok(header)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::AuthConfig;

    #[test]
    fn test_extract_path_and_query() {
        assert_eq!(
            extract_path_and_query("https://example.com/a/b?x=1"),
            Some("/a/b?x=1")
        );
        assert_eq!(extract_path_and_query("http://host/path"), Some("/path"));
        assert_eq!(extract_path_and_query("https://only-host.com"), None);
        assert_eq!(extract_path_and_query("not-a-url"), None);
        assert_eq!(
            extract_path_and_query("https://host.com?query=foo"),
            Some("?query=foo")
        );
        assert_eq!(
            extract_path_and_query("https://host.com#section"),
            Some("#section")
        );
        assert_eq!(
            extract_path_and_query("https://user@host.com/path"),
            Some("/path")
        );
        // Path-like text inside the query must not shift the host boundary.
        assert_eq!(
            extract_path_and_query("https://host.com/rest/api/3/issue/K-1?redirect=/wiki/foo"),
            Some("/rest/api/3/issue/K-1?redirect=/wiki/foo")
        );
    }

    #[test]
    fn extract_path_and_query_agrees_with_a_reference_url_parser() {
        // Differential check against `url`: the authority boundary must land
        // where a standards implementation puts it. Cursors are compared as
        // written, since `url` normalizes dot segments and this must not.
        for url in [
            "https://site.atlassian.net/wiki/api/v2/spaces?limit=2&cursor=eyJpZCI6MjJ9",
            "https://site.atlassian.net/rest/api/search?cursor=_t_WyJc%3D_h_W10%3D&cql=type=page",
            "https://site.atlassian.net/wiki/rest/api/search?cql=text%20~%20%22a//b%22",
            "https://user@site.atlassian.net/wiki/api/v2/pages?cursor=a%2fb",
            "https://site.atlassian.net:8443/wiki/api/v2/pages?cursor=x",
            "https://site.atlassian.net/a?b=c#frag",
        ] {
            let parsed = reqwest::Url::parse(url).expect("valid url");
            let mut reference = parsed.path().to_string();
            if let Some(q) = parsed.query() {
                reference.push('?');
                reference.push_str(q);
            }
            if let Some(f) = parsed.fragment() {
                reference.push('#');
                reference.push_str(f);
            }
            assert_eq!(
                extract_path_and_query(url),
                Some(reference.as_str()),
                "{url}"
            );
        }
    }

    #[test]
    fn test_service_path_segment() {
        assert_eq!(Service::Jira.path_segment(), "jira");
        assert_eq!(Service::Confluence.path_segment(), "confluence");
    }

    #[test]
    fn rate_limit_delay_waits_the_longer_of_retry_after_and_the_backoff() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(reqwest::header::RETRY_AFTER, "5".parse().unwrap());
        assert_eq!(
            rate_limit_delay(&headers, 0, RATE_LIMIT_BACKOFF_BASE, SystemTime::UNIX_EPOCH),
            Some(Duration::from_secs(5))
        );
        headers.insert(reqwest::header::RETRY_AFTER, "1".parse().unwrap());
        assert_eq!(
            rate_limit_delay(&headers, 2, RATE_LIMIT_BACKOFF_BASE, SystemTime::UNIX_EPOCH),
            Some(RATE_LIMIT_BACKOFF_BASE * 4)
        );
    }

    #[test]
    fn rate_limit_delay_refuses_excessive_retry_after() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(reqwest::header::RETRY_AFTER, "3600".parse().unwrap());
        assert_eq!(
            rate_limit_delay(&headers, 0, RATE_LIMIT_BACKOFF_BASE, SystemTime::UNIX_EPOCH),
            None
        );
        headers.insert(
            reqwest::header::RETRY_AFTER,
            "18446744073709551616".parse().unwrap(),
        );
        assert_eq!(
            rate_limit_delay(&headers, 0, RATE_LIMIT_BACKOFF_BASE, SystemTime::UNIX_EPOCH),
            None
        );
    }

    #[test]
    fn rate_limit_delay_backs_off_exponentially_without_header() {
        let headers = reqwest::header::HeaderMap::new();
        assert_eq!(
            rate_limit_delay(&headers, 0, RATE_LIMIT_BACKOFF_BASE, SystemTime::UNIX_EPOCH),
            Some(RATE_LIMIT_BACKOFF_BASE)
        );
        assert_eq!(
            rate_limit_delay(&headers, 1, RATE_LIMIT_BACKOFF_BASE, SystemTime::UNIX_EPOCH),
            Some(RATE_LIMIT_BACKOFF_BASE * 2)
        );
        assert_eq!(
            rate_limit_delay(&headers, 2, RATE_LIMIT_BACKOFF_BASE, SystemTime::UNIX_EPOCH),
            Some(RATE_LIMIT_BACKOFF_BASE * 4)
        );
    }

    #[test]
    fn rate_limit_delay_honors_http_dates() {
        let deadline = httpdate::parse_http_date("Sat, 17 Oct 2026 08:00:00 GMT").unwrap();
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(
            reqwest::header::RETRY_AFTER,
            httpdate::fmt_http_date(deadline).parse().unwrap(),
        );
        assert_eq!(
            rate_limit_delay(
                &headers,
                0,
                RATE_LIMIT_BACKOFF_BASE,
                deadline - Duration::from_secs(30)
            ),
            Some(Duration::from_secs(30))
        );
        assert_eq!(
            rate_limit_delay(
                &headers,
                0,
                RATE_LIMIT_BACKOFF_BASE,
                deadline + Duration::from_secs(30)
            ),
            Some(RATE_LIMIT_BACKOFF_BASE)
        );
        assert_eq!(
            rate_limit_delay(
                &headers,
                0,
                RATE_LIMIT_BACKOFF_BASE,
                deadline - Duration::from_secs(3600)
            ),
            None
        );
    }

    #[test]
    fn rate_limit_delay_uses_backoff_for_an_invalid_header() {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(reqwest::header::RETRY_AFTER, "invalid".parse().unwrap());
        assert_eq!(
            rate_limit_delay(&headers, 1, RATE_LIMIT_BACKOFF_BASE, SystemTime::UNIX_EPOCH),
            Some(RATE_LIMIT_BACKOFF_BASE * 2)
        );
    }

    #[tokio::test]
    async fn execute_does_not_retry_before_the_server_allows() {
        use crate::test_utils::mock_client;
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/probe"))
            .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "3600"))
            .expect(1)
            .mount(&server)
            .await;
        let client = mock_client(server.uri());
        let request = client.get(Service::Jira, "/probe").await.unwrap();
        let error = client.execute("probe", request).await.unwrap_err();
        let api = error.downcast_ref::<ApiError>().unwrap();
        assert_eq!(api.status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(api.retry_after, Some(Duration::from_secs(3600)));
        assert_eq!(api.hint, Some(WAIT_OVER_CAP_HINT));
    }

    /// A POST may already have been applied when Atlassian answers 429, so it
    /// is returned at once with what the caller needs to decide: how long the
    /// server asked it to wait and which limit it reached.
    #[tokio::test]
    async fn execute_returns_a_rate_limited_write_without_repeating_it() {
        use crate::test_utils::mock_client;
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/probe"))
            .respond_with(
                ResponseTemplate::new(429)
                    .insert_header("Retry-After", "2")
                    .insert_header("RateLimit-Reason", "jira-per-issue-on-write"),
            )
            .expect(1)
            .mount(&server)
            .await;
        let client = mock_client(server.uri());
        let request = client.post(Service::Jira, "/probe").await.unwrap();
        let error = client.execute("probe", request).await.unwrap_err();
        let api = error.downcast_ref::<ApiError>().unwrap();
        assert_eq!(api.status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(api.retry_after, Some(Duration::from_secs(2)));
        assert_eq!(
            api.rate_limit_reason.as_deref(),
            Some("jira-per-issue-on-write")
        );
        assert_eq!(api.hint, Some(NON_IDEMPOTENT_HINT));
    }

    #[tokio::test]
    async fn requests_redact_authorization_from_debug_output() {
        let client = crate::test_utils::mock_client("http://127.0.0.1");
        let request = client
            .get(Service::Jira, "/probe")
            .await
            .unwrap()
            .build()
            .unwrap();
        assert!(request.headers()[reqwest::header::AUTHORIZATION].is_sensitive());
        assert!(!format!("{request:?}").contains("test-token"));
    }

    #[tokio::test]
    async fn execute_does_not_follow_redirects() {
        use crate::test_utils::mock_client;
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/probe"))
            .respond_with(
                ResponseTemplate::new(307)
                    .insert_header("Location", format!("{}/redirected", server.uri())),
            )
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(path("/redirected"))
            .respond_with(ResponseTemplate::new(200))
            .expect(0)
            .mount(&server)
            .await;
        let client = mock_client(server.uri());
        let request = client.post(Service::Jira, "/probe").await.unwrap();
        let error = client.execute("probe", request).await.unwrap_err();
        assert_eq!(
            error.downcast_ref::<ApiError>().unwrap().status.as_u16(),
            307
        );
    }

    #[tokio::test]
    async fn execute_retries_429_then_succeeds() {
        use crate::test_utils::mock_client;
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/probe"))
            .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "0"))
            .up_to_n_times(1)
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/probe"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({"ok": true})))
            .expect(1)
            .mount(&server)
            .await;

        let client = mock_client(server.uri());
        let request = client.get(Service::Jira, "/probe").await.unwrap();
        let response = client.execute("probe", request).await.unwrap();
        assert_eq!(response.status(), 200);
    }

    #[tokio::test]
    async fn execute_surfaces_429_after_retries_exhausted() {
        use crate::test_utils::mock_client;
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/probe"))
            .respond_with(
                ResponseTemplate::new(429)
                    .insert_header("Retry-After", "0")
                    .set_body_string("budget exhausted"),
            )
            .expect(1 + MAX_RATE_LIMIT_RETRIES as u64)
            .mount(&server)
            .await;

        let client = mock_client(server.uri());
        let request = client.get(Service::Jira, "/probe").await.unwrap();
        let err = client.execute("probe", request).await.unwrap_err();
        let api_err = err.downcast_ref::<ApiError>().expect("typed ApiError");
        assert_eq!(api_err.status, StatusCode::TOO_MANY_REQUESTS);
        assert_eq!(api_err.operation, "probe");
        assert!(err.to_string().contains("Failed to probe (429"));
        assert!(err.to_string().contains("budget exhausted"));
    }

    #[tokio::test]
    async fn execute_rederives_authorization_on_retry() {
        use crate::auth::AuthMethod;
        use std::sync::atomic::{AtomicU32, Ordering};
        use wiremock::matchers::{header, method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        /// Returns `Bearer token-{n}` with a fresh `n` per call, so the test
        /// can assert that a retry carries a newly derived header rather than
        /// a replay of the pre-wait one.
        #[derive(Debug)]
        struct CountingAuth {
            base_url: String,
            calls: AtomicU32,
        }

        #[async_trait::async_trait]
        impl AuthStrategy for CountingAuth {
            fn method(&self) -> AuthMethod {
                AuthMethod::Basic
            }

            async fn authorization(&self, _http: &reqwest::Client) -> Result<String> {
                let n = self.calls.fetch_add(1, Ordering::SeqCst) + 1;
                Ok(format!("Bearer token-{n}"))
            }

            fn build_url(&self, _service: Service, path: &str) -> String {
                format!("{}{}", self.base_url, path)
            }
        }

        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/probe"))
            .and(header("Authorization", "Bearer token-1"))
            .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "0"))
            .expect(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/probe"))
            .and(header("Authorization", "Bearer token-2"))
            .respond_with(ResponseTemplate::new(200))
            .expect(1)
            .mount(&server)
            .await;

        let strategy = Arc::new(CountingAuth {
            base_url: server.uri(),
            calls: AtomicU32::new(0),
        });
        let client =
            ApiClient::new_with_strategy(strategy, crate::test_utils::create_test_config());
        let request = client.get(Service::Jira, "/probe").await.unwrap();
        let response = client.execute("probe", request).await.unwrap();
        assert_eq!(response.status(), 200);
    }

    #[tokio::test]
    async fn execute_does_not_retry_server_errors() {
        use crate::test_utils::mock_client;
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/probe"))
            .respond_with(ResponseTemplate::new(500).set_body_string("boom"))
            .expect(1)
            .mount(&server)
            .await;

        let client = mock_client(server.uri());
        let request = client.post(Service::Jira, "/probe").await.unwrap();
        let err = client.execute("probe", request).await.unwrap_err();
        let api_err = err.downcast_ref::<ApiError>().expect("typed ApiError");
        assert_eq!(api_err.status, StatusCode::INTERNAL_SERVER_ERROR);
        assert!(api_err.hint.is_none());
    }

    #[tokio::test]
    async fn execute_hints_on_401_under_basic_auth() {
        use crate::test_utils::mock_client;
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/probe"))
            .respond_with(ResponseTemplate::new(401))
            .expect(1)
            .mount(&server)
            .await;

        let client = mock_client(server.uri());
        let request = client.get(Service::Jira, "/probe").await.unwrap();
        let err = client.execute("probe", request).await.unwrap_err();
        let api_err = err.downcast_ref::<ApiError>().expect("typed ApiError");
        assert_eq!(api_err.status, StatusCode::UNAUTHORIZED);
        let hint = api_err.hint.expect("401 under basic auth carries a hint");
        assert!(hint.contains("scoped_token"));
    }

    /// Each token method's 401 hint must point at the other one, and the
    /// methods that carry no token must not claim a token problem.
    #[tokio::test]
    async fn execute_hints_per_method_on_401() {
        use crate::test_utils::mock_client_with_method;
        use wiremock::matchers::{method, path};
        use wiremock::{Mock, MockServer, ResponseTemplate};

        for (auth_method, expected) in [
            (AuthMethod::ScopedToken, Some("scopes")),
            (AuthMethod::ServiceAccount, None),
            (AuthMethod::OAuth, None),
        ] {
            let server = MockServer::start().await;
            Mock::given(method("GET"))
                .and(path("/probe"))
                .respond_with(ResponseTemplate::new(401))
                .mount(&server)
                .await;

            let client = mock_client_with_method(server.uri(), auth_method);
            let request = client.get(Service::Jira, "/probe").await.unwrap();
            let err = client.execute("probe", request).await.unwrap_err();
            let api_err = err.downcast_ref::<ApiError>().expect("typed ApiError");
            match expected {
                Some(needle) => assert!(
                    api_err.hint.expect("expected a hint").contains(needle),
                    "{auth_method} hint missing {needle:?}"
                ),
                None => assert!(api_err.hint.is_none(), "{auth_method} must carry no hint"),
            }
        }
    }

    #[tokio::test]
    async fn test_new_missing_auth_fails() {
        let config = Config {
            domain: Some("test.atlassian.net".to_string()),
            auth: None,
            ..Default::default()
        };
        let result = ApiClient::new(config).await;
        assert!(result.is_err());
        assert!(result.err().unwrap().to_string().contains("not configured"));
    }

    #[tokio::test]
    async fn test_new_basic_missing_domain_fails() {
        let config = Config {
            domain: None,
            auth: Some(AuthConfig::Basic {
                email: "test@example.com".to_string(),
                token: "token".to_string(),
            }),
            ..Default::default()
        };
        let result = ApiClient::new(config).await;
        assert!(result.is_err());
        assert!(
            result
                .err()
                .unwrap()
                .to_string()
                .contains("ATLASSIAN_DOMAIN")
        );
    }
}
