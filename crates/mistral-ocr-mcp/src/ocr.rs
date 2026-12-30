use crate::input::OcrToolRequest;
use anyhow::Result;
use mistral_types::ocr::OcrResponse;
use reqwest::{
    Client,
    header::{AUTHORIZATION, HeaderMap, HeaderValue},
};
use rmcp::{
    ErrorData,
    handler::server::{ServerHandler, wrapper::Parameters},
    model::{CallToolResult, ContentBlock},
    tool, tool_handler, tool_router,
};
use std::error::Error as _;
use std::fmt::Write as _;

const OCR_ENDPOINT: &str = "https://api.mistral.ai/v1/ocr";

pub(crate) struct Ocr {
    client: Client,
}

#[tool_router]
impl Ocr {
    pub(crate) fn new(api_key: &str) -> Result<Self> {
        let mut headers = HeaderMap::new();
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {api_key}"))?,
        );
        let client = reqwest::Client::builder()
            .default_headers(headers)
            .build()?;
        Ok(Self { client })
    }
    #[tool(
        name = "ocr_document",
        description = "Apply OCR to a document or image. The document can be a public URL, a Mistral file_id, or a local file path readable by the server.",
        annotations(read_only_hint = true)
    )]
    pub async fn ocr_document(
        &self,
        Parameters(request): Parameters<OcrToolRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        let request = request.into_ocr_request().await?;
        let res = match self.client.post(OCR_ENDPOINT).json(&request).send().await {
            Ok(res) => res,
            Err(err) => return Ok(transport_error(OCR_ENDPOINT, &err)),
        };
        if !res.status().is_success() {
            let status = res.status();
            let body = res.text().await.unwrap_or_default();
            return Ok(CallToolResult::error(vec![ContentBlock::text(format!(
                "Mistral OCR API returned {status}: {body}"
            ))]));
        }
        let ocr_response: OcrResponse = res
            .json()
            .await
            .map_err(|err| ErrorData::internal_error(err.to_string(), None))?;
        let content = ContentBlock::json(ocr_response)?;
        Ok(CallToolResult::success(vec![content]))
    }
}

/// Build a descriptive MCP error for a failed request to `endpoint`.
///
/// Classifies the `reqwest::Error` so the client can tell a timeout or connection failure apart
/// from a malformed request, and includes the full source chain for actionable diagnostics.
fn transport_error(endpoint: &str, err: &reqwest::Error) -> CallToolResult {
    let kind = if err.is_timeout() {
        "request timed out"
    } else if err.is_connect() {
        "could not connect"
    } else if err.is_body() {
        "failed to encode request body"
    } else if err.is_decode() {
        "failed to decode response body"
    } else if err.is_redirect() {
        "too many redirects"
    } else if err.is_request() {
        "request failed"
    } else {
        "transport error"
    };

    let mut message = format!("failed to call Mistral OCR API at {endpoint} ({kind}): {err}");
    let mut source = err.source();
    while let Some(cause) = source {
        let _ = write!(message, ": {cause}");
        source = cause.source();
    }

    tracing::error!(endpoint, kind, error = %err, "OCR request failed");
    CallToolResult::error(vec![ContentBlock::text(message)])
}

#[tool_handler]
#[expect(clippy::unused_async_trait_impl)]
impl ServerHandler for Ocr {}
