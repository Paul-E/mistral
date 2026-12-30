use anyhow::Result;
use mistral_types::ocr::{OcrRequest, OcrResponse};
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
        description = "Apply OCR to a document or image",
        annotations(read_only_hint = true)
    )]
    pub async fn ocr_document(
        &self,
        Parameters(request): Parameters<OcrRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        let res = self
            .client
            .post(OCR_ENDPOINT)
            .json(&request)
            .send()
            .await
            .map_err(|err| transport_error(OCR_ENDPOINT, &err))?;
        if !res.status().is_success() {
            let status = res.status();
            let body = res.text().await.unwrap_or_default();
            return Err(ErrorData::internal_error(
                format!("Mistral OCR API returned {status}: {body}"),
                None,
            ));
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
fn transport_error(endpoint: &str, err: &reqwest::Error) -> ErrorData {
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
    ErrorData::internal_error(message, None)
}

#[tool_handler]
#[expect(clippy::unused_async_trait_impl)]
impl ServerHandler for Ocr {}
