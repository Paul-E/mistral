//! MCP-facing request types.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use mistral_types::ocr::{
    ConfidenceScoresGranularity, Document, ImageUrl, OcrRequest, Pages, TableFormat,
    model::OcrModel,
};
use mistral_types::response_format::ResponseFormat;
use rmcp::ErrorData;
use schemars::JsonSchema;
use serde::Deserialize;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use url::Url;

/// Maximum size of a local file accepted by the `path` document variant.
const MAX_LOCAL_FILE_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Clone, Debug, Deserialize, JsonSchema)]
pub(crate) struct OcrToolRequest {
    /// Specify the format that the model must output. By default it will use `text`
    pub bbox_annotation_format: Option<ResponseFormat>,
    /// Document to run OCR on
    pub document: OcrDocumentInput,
    pub confidence_scores_granularity: Option<ConfidenceScoresGranularity>,
    pub document_annotation_format: Option<ResponseFormat>,
    /// Optional prompt to guide the model in extracting structured output from the entire document.
    /// A `document_annotation_format` must be provided.
    pub document_annotation_prompt: Option<String>,
    /// Extract the page footer into the response's footer field and remove it from the markdown
    /// content
    pub extract_footer: Option<bool>,
    /// Extract the page header into the response's header field and remove it from the markdown
    /// content
    pub extract_header: Option<bool>,
    /// Max images to extract
    pub image_limit: Option<usize>,
    /// Minimum height and width of image to extract
    pub image_min_size: Option<usize>,
    /// Return paragraph-level bounding boxes for all content blocks in the response
    pub include_blocks: Option<bool>,
    /// Include image URLs in response
    pub include_image_base64: Option<bool>,
    pub model: OcrModel,
    /// Specific pages to process. Accepts a list of integers or a string of comma-separated
    /// numbers and ranges (e.g. '0,1,2' or '0-5' or '0,2-4'). Page numbers start from 0.
    pub pages: Option<Pages>,
    pub table_format: Option<TableFormat>,
}

/// A document for OCR: either the REST API's variants or a local file path.
#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum OcrDocumentInput {
    /// An uploaded file ID (from the Files API, with purpose `ocr`)
    File { file_id: String },
    /// A PDF at a public URL, or a `data:application/pdf;base64,...` URL
    DocumentUrl {
        document_url: Url,
        document_name: Option<String>,
    },
    /// An image at a public URL, or a `data:image/...;base64,...` URL
    ImageUrl { image_url: ImageUrl },
    /// A local file readable by the MCP server: a PDF or a supported image
    Path { path: PathBuf },
}

impl OcrToolRequest {
    /// Resolve local paths into data URLs and convert into the REST request type.
    pub(crate) async fn into_ocr_request(self) -> Result<OcrRequest, ErrorData> {
        let document = match self.document {
            OcrDocumentInput::File { file_id } => Document::File { file_id },
            OcrDocumentInput::DocumentUrl {
                document_url,
                document_name,
            } => Document::DocumentUrl {
                document_url,
                document_name,
            },
            OcrDocumentInput::ImageUrl { image_url } => Document::ImageUrl { image_url },
            OcrDocumentInput::Path { path } => local_document(&path).await?,
        };
        Ok(OcrRequest {
            bbox_annotation_format: self.bbox_annotation_format,
            document,
            confidence_scores_granularity: self.confidence_scores_granularity,
            document_annotation_format: self.document_annotation_format,
            document_annotation_prompt: self.document_annotation_prompt,
            extract_footer: self.extract_footer,
            extract_header: self.extract_header,
            image_limit: self.image_limit,
            image_min_size: self.image_min_size,
            include_blocks: self.include_blocks,
            include_image_base64: self.include_image_base64,
            model: self.model,
            pages: self.pages,
            table_format: self.table_format,
        })
    }
}

async fn local_document(path: &Path) -> Result<Document, ErrorData> {
    local_document_with_limit(path, MAX_LOCAL_FILE_BYTES).await
}

async fn local_document_with_limit(path: &Path, max_bytes: u64) -> Result<Document, ErrorData> {
    let shown = path.display();
    let metadata = tokio::fs::metadata(path).await.map_err(|err| {
        ErrorData::invalid_params(format!("cannot access local file {shown}: {err}"), None)
    })?;
    if !metadata.is_file() {
        return Err(ErrorData::invalid_params(
            format!("local path {shown} is not a regular file"),
            None,
        ));
    }
    let len = metadata.len();
    if len > max_bytes {
        return Err(ErrorData::invalid_params(
            format!("local file {shown} is {len} bytes, exceeding the {max_bytes}-byte limit"),
            None,
        ));
    }
    let bytes = tokio::fs::read(path).await.map_err(|err| {
        ErrorData::invalid_params(format!("cannot read local file {shown}: {err}"), None)
    })?;
    let mime = infer::get(&bytes).map_or("application/octet-stream", |kind| kind.mime_type());
    let encoded = STANDARD.encode(&bytes);
    let url = Url::parse(&format!("data:{mime};base64,{encoded}")).map_err(|err| {
        ErrorData::internal_error(
            format!("failed to construct data URL for {shown}: {err}"),
            None,
        )
    })?;
    if mime == "application/pdf" {
        let document_name = path.file_name().and_then(OsStr::to_str).map(str::to_owned);
        Ok(Document::DocumentUrl {
            document_url: url,
            document_name,
        })
    } else {
        Ok(Document::ImageUrl {
            image_url: ImageUrl { url, detail: None },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mistral_types::ocr::model;
    use serde_json::json;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn fixture(name: &str) -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../mistral-types/tests/fixtures/ocr/source")
            .join(name)
    }

    fn temp_path(name: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system time")
            .as_nanos();
        std::env::temp_dir().join(format!("mistral-ocr-mcp-{nanos}-{name}"))
    }

    #[test]
    fn deserializes_document_variants() {
        let req: OcrToolRequest = serde_json::from_value(json!({
            "model": "mistral-ocr-latest",
            "document": { "type": "path", "path": "/tmp/sample.png" }
        }))
        .expect("path variant");
        assert!(
            matches!(req.document, OcrDocumentInput::Path { path } if path == Path::new("/tmp/sample.png"))
        );

        let req: OcrToolRequest = serde_json::from_value(json!({
            "model": "mistral-ocr-latest",
            "document": { "type": "file", "file_id": "abc" }
        }))
        .expect("file variant");
        assert!(matches!(req.document, OcrDocumentInput::File { file_id } if file_id == "abc"));

        let req: OcrToolRequest = serde_json::from_value(json!({
            "model": "mistral-ocr-latest",
            "document": {
                "type": "image_url",
                "image_url": { "url": "https://example.com/a.png", "detail": "high" }
            },
            "include_blocks": true
        }))
        .expect("image_url variant");
        assert!(matches!(req.document, OcrDocumentInput::ImageUrl { .. }));
        assert_eq!(req.include_blocks, Some(true));

        let err = serde_json::from_value::<OcrToolRequest>(json!({
            "model": "mistral-ocr-latest",
            "document": { "type": "bogus" }
        }))
        .expect_err("unknown type rejected");
        assert!(err.to_string().contains("bogus"), "{err}");
    }

    #[test]
    fn request_schema_is_object() {
        let schema = schemars::schema_for!(OcrToolRequest);
        let value = schema.to_value();
        assert!(value.is_object());
        let doc_schema = serde_json::to_string(&value["$defs"]["OcrDocumentInput"]).unwrap();
        assert!(doc_schema.contains("path"), "{doc_schema}");
    }

    #[tokio::test]
    async fn converts_local_png_to_image_data_url() {
        let path = fixture("sample.png");
        let bytes = std::fs::read(&path).expect("fixture readable");
        let req = OcrToolRequest {
            bbox_annotation_format: None,
            document: OcrDocumentInput::Path { path },
            confidence_scores_granularity: None,
            document_annotation_format: None,
            document_annotation_prompt: None,
            extract_footer: None,
            extract_header: None,
            image_limit: None,
            image_min_size: None,
            include_blocks: Some(true),
            include_image_base64: None,
            model: model::LATEST,
            pages: None,
            table_format: None,
        };
        let converted = req.into_ocr_request().await.expect("conversion");
        assert_eq!(converted.model.to_string(), "mistral-ocr-latest");
        assert_eq!(converted.include_blocks, Some(true));
        match converted.document {
            Document::ImageUrl { image_url } => {
                let encoded = image_url
                    .url
                    .as_str()
                    .strip_prefix("data:image/png;base64,")
                    .expect("png data url");
                assert_eq!(STANDARD.decode(encoded).expect("base64"), bytes);
            }
            other => panic!("expected ImageUrl, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn converts_local_pdf_to_document_data_url() {
        let path = fixture("sample.pdf");
        let bytes = std::fs::read(&path).expect("fixture readable");
        let req: OcrToolRequest = serde_json::from_value(json!({
            "model": "mistral-ocr-latest",
            "document": { "type": "path", "path": path }
        }))
        .expect("request");
        let converted = req.into_ocr_request().await.expect("conversion");
        match converted.document {
            Document::DocumentUrl {
                document_url,
                document_name,
            } => {
                assert_eq!(document_name.as_deref(), Some("sample.pdf"));
                let encoded = document_url
                    .as_str()
                    .strip_prefix("data:application/pdf;base64,")
                    .expect("pdf data url");
                assert_eq!(STANDARD.decode(encoded).expect("base64"), bytes);
            }
            other => panic!("expected DocumentUrl, got {other:?}"),
        }
    }

    #[tokio::test]
    async fn rejects_missing_and_non_file_paths() {
        let missing = temp_path("does-not-exist.png");
        let err = local_document(&missing).await.expect_err("missing file");
        assert!(
            err.message.contains("cannot access local file"),
            "{}",
            err.message
        );

        let dir = std::env::temp_dir();
        let err = local_document(&dir).await.expect_err("directory");
        assert!(
            err.message.contains("not a regular file"),
            "{}",
            err.message
        );
    }

    #[tokio::test]
    async fn unknown_types_fall_back_and_oversized_files_are_rejected() {
        let path = temp_path("unknown.bin");
        let bytes = b"not an image";
        std::fs::write(&path, bytes).expect("write temp file");
        let document = local_document(&path)
            .await
            .expect("unknown type passed through");
        std::fs::remove_file(&path).ok();
        match document {
            Document::ImageUrl { image_url } => {
                let encoded = image_url
                    .url
                    .as_str()
                    .strip_prefix("data:application/octet-stream;base64,")
                    .expect("octet-stream data url");
                assert_eq!(STANDARD.decode(encoded).expect("base64"), bytes);
            }
            other => panic!("expected ImageUrl, got {other:?}"),
        }

        let png = fixture("sample.png");
        let err = local_document_with_limit(&png, 10)
            .await
            .expect_err("oversized");
        assert!(
            err.message.contains("exceeding the 10-byte limit"),
            "{}",
            err.message
        );
    }
}
