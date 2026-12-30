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
            .map_err(|err| ErrorData::internal_error(err.to_string(), None))?;
        let ocr_response: OcrResponse = res
            .json()
            .await
            .map_err(|err| ErrorData::internal_error(err.to_string(), None))?;
        let content = ContentBlock::json(ocr_response)?;
        Ok(CallToolResult::success(vec![content]))
    }
}

#[tool_handler]
#[expect(clippy::unused_async_trait_impl)]
impl ServerHandler for Ocr {}
