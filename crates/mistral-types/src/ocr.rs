//!
//! Types for interacting with <https://docs.mistral.ai/api/endpoint/ocr>
//!
//! More docs located at <https://docs.mistral.ai/studio/document-processing/process-documents>

use crate::response_format::ResponseFormat;

use derive_more::Display;
use itertools::Itertools;
use schemars::JsonSchema;
use serde::de::{self, SeqAccess, Visitor};
use serde::ser::SerializeSeq;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{fmt, str::FromStr};
use url::Url;

pub mod model {
    use derive_more::{AsRef, Display};
    use schemars::JsonSchema;
    use serde::{Deserialize, Deserializer, Serialize};
    use std::borrow::Cow;
    use std::str::FromStr;

    /// The OCR model for requests and responses.
    /// Be careful about using aliases such as [`LATEST`] for comparison
    /// The <https://api.mistral.ai/v1/models> API will have the latest mapping of model id to alias
    #[derive(Clone, Debug, AsRef, Display, Serialize, JsonSchema)]
    #[as_ref(forward)]
    pub struct OcrModel(Cow<'static, str>);

    impl FromStr for OcrModel {
        type Err = !;

        fn from_str(s: &str) -> Result<Self, Self::Err> {
            Ok(match s {
                "mistral-ocr-latest" => LATEST,
                "mistral-ocr-4" => V4X,
                "mistral-ocr-4-1" => V4_1,
                "mistral-ocr-2512" => V3_2512,
                "mistral-ocr-3-0" => V3_0,
                "mistral-ocr-3" => V3,
                _ => OcrModel(Cow::Owned(s.to_owned())),
            })
        }
    }

    impl<'de> Deserialize<'de> for OcrModel {
        fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
        where
            D: Deserializer<'de>,
        {
            let model: String = Deserialize::deserialize(deserializer)?;
            let Ok(model) = model.parse();
            Ok(model)
        }
    }

    /// The latest model.
    pub const LATEST: OcrModel = OcrModel(Cow::Borrowed("mistral-ocr-latest"));

    /// The newest model in the 4.x series
    pub const V4X: OcrModel = OcrModel(Cow::Borrowed("mistral-ocr-4"));
    pub const V4_1: OcrModel = OcrModel(Cow::Borrowed("mistral-ocr-4-1"));

    /// The newest model in the 3.x series (December 2025 release)
    pub const V3_2512: OcrModel = OcrModel(Cow::Borrowed("mistral-ocr-2512"));
    pub const V2512: OcrModel = V3_2512;
    /// Alias of [`V3_2512`]
    pub const V3_0: OcrModel = OcrModel(Cow::Borrowed("mistral-ocr-3-0"));
    /// Alias of [`V3_2512`]
    pub const V3: OcrModel = OcrModel(Cow::Borrowed("mistral-ocr-3"));
    /// Alias of [`V3`]
    pub const V3X: OcrModel = V3;
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum ImageDetail {
    Low,
    Auto,
    High,
}

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
pub struct ImageUrl {
    pub url: Url,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<ImageDetail>,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
/// Granularity for confidence scores: 'page' (aggregate only), 'word' (per-word scores),
/// or 'block' (per-block scores). Defaults to None (no confidence scores) to keep response payload small.
pub enum ConfidenceScoresGranularity {
    Word,
    Page,
    Block,
}

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case")]
/// Mistral OCR processes one document per request. Send it in the `document`
/// field, with the type that matches the input:
///
/// | Input | `type` | Field and value | Use it when |
/// | --- | --- | --- | --- |
/// | PDF at a public URL | `document_url` | `document_url`: `<url>` | The PDF is at a URL that the API can reach. |
/// | Local PDF | `document_url` | `document_url`: `data:application/pdf;base64,<data>` | The PDF is on your machine or your server. |
/// | Image at a public URL | `image_url` | `image_url`: `<url>` | The image is at a URL that the API can reach. |
/// | Local image | `image_url` | `image_url`: `data:image/png;base64,<data>` | The image is on your machine or your server. |
/// | Uploaded file | `file` | `file_id`: the ID of the uploaded file | You uploaded the file to the Files API with `purpose` set to `ocr`, for example to process it several times. |
///
/// This type is documented at <https://docs.mistral.ai/studio/document-processing/process-documents>
pub enum Document {
    File {
        file_id: String,
    },
    DocumentUrl {
        document_url: Url,
        #[serde(skip_serializing_if = "Option::is_none")]
        document_name: Option<String>,
    },
    ImageUrl {
        image_url: ImageUrl,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum TableFormat {
    Markdown,
    Html,
}

/// Inclusive page range
#[derive(Clone, Copy, Debug, Display)]
#[display("{start}-{end}")]
pub struct PageRange {
    start: u32,
    end: u32,
}

pub enum InvalidRangeError {
    InvalidRange,
    ParseError,
}

impl PageRange {
    /// # Errors
    ///
    /// Will return `Err` if `start` > `end`
    pub fn new(start: u32, end: u32) -> Result<Self, InvalidRangeError> {
        if start <= end {
            Ok(PageRange { start, end })
        } else {
            Err(InvalidRangeError::InvalidRange)
        }
    }
}

impl FromStr for PageRange {
    type Err = InvalidRangeError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if let Some((start, end)) = s.split_once('-') {
            let start = start.parse().map_err(|_| InvalidRangeError::ParseError)?;
            let end = end.parse().map_err(|_| InvalidRangeError::ParseError)?;
            Self::new(start, end)
        } else {
            Err(InvalidRangeError::ParseError)
        }
    }
}

#[derive(Clone, Copy, Debug, Display)]
#[display("{_0}")]
pub enum PageSpec {
    Page(u32),
    Range(PageRange),
}

impl PageSpec {
    /// If this is a single page, returns the page
    fn page(&self) -> Option<u32> {
        match self {
            PageSpec::Page(page) => Some(*page),
            PageSpec::Range(_) => None,
        }
    }
}

impl From<u32> for PageSpec {
    fn from(v: u32) -> Self {
        PageSpec::Page(v)
    }
}

impl From<PageRange> for PageSpec {
    fn from(v: PageRange) -> Self {
        PageSpec::Range(v)
    }
}

/// Wire shape accepted for [`Pages`], mirroring its custom `Serialize` implementation.
#[derive(JsonSchema)]
#[schemars(untagged, inline)]
#[allow(dead_code)] // schema-only helper; never constructed
enum PagesSchema {
    /// Zero-based page numbers.
    List(Vec<u32>),
    /// Comma-separated page numbers and inclusive ranges (e.g. `"0,2-4"`).
    Spec(#[schemars(regex(pattern = r"^\d+(?:-\d+)?(?:,\d+(?:-\d+)?)*$"))] String),
}

#[derive(Clone, Debug, JsonSchema)]
#[schemars(with = "PagesSchema")]
#[schemars(rename = "Pages")]
/// Specific pages to process. Accepts a list of integers, or a string of comma-separated page
/// numbers and inclusive ranges (e.g. '0,1,2', '0-5', '0,2-4'). Page numbers start from 0.
pub struct Pages(Vec<PageSpec>);

impl FromIterator<PageSpec> for Pages {
    fn from_iter<I>(iter: I) -> Self
    where
        I: IntoIterator<Item = PageSpec>,
    {
        Self(iter.into_iter().collect())
    }
}

impl From<Vec<PageSpec>> for Pages {
    fn from(v: Vec<PageSpec>) -> Self {
        Self(v)
    }
}

impl Serialize for Pages {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        // The "pages" value accepts either a string with mixed ranges and pages, (eg '0,2-4') or an
        // array of integers
        if self.0.iter().all(|spec| matches!(spec, PageSpec::Page(_))) {
            let mut seq = serializer.serialize_seq(Some(self.0.len()))?;
            for page in self.0.iter().filter_map(PageSpec::page) {
                seq.serialize_element(&page)?;
            }
            seq.end()
        } else {
            serializer.collect_str(&self.0.iter().format(","))
        }
    }
}

impl<'de> Deserialize<'de> for Pages {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        struct PagesVisitor;

        impl<'de> Visitor<'de> for PagesVisitor {
            type Value = Pages;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(
                    "a list of page numbers or a comma-separated string of page numbers and inclusive ranges",
                )
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                let mut pages = Vec::new();
                while let Some(page) = seq.next_element::<u32>()? {
                    pages.push(PageSpec::Page(page));
                }
                Ok(Pages(pages))
            }

            fn visit_str<E>(self, value: &str) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                parse_pages(value).map_err(E::custom)
            }

            fn visit_string<E>(self, value: String) -> Result<Self::Value, E>
            where
                E: de::Error,
            {
                self.visit_str(&value)
            }
        }

        deserializer.deserialize_any(PagesVisitor)
    }
}

/// Parses a comma-separated page specification such as `"0,2-4"`.
fn parse_pages(input: &str) -> Result<Pages, String> {
    input
        .split(',')
        .map(|part| {
            if part.contains('-') {
                part.parse::<PageRange>()
                    .map(PageSpec::Range)
                    .map_err(|_| format!("invalid page range '{part}'"))
            } else {
                part.parse::<u32>()
                    .map(PageSpec::Page)
                    .map_err(|_| format!("invalid page number '{part}'"))
            }
        })
        .collect::<Result<Vec<_>, _>>()
        .map(Pages)
}

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
pub struct OcrRequest {
    /// Specify the format that the model must output. By default it will use `text`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bbox_annotation_format: Option<ResponseFormat>,
    /// Document to run OCR on
    pub document: Document,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub confidence_scores_granularity: Option<ConfidenceScoresGranularity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_annotation_format: Option<ResponseFormat>,
    /// Optional prompt to guide the model in extracting structured output from the entire document.
    /// A `document_annotation_format` must be provided.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_annotation_prompt: Option<String>,
    /// Extract the page footer into the response's footer field and remove it from the markdown
    /// content
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extract_footer: Option<bool>,
    /// Extract the page header into the response's header field and remove it from the markdown
    /// content
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extract_header: Option<bool>,
    /// Max images to extract
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_limit: Option<usize>,
    /// Minimum height and width of image to extract
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image_min_size: Option<usize>,
    /// Return paragraph-level bounding boxes for all content blocks in the response
    #[serde(skip_serializing_if = "Option::is_none")]
    pub include_blocks: Option<bool>,
    /// Include image URLs in response
    #[serde(skip_serializing_if = "Option::is_none")]
    pub include_image_base64: Option<bool>,
    pub model: model::OcrModel,
    /// Specific pages to process. Accepts a list of integers or a string of comma-separated
    /// numbers and ranges (e.g. '0,1,2' or '0-5' or '0,2-4'). Page numbers start from 0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pages: Option<Pages>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table_format: Option<TableFormat>,
}

//------------- Response Types ----------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Block {
    Text(OCRBlockData),
    List(OCRBlockData),
    Title(OCRBlockData),
    Equation(OCRBlockData),
    Caption(OCRBlockData),
    Code(OCRBlockData),
    References(OCRBlockData),
    AsideText(OCRBlockData),
    Header(OCRBlockData),
    Footer(OCRBlockData),
    Signature(OCRBlockData),

    Image {
        #[serde(flatten)]
        data: OCRBlockData,
        /// References the corresponding entry in [`OcrPageObject::images`]
        image_id: String,
    },

    Table {
        #[serde(flatten)]
        data: OCRBlockData,
        /// References the corresponding entry in [`OcrPageObject::tables`], when tables are extracted
        table_id: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OCRBlockData {
    pub top_left_x: u32,
    pub top_left_y: u32,
    pub bottom_right_x: u32,
    pub bottom_right_y: u32,
    /// Text/markdown/html content of this block
    pub content: String,
    /// Per-block confidence scores, computed per-word from model logprobs.
    pub confidence_scores: Option<OCRBlockConfidenceScores>,
}

/// Per-block confidence scores, computed per-word from model logprobs.
///
/// All fields None when the block couldn't be scored. Individual fields None when that signal is
/// absent — e.g. an image-only block has no caption, so content scores are None.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OCRBlockConfidenceScores {
    pub average_content_confidence_score: Option<f64>,
    pub minimum_content_confidence_score: Option<f64>,
    pub block_type_confidence_score: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
/// The dimensions of the PDF Page's screenshot image
pub struct OcrPageDimensions {
    /// Dots per inch of the page-image
    pub dpi: usize,
    /// Height of the image in pixels
    pub height: usize,
    /// Width of the image in pixels
    pub width: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrImageObject {
    /// X coordinate of bottom-right corner of the extracted image
    pub bottom_right_x: Option<usize>,
    /// Y coordinate of bottom-right corner of the extracted image
    pub bottom_right_y: Option<usize>,
    /// Image ID for extracted image in a page
    pub id: String,
    /// Annotation of the extracted image in json str
    pub image_annotation: Option<String>,
    /// Base64 string of the extracted image, it should be in the shape described in
    /// <https://fetch.spec.whatwg.org/#data-urls>
    pub image_base64: Option<Url>,
    /// X coordinate of top-left corner of the extracted image
    pub top_left_x: Option<usize>,
    /// Y coordinate of top-left corner of the extracted image
    pub top_left_y: Option<usize>,
}

/// Confidence score for a token or word in OCR output.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OcrConfidenceScore {
    /// Confidence score (0-1)
    pub confidence: f64,
    /// Start index of the text in the page markdown string
    pub start_index: usize,
    /// The word or text segment
    pub text: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OcrTableObject {
    /// Content of the table in the given format
    pub content: String,
    /// Format of the table
    pub format: TableFormat,
    /// Table ID for extracted table in a page
    pub id: String,
    /// Per-word confidence scores for the table content.
    /// Returned when [`OcrRequest::confidence_scores_granularity`] is set to 'word'.
    pub word_confidence_scores: Option<Vec<OcrConfidenceScore>>,
}

/// Confidence scores for an OCR page at various granularities.
///
/// Note on page-level stats:
///
/// - For 'page' and 'block' granularity: average/minimum are computed from per-token `exp(logprob)`.
///   Neither [`OcrRequest::confidence_scores_granularity`] nor `token_scores` is populated. Per-block
///   scores are attached to response blocks separately for 'block' granularity.
/// - For 'word' granularity: average/minimum are computed from per-word confidence, where each
///   word's confidence is `exp(mean(token_logprobs))` — a geometric mean over the word's subword tokens.
///   [`word_confidence_scores`] is populated.
/// - For 'token' granularity (internal): average/minimum are computed from `token_scores`;
///   `token_scores` is populated.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OcrPageConfidenceScores {
    /// Average confidence score for the page
    pub average_page_confidence_score: f64,
    /// Minimum confidence score for the page
    pub minimum_page_confidence_score: f64,
    /// Per-word confidence scores for the table content. Returned when
    /// [`OcrRequest::confidence_scores_granularity`] is set to 'word'.
    pub word_confidence_scores: Option<Vec<OcrConfidenceScore>>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OcrPageObject {
    /// Paragraph-level bounding boxes for all content blocks in reading order
    /// (populated when [`OcrRequest::include_blocks`] is True)
    pub blocks: Option<Vec<Block>>,
    /// Confidence scores for an OCR page at various granularities.
    pub confidence_scores: Option<OcrPageConfidenceScores>,
    /// The dimensions of the PDF Page's screenshot image
    pub dimensions: Option<OcrPageDimensions>,
    /// Footer of the page
    pub footer: Option<String>,
    /// Header of the page
    pub header: Option<String>,
    /// List of all hyperlinks in the page
    pub hyperlinks: Option<Vec<String>>,
    /// List of all extracted images in the page
    pub images: Vec<OcrImageObject>,
    /// The page index in a pdf document starting from 0
    pub index: usize,
    /// The markdown string response of the page
    pub markdown: String,
    /// List of all extracted tables in the page
    pub tables: Vec<OcrTableObject>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OcrUsageInfo {
    /// Document size in bytes
    pub doc_size_bytes: Option<usize>,
    /// Number of pages processed
    pub pages_processed: usize,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OcrResponse {
    /// Formatted response in the [`OcrRequest::document_annotation_format`] if provided in json str
    pub document_annotation: Option<String>,
    /// The model used to generate the OCR. This is a `String` for more permissive deserialization,
    /// ie new model releases don't require new library releases
    pub model: model::OcrModel,
    /// List of OCR info for pages.
    pub pages: Vec<OcrPageObject>,
    pub usage_info: OcrUsageInfo,
}

#[cfg(test)]
mod tests {

    use super::*;
    use crate::response_format::{JsonSchema, ResponseFormat};
    use pretty_assertions::assert_eq;
    use schemars::json_schema;
    use serde_json::Value;

    fn sample_pdf_document_url() -> Url {
        "data:application/pdf;base64,JVBERi0xLjMKJZOMi54gUmVwb3J0TGFiIEdlbmVyYXRlZCBQREYgZG9jdW1lbnQgKG9wZW5zb3VyY2UpCjEgMCBvYmoKPDwKL0YxIDIgMCBSIC9GMiAzIDAgUiAvRjMgNSAwIFIKPj4KZW5kb2JqCjIgMCBvYmoKPDwKL0Jhc2VGb250IC9IZWx2ZXRpY2EgL0VuY29kaW5nIC9XaW5BbnNpRW5jb2RpbmcgL05hbWUgL0YxIC9TdWJ0eXBlIC9UeXBlMSAvVHlwZSAvRm9udAo+PgplbmRvYmoKMyAwIG9iago8PAovQmFzZUZvbnQgL0hlbHZldGljYS1Cb2xkIC9FbmNvZGluZyAvV2luQW5zaUVuY29kaW5nIC9OYW1lIC9GMiAvU3VidHlwZSAvVHlwZTEgL1R5cGUgL0ZvbnQKPj4KZW5kb2JqCjQgMCBvYmoKPDwKL0JpdHNQZXJDb21wb25lbnQgOCAvQ29sb3JTcGFjZSAvRGV2aWNlUkdCIC9GaWx0ZXIgWyAvQVNDSUk4NURlY29kZSAvRmxhdGVEZWNvZGUgXSAvSGVpZ2h0IDIwMCAvTGVuZ3RoIDMxODMgL1N1YnR5cGUgL0ltYWdlIAogIC9UeXBlIC9YT2JqZWN0IC9XaWR0aCA1MDAKPj4Kc3RyZWFtCkdiIjBUXzJIaCkrMkRtLjhDRz4sTEQ5YWc0aDIsXU0sP29YZlYqbmkvZUxNV25eSl4tbnJzQU4sUSVYMWZZQyxra3EuXVtKcT0+XSFnUUNBKztrJDRfUDA8Ij1JZTk4InBdUWdHTUY1NXEwXGd0UkZkP1dOOHNhc1pPYFxrbUJlYmd6enohISdoNWcmTlloSFRaai5vYzRSI2YoWENqO3NIRmMnV3BpbyJLJ1ttND1GQ2ppc0FFJDc0KUZnVEUtWiMjcFRIW0UwM14vJCMiakk5WXM9YyInZkBMN0tPTGQsKk9cbmNpPWxNS1RVY2hcQiNxUyI+bW5fLT1KMG0hQTYsNiw2ODZtT1wkQXJCUmwiN19GUW9vPlwiSTohWkt1QFA7IVdyISNNJlZPYW1ZR2E8Wl1JMXIpTyxAM2hLSC9pIV9YIT1hIjE4SmhiSUo7Wys8ODNkOF5BLmg/NSlXMmcnMEc7XzQoUl1yPUotTk8pLGBEal9eZFRTWSxiUC9qMSdvMCslPC5HJCJIOjgnaTNuLz9RPiRgbCZqMTpqaXJYKyRWQ2VgPm5DNTo1JGIwYzlbXCw3ODtqVjNILiVkcF05XFVfQFtNKT9oK2I3ITc5XFVfQFtNKT9oK2I3ITc5XFVfQFtNKT9oK2I3I2FaWEoiUUlbZWBsKjxLcE9xSEBJVkI9W1dmJUtXcWI/LzApQEIuRUsrJUtXczhJU0IyJFxMW1xhYyIjPEtZTylsZGdTXStiNF5XIWZxdTFjalBJPGdZRC1zPWA4UkgmaXF1NTB1TFVLUE1ELXJLV1dfWTZwaFpwQHFabEszXXFeTWJOXiM/aEQzczxxKGVgYSghJyszWGtPXEFSKitiNyNZO3QhXm5XVVA8WGJgb0lUIWJoSDYtJSZzOW1mVTUyNk5DdDE4WFgiKitSZSJvIU9SOFhgRSVEYF9ZOElkQ1M6Jis1aGo9WiZiXlBCWTNjY2NnVy5oV3AqQipUKzU6T0UzczxxKDZzWDYpMSUzZyshT1ZmI0dKO2hnTWBqTWBYI29DdD5AXm5aYiw9Vk9RJWx1YF1QQlMzZC5XVEpfayxyJm10ODdYRDIvLEY1I2NtXS8nPks0Nk5Dc0Y8O3RANkFfVVA3QyQ0PXNlK3VtKUQnLS5VVHRRYlFtYi8tT1soVms8bTdIJzUzOlBeLUE2TCh0VnNRJ2k0aXInLjglVW0jTEInLWVwO1Q7Jy1aKE86Yl1AXWJCbWhEJVtQbnVxLGskLiduMXE/ayFiZjNTI0xkaSUwWyI8TzI9LSVbPy8kTlFbVkw0REQyLyxGWTNqJzQqPE9IJGdZMzNiYWEpS10jYl5SdShLZkdgRDM4T1wuJWRzQj89N1dyW21kMWVUbVlTTkhcJlJmaFxNWDJMW3JdJWdMaFxyYFRDSVwrYjcjMXJAJUwyWzJuaGNwOWwlaCsyNTBONTIrbGVVWkI9clY9IS9ncFlFWjwjTnQ6NVQ2ZmUlQ1ksXXU/VGBEbGJmNVZdSixUJmxpQGM6I25BLG9KSHVcZEs/QE1fM21abGMmOXErJShuXGMqcys1YWhfczBwbTdnViduPG9CJ1NBaVJcTC81KC5iTHFXS0ZXWD9aXHI1NT0mZzRhWm5oZ1VIWD5COmVxXFFYOyhYNiolQittNzU5Uj9WQi86azJxRFByOGEmOz9AKGs0aUpaI0ZwWT0vazdpKXBWTDszKCFdUEgtJVY1OiRWcTVtbDEqZSFcLjszal5KL21aJnFIaFpzRUVidW5KLSRhcFVxVDU0MD5bMEM1a2c3KkVybkJTI0ZtQEsqOkhxIWYkWDBDb0QqTFdWciolZ2dEOzJMa0osWyEqZEtUNmMwPkhrRmdwaEBhXmp1U2hZJD84Mktib0pOZSE5TzRmM1xAOlJyPm4kaGdiXClpUFVHa2dZVVZoQV1uSzhbXWQmZW5uLEojJi0oc2dvQ3EtbDVRQ1pRX25RZWpJRmAoWWdRLkwuXlF1PFhwdS4hNFtyLVdtcCIpRy5yOkFrdGtLZmNNczhEXSgtXV5DXGE/VF8mMVxlL0QrKzxlL25gLlslazlqJnM0RXA1S0doWGxWXEJtWmgwUSNRRz4hSTlnZ1VEKzlIMVUwT1YzaGtLaFkqYCpfbG9wKFNObSxLQHByZVNmPC9FSl1ebm5tYj8mJiFGYCkpN24odGBgbytyMlojUUwoXHFYczA4NG5gIlByOD5EREosVCZsVzI3QlJGP2ZkImozS3BkbSsmLjwjUFwoP3FxIzIpNGFSKFBbXWQmZW5uJnFscHUsWjk6UzBpLFhnVmBbTmxiTVAuVycsJDs9YFtJZEl1SUhxc0NHZl4pQjAnYi40bWRadT1qOWlAQ09LcD1VQyddSjZvOmlAYSc/WSRMQUk0MUlBcWFkVVwsREk3U2NuTWVxaUorUE9iNVFDWSZvTTtWUlwnR3QwRHUzRSZpRStHI2hnYlpTcXRCRXBzI29NQlQ3NU0jQj9xQiRIdVw1Z09sPmNjXDhjJEFjQ0tVQmphP2dZR0AsWFdRMXMtXkRpZ21hajZNY0BSQnBQUE5yQ1gnYC8sLTw0blIrXi9TTEVYXCxAYE5uPmc1TGtMMzNraDdJbiJyOz9KRCFzXkdjXkFSLF9EZ3FXU2EucVBaNSJrcU5qLF8pdT9HKE9RSkhtN1teMUsoKG1ALSJOZzQual1EblMkPHFaZUhkXl0hbGkvIUVFQWYsb0p1NVEoI2daIihoY2E/VExdUDclYSthY0QxclwiSGFUaFkqYCpfbG9wKDphOWdxcWJjcUNDSExUNVJyJzdrN2MiTTtIIzg9YVsoWjI4Q088Y0kxOUQpS2UrVlcrWFI1aGxhTCItcTpZVTRMWWRXYEwsMUhCYl42cmo4VF81c2FKKmJsIXEuUkNLI0xkaSVUXkNHUzlcVWArL0BVJlNEVmhFUkYpP1xbWnNERj1CZmNJRXBAZSZgZEAnMVMsMUhCYl4pOmtkVFopdVtbMmNdYjZVJzVcZkxQXEklUXNKJFJGWy9hQyY9UipPNyFhUlteSk9lZy0wMzZVTy4tXVNVNjhnbFUxS1RJQWpFWnBPL1FxQktIQERwNiIpIz9KUlZXNDYzMSgsQnBsUGhFc0dLZl10VF1nZm47bSszTE1LR0gqTGdvY0EvQS9NYUY9ampXb2tlU1hkUG41YCE0K2I3Il5YIjNaMypqPCI+NTImM2djTS0rQFxsVGRDOHJrcSooN0VhL25uSiEsV2xUTWhCOkY3KzlePihBWyFhNT5tYWNhLD0vcFNzI0ZnJ3U5Xj4oQVshZE5dbzNRUmwjTUtZMlsvSFNSYidSWF1SPHNpY2xVMUtUSTVPWGwhKzVXRG9hdSVyITg+Llopb2hNTW9wLz8ucEQwMUpMW28wVlJLT0dAWilTPUszczxxKFsyU0xOTmwhSF05QWVZJ3FUc0JrVF5DMzJbXztEV3EzQDk1cXFHQ1BnKCIuanJJMWk0aVxiay1uZmlMM01zRjBuK2I3IylNb2dDPTZKcFpzN2JTPVFbIWQ/b3FFOE9TIk9RamlvUidmcSVLV3ItQCtsKGtbJTFVWSVLV3ItQCtsKGtbJTFVWSVLV3ItQCtsKGtbJTFVWSVLV3ItQCtsKGtbJTFVWSVLV3ItQCtsKGtbJTFVWSVLV3ItQCtsKGtbJTFVWSVLV3ItQCtsKGtbJTFVWSVLV3ItQCtsKGtbJTFVWSVLV3ItQCtsKGtbJTFVWSVLV3ItQCtsKGtbJTFVWSVLV3ItQCtsKGtbJTFVWSVLV3ItQCtsKGtbJTFVWSVLV3ItQCtsKGtbJTFVWSVLV3ItQCtsKGtbJTFUZUQkTCxbPWYqZEw5Q1VISU4hbS4sUkM4YkBfLENScDAmVyUsZzRIbVEkIyJqSTlZcz1jIidmQEw3S09MZCwqT1xuY2k9bE1LVFVjaFxCI3FTIj5tbl8tPUowbSFBNiw2LDY4Nm1PXCRBckJSbCI3X0ZRb28+XCJJOiFaS3VAUDshV3IhI00mVk9hbVlHYTxaXUkxcilPLEAzaEtIL2khX1ghPWEiMThKaGJJSjtbKzw4M2Q4XkEuaD81KVcyZycwRztfNChSXXI9Si1OTyksYERqX15kVFNZLGJQL2oxJ28wKyU8LkckKF5YbCtNYkx1WTVRYHBbYjUqL1Q/cVBqZks7LyQlVCJwVGVOWCYjPUhUWmoub2M0UiNmKFhDanp6eiEyOUImcktHQiF+PmVuZHN0cmVhbQplbmRvYmoKNSAwIG9iago8PAovQmFzZUZvbnQgL0hlbHZldGljYS1PYmxpcXVlIC9FbmNvZGluZyAvV2luQW5zaUVuY29kaW5nIC9OYW1lIC9GMyAvU3VidHlwZSAvVHlwZTEgL1R5cGUgL0ZvbnQKPj4KZW5kb2JqCjYgMCBvYmoKPDwKL0NvbnRlbnRzIDExIDAgUiAvTWVkaWFCb3ggWyAwIDAgNjEyIDc5MiBdIC9QYXJlbnQgMTAgMCBSIC9SZXNvdXJjZXMgPDwKL0ZvbnQgMSAwIFIgL1Byb2NTZXQgWyAvUERGIC9UZXh0IC9JbWFnZUIgL0ltYWdlQyAvSW1hZ2VJIF0gL1hPYmplY3QgPDwKL0Zvcm1Yb2IuZTYzZmM4MWU5ZWMwNjU2MTMzYjk5ZjA2MDZlZmJmZWYgNCAwIFIKPj4KPj4gL1JvdGF0ZSAwIC9UcmFucyA8PAoKPj4gCiAgL1R5cGUgL1BhZ2UKPj4KZW5kb2JqCjcgMCBvYmoKPDwKL0NvbnRlbnRzIDEyIDAgUiAvTWVkaWFCb3ggWyAwIDAgNjEyIDc5MiBdIC9QYXJlbnQgMTAgMCBSIC9SZXNvdXJjZXMgPDwKL0ZvbnQgMSAwIFIgL1Byb2NTZXQgWyAvUERGIC9UZXh0IC9JbWFnZUIgL0ltYWdlQyAvSW1hZ2VJIF0KPj4gL1JvdGF0ZSAwIC9UcmFucyA8PAoKPj4gCiAgL1R5cGUgL1BhZ2UKPj4KZW5kb2JqCjggMCBvYmoKPDwKL1BhZ2VNb2RlIC9Vc2VOb25lIC9QYWdlcyAxMCAwIFIgL1R5cGUgL0NhdGFsb2cKPj4KZW5kb2JqCjkgMCBvYmoKPDwKL0F1dGhvciAoYW5vbnltb3VzKSAvQ3JlYXRpb25EYXRlIChEOjIwMjYxMjI5MTcwMzAzKzAwJzAwJykgL0NyZWF0b3IgKGFub255bW91cykgL0tleXdvcmRzICgpIC9Nb2REYXRlIChEOjIwMjYxMjI5MTcwMzAzKzAwJzAwJykgL1Byb2R1Y2VyIChSZXBvcnRMYWIgUERGIExpYnJhcnkgLSBcKG9wZW5zb3VyY2VcKSkgCiAgL1N1YmplY3QgKHVuc3BlY2lmaWVkKSAvVGl0bGUgKHVudGl0bGVkKSAvVHJhcHBlZCAvRmFsc2UKPj4KZW5kb2JqCjEwIDAgb2JqCjw8Ci9Db3VudCAyIC9LaWRzIFsgNiAwIFIgNyAwIFIgXSAvVHlwZSAvUGFnZXMKPj4KZW5kb2JqCjExIDAgb2JqCjw8Ci9GaWx0ZXIgWyAvQVNDSUk4NURlY29kZSAvRmxhdGVEZWNvZGUgXSAvTGVuZ3RoIDc3NAo+PgpzdHJlYW0KR2F0PWk7L2FvOyZCRV0qLklMVVRKRC86bCZoaTQrNW03PXNGYy1nN0RMLSNVUC45LXNlK2lSSTMjViRRJFBeIWBVNVN1Ymh1RS0oRWFcT3VpTzxKI2hXL1hpaTRvTlctMUguIzZpSURLamNkX0UkWllcTmpiKEAmSjtdKj8lRDlkMEgkRitePyVdODdwU2NZVkAwWT11Sz46aFxyWEpGImo1I2hbWV4nWjk1SiRaPCtbPzAsK25uOnNPXVtbT2dhUGxfb2ZfKmdlbFdJKyheKE5DRzxwOGpLPlZBT2ZWPVtgYSVBRmRZNihWakQya2NLNm5YSCY6RjoxcUpaSHM1RStsWVpvaFhcV0JnSy5CPVE/YT9yK0paNCovQSZINDs9W2M5Ii8obVlDMkMvZklFcFs8Yyc/R1YtcEVybiNnISFccWFRMGVVaFxNWkpCNSVkQSckRnMscCtjL1pBQzBrZ240OnA4T0xcPSIrQ1JjOz0nQFxyYGBxbUhzQWNjbixMYEYoSGI0PT5fMFptRWZ0QkU/blsqMydRPWIvOUpNJDkiTklpUHRGU0YoLjtjYW5LNkVPT0lSIiNRLD5KXG1RNihSZzRIQ0hXQ0o8am9RZ18uNDZLPSpLNG84JyMyUThRLC08RXEjR0lpUDFVczBlLlo/aSpTOUhkc0hWRE8pVjcqRXFTPk8qRCY1QmMqXEddRkpqKThFN0VSbE45TjhFalpSQSo3TzZXLDEqUlU5JS1fXCZdL0EmVVlSKSdqSVNRWyVgQVIuPTUkNVdPWGxuWW9vNGFxdShrO0Y9Mks6JjlGUFtcaFEnOVI8XkwrPDw7YjchdEFjZTUjLT9yUy1wJ1pZa19KV2JPZD5BR0onLWBxYiNxMSJOTkFYQ0UkTlRSVy1IcTgxZUhYJypcRTdWLl4mYmNrSjFPWlxNJT1dUjwiLGFQSkQ5MDJEZWJGVGwvLzBNMEJITFA7UlUyVEJiRGciT28/Yy1gMXBobDFgRyUyI25ZMCItbipOVXI/IShEZ1xaMn4+ZW5kc3RyZWFtCmVuZG9iagoxMiAwIG9iago8PAovRmlsdGVyIFsgL0FTQ0lJODVEZWNvZGUgL0ZsYXRlRGVjb2RlIF0gL0xlbmd0aCA0NTcKPj4Kc3RyZWFtCkdhdCVfZ0ozQWQmO0taTidgWSJ1OEQsU2tqakhNUS06WCFWImgkK21DTENsLy0wYUklL0A8REBgLmwxS0tgQjRTWk5HaHUwQlYsKiFTZiZpYFhJZU5mbidCNkpFLW03QTkrZEtZME1Oc1g5MSI1KDM8XDVFMFpNQ0dWJT1UK0QoJTEsLDVMU0dTY3RUSVo8Q3JhXD11XyRpXkxRQVNEQGRlIVBjQTorNVo7UGwrU0hEU0lRYWFUSTQ9bjduQmYqK2FKLCVRLDFqS2ppVGg6MjhHOWxqMCcuZEs5MCY+ZSwhUlt0YktdVk1EOTlSKD1KW1lpLjhBKjpWV0hXXGduOGRMYWNaYUUmMydhaVZYM1c0TFZYNzJeLUZibTk/PSIoV0hePV1wO1M6KVlUT0VyT01LXDssNF1jOUhzUWFFUElnIzxTLGEsY0JHXDFFVyxHJWs+SG1GRl83SltCdUArKVxFaCJHV11fbC9BKHUoVUVBTEwjWkwmXFVSYWoiRUhMTHVPZ1c2Xm01WjFcLHVQc1xlSkdbZFQoIVRRJCRaMDBDL3VOPzJcKS80YFB0M25ESz5KbU4+T1ZITWlFZW1eK2d0bGtPJy1Pfj5lbmRzdHJlYW0KZW5kb2JqCnhyZWYKMCAxMwowMDAwMDAwMDAwIDY1NTM1IGYgCjAwMDAwMDAwNjEgMDAwMDAgbiAKMDAwMDAwMDExMiAwMDAwMCBuIAowMDAwMDAwMjE5IDAwMDAwIG4gCjAwMDAwMDAzMzEgMDAwMDAgbiAKMDAwMDAwMzcwNSAwMDAwMCBuIAowMDAwMDAzODIwIDAwMDAwIG4gCjAwMDAwMDQwNzggMDAwMDAgbiAKMDAwMDAwNDI3MyAwMDAwMCBuIAowMDAwMDA0MzQyIDAwMDAwIG4gCjAwMDAwMDQ2MDMgMDAwMDAgbiAKMDAwMDAwNDY2OSAwMDAwMCBuIAowMDAwMDA1NTM0IDAwMDAwIG4gCnRyYWlsZXIKPDwKL0lEIApbPDExZTA1NjkyMjQzODdiYWQwYzY3OTQ5MTc3MTM3NWFmPjwxMWUwNTY5MjI0Mzg3YmFkMGM2Nzk0OTE3NzEzNzVhZj5dCiUgUmVwb3J0TGFiIGdlbmVyYXRlZCBQREYgZG9jdW1lbnQgLS0gZGlnZXN0IChvcGVuc291cmNlKQoKL0luZm8gOSAwIFIKL1Jvb3QgOCAwIFIKL1NpemUgMTMKPj4Kc3RhcnR4cmVmCjYwODIKJSVFT0YK".parse().expect("document url")
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-12,
            "expected {expected}, got {actual}"
        );
    }

    #[test]
    fn test_pages_deserialize_and_roundtrip() {
        // Array of page numbers
        let from_array: Pages = serde_json::from_str("[0, 2, 4]").unwrap();
        assert_eq!(
            serde_json::to_value(&from_array).unwrap(),
            serde_json::json!([0, 2, 4])
        );

        // String of pages and inclusive ranges
        let from_string: Pages = serde_json::from_str("\"0,2-4\"").unwrap();
        assert_eq!(
            serde_json::to_value(&from_string).unwrap(),
            serde_json::json!("0,2-4")
        );
        assert_eq!(from_string.0.len(), 2);
        assert!(matches!(from_string.0[0], PageSpec::Page(0)));
        match from_string.0[1] {
            PageSpec::Range(range) => {
                assert_eq!(range.start, 2);
                assert_eq!(range.end, 4);
            }
            PageSpec::Page(page) => panic!("expected range, got PageSpec::Page({page})"),
        }

        // Invalid ranges and non-numeric input are rejected
        assert!(serde_json::from_str::<Pages>("\"5-2\"").is_err());
        assert!(serde_json::from_str::<Pages>("\"0,abc\"").is_err());
        assert!(serde_json::from_str::<Pages>("\"\"").is_err());
    }

    #[test]
    fn test_pages_json_schema() {
        let schema = serde_json::to_value(schemars::schema_for!(Pages)).unwrap();
        assert_eq!(
            schema,
            serde_json::json!({
                "$schema": "https://json-schema.org/draft/2020-12/schema",
                "title": "Pages",
                "description": "Specific pages to process. Accepts a list of integers, or a string of comma-separated page\nnumbers and inclusive ranges (e.g. '0,1,2', '0-5', '0,2-4'). Page numbers start from 0.",
                "anyOf": [
                    {
                        "description": "Zero-based page numbers.",
                        "type": "array",
                        "items": {
                            "type": "integer",
                            "format": "uint32",
                            "minimum": 0
                        }
                    },
                    {
                        "description": "Comma-separated page numbers and inclusive ranges (e.g. `\"0,2-4\"`).",
                        "type": "string",
                        "pattern": "^\\d+(?:-\\d+)?(?:,\\d+(?:-\\d+)?)*$"
                    }
                ]
            })
        );
        let request_schema = schemars::schema_for!(OcrRequest);
        assert!(request_schema.to_value().is_object());
    }

    #[test]
    fn test_serialize_file_id() {
        let req = OcrRequest {
            bbox_annotation_format: None,
            document: Document::File {
                file_id: "ad8148f8-2cd7-4684-8311-15f3c3620289".to_string(),
            },
            confidence_scores_granularity: None,
            document_annotation_format: None,
            document_annotation_prompt: None,
            extract_footer: Some(true),
            extract_header: Some(true),
            image_limit: None,
            image_min_size: None,
            include_blocks: Some(true),
            include_image_base64: Some(false),
            model: model::V3,
            pages: None,
            table_format: None,
        };
        let val = serde_json::to_value(&req).unwrap();
        assert_eq!(
            serde_json::from_str::<'_, Value>(include_str!(
                "../tests/fixtures/ocr/requests/req_file_id.json"
            ))
            .expect("deserialization"),
            val
        );
    }

    #[test]
    fn test_serialize_image_url() {
        let req = OcrRequest {
            bbox_annotation_format: None,
            document: Document::ImageUrl {
                image_url: ImageUrl { url: "data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAfQAAADICAIAAACRe4S/AAAJVElEQVR4nO3cTYhVZRjA8fc4Y8MIRUgESrSL3GiRFKUzOEZ+YOEmcuUix2gRERHtRIkWhRBCCzcitWnTQkoagimNgsRFEGKUfRAFhVDRsojJ4bY4cLjdO/d2m/t13md+v9U4c+ac9xy4f1+fuU7RaDQSALGsG/cCABg8cQcISNwBAhJ3gIDEHSAgcQcISNwBAhJ3gIDEHSCgye5fLopiNOsgR/57M9SWnTtAQOIOEJC4AwT0HzP3ZgasJD+GgUzYuQMEJO4AAYk7QEDiDhCQuAMEJO4AAYk7QEDiDhCQuAMEJO4AAYk7QEDiDhCQuAMEJO4AAYk7QEDiDhCQuAMEJO4AAYk7QEDiDhCQuAMEJO4AAYk7QEDiDhCQuAMENDnuBUCroijGvQSoi0ajsbpvtHMHCEjcAQIylqG+Vv0PUshd/8NJO3eAgMQdICBxBwhI3AECEneAgMQdICBvheyox7ciebseUEPi/i+reG9p87cIPVAT4p7S4H6ZSXUelQfGa03HvXvTz319vZeTPL5lc5czqzwwFkX3+kSdOXTKeo9B72TF0Ke4j25I9+WvRuj/VbDm4r5i1vtsersVKx/vAYo7DIm4/z/tZR941pu1Jz7YMxR3GBJx79WIs94sWOLFHUZA3HvSUvaRZb1ZS+JjPExxhyER9//WfAtjyXqz5sQHeJ7iDkPS/6sg8q8fKIqiVmVvWUPL8gAGKGzc6zCKWVHLSvQdGIaYY5m6bdhXlOmIxlgGRsBYZgVZlD21jWjGuBIgnoBxr9S57KX6rxDIVLS4V1vgXLpZrdPmHRigUHHPvY+5rx+ojzhxz2XU3s7wHRi4OHGv5FX2Uo5rBuosSNyzG7W3M3wHBihC3OPVMN4dASMWIe6VfLftpdzXD9RH9nGPusmNel/AaGQf90qMbW+MuwDGLu+4x97exr47YKjyjnsl0oY30r0A4xIk7gA0yzjuAd7b3on3vAN9yjjuAHQi7gAB5Rr3wDOZkskM0I9c4w5AF+IOEJC4AwSUZdzDD9xLxu7AqmUZdwC6E3eAgMSd4D7//PO9e/fu3r17z549P/30U/nJs2fPTk1N/fLLL+Ufp6enDx06VH3L4cOHp6eny483bNgwNze3e/fumZmZzz77LKV06623tlyiPKZ06tSp6vPVkV3O376YM2fOPPDAAzt27Dhw4MDPP//c/RLQyeS4FwDDNT8/v7CwcMcdd5w7d+7FF198++23U0rvvffec8899/777x85ciSlNDU19c033ywvL09MTDQaje+//35qaqr89ptuuunjjz9OKX3xxRfz8/Nl31tUx3TS5fwti/nwww/feeedS5curV+//uTJk0ePHl1cXOzlEtDCzp3gfv3117/++iuldPDgwWeffTal9Oeff/7xxx9PPfXUwsJCddh9991XhvvKlSvbtm1rP8/WrVt/+OGHVS+j0/lbFvPaa6+9/PLL69evTyk988wz09PTy8vLq74oa5m4E9wrr7wyOzt79OjRTz/9dHZ2NqW0uLi4f//+u++++8cff1xaWioP27dvX7lHXlxc3LdvX/t5Ll68eO+99656GZ3O37KYL7/8skr/zTff/O67705MTKz6oqxl4k5wTz755FdffTUzM/P888+/9NJLKaXz58+/9dZbDz744PXr1z/55JPysL179164cCGl9NFHHz3yyCPVty8tLc3Nze3atev1118/e/bsipcojyldvnx5xWM6nb9lMTdu3Cg/f+rUqbm5uS1btvR+CWhm5k5kv/3223fffbdjx44jR4489thjW7duPX78+LfffnvlypWU0uLi4sLCwp49e1JKGzduXLduXfkT11tuuaU6Qy/D7l6OWfH8y8vLLYu56667rl69ev/997/wwgvz8/ObNm3q/RLQzM6dyIqiOHToUJnU33///c4777x06dI999xTfnV2dvaDDz6oDt6/f/+xY8eat9WD1X7+9sU8/fTTJ06c+Pvvv1NKp0+fNpNh1ezciey22247c+bME088MT09PTEx8cYbb7z55psPP/xw+dUNGzbcfvvt165dK//46KOPHjt27OrVq93PubS0NDMzU368c+fOkydPljOT8jMPPfTQq6++uuI3tp///PnzLYvZvn37tWvXtm3btnnz5sOHD09OTlYX7eUSUCkajUa3Lzf9x/fuR47SGvn1Aymlx7dsLj+o4cNPQ1tVdYn63DWMWP+vAmMZgICyjHv1V1m1sQ2phtt2IBdZxh2A7sQdICBxBwgo17iHH7sbuAP9yDXuAHQh7gABZRz3wJMZMxmgTxnHHYBOgsQ90uY90r0A45J33GNPLWLfHTBUece9WYwNb4y7AMYu+7hH3d5GvS9gNLKPe7Pct725rx+ojwhxj7fJjXdHwIhFiHsK8Z53720HBihI3Jvl2Pcc1wzUWZy4N29482pl82pt24GBiBP3lH8Zc18/UB+h4p4yHL4btQPDEC3uzerf9/qvEMhUwLjnMnw3ageGp+ielaIoqo/zClDzylNK576+Pq6VtGv5KyffBzuklVeXyOvJwAD1/yoIuHMvtTyR+mzhsy47kIuwcU8pNRqNuo1oWkYxyg4MSdixTLM6jGjCbNiNZWAE+n8VrIm4p7a+pxEmvv1fDGGepLjDkIj7/zPixAfLekncYQTE/X9r73saQuJXnO/He4DiDkMi7qu0YuJT35Xv9DPbqI9O3GFIxL0vnRJf6jH03d+EE/uhiTsMibgPRvfKr8IaeVbiDkPS/6tgcnCLyVj1+PqsvBgBNSHu/9Jc5x5DL+hADYl7R6oN5Cvyrx8AWLPEHSAgcQcISNwBAhJ3gIDEHSAgcQcISNwBAhJ3gIDEHSAgcQcISNwBAhJ3gIDEHSAgcQcISNwBAhJ3gIDEHSAgcQcISNwBAhJ3gIDEHSAgcQcISNwBAhJ3gIDEHSCgyXEvADoqimLcS4Bc2bkDBCTuAAEZy1A7jUZj3EuA7Nm5AwQk7gABiTtAQOIOEJC4AwQk7gABiTtAQOIOEJC4AwQk7gABiTtAQOIOEJC4AwQk7gABiTtAQOIOEJC4AwQk7gABiTtAQOIOEJC4AwQk7gABiTtAQOIOEJC4AwQ02fuhRVEMbx0ADJCdO0BA4g4QkLgDBFQ0Go1xrwGAAbNzBwhI3AECEneAgMQdICBxBwhI3AECEneAgMQdIKB/AOBsui17cxWoAAAAAElFTkSuQmCC".parse().expect("data url to parse"), detail: Some(ImageDetail::High) },
            },
            confidence_scores_granularity: Some(ConfidenceScoresGranularity::Page),
            document_annotation_format: None,
            document_annotation_prompt: None,
            extract_footer: None,
            extract_header: None,
            image_limit: None,
            image_min_size: None,
            include_blocks: None,
            include_image_base64: Some(false),
            model: model::V3_2512,
            pages: None,
            table_format: None,
        };
        let val = serde_json::to_value(&req).unwrap();
        assert_eq!(
            serde_json::from_str::<'_, Value>(include_str!(
                "../tests/fixtures/ocr/requests/req_image_url_page.json"
            ))
            .expect("deserialization"),
            val
        );
    }

    #[test]
    fn test_serialize_pdf_annotation_block() {
        let req = OcrRequest {
            bbox_annotation_format: None,
            document: Document::DocumentUrl {
                document_url: sample_pdf_document_url(),
                document_name: None,
            },
            confidence_scores_granularity: Some(ConfidenceScoresGranularity::Block),
            document_annotation_format: Some(ResponseFormat::JsonSchema {
                json_schema: JsonSchema {
                    description: Some("Summary of the document".to_string()),
                    name: "DocumentSummary".to_string(),
                    schema: json_schema!({
                        "type": "object",
                        "properties": {
                            "title": { "type": "string" },
                            "has_table": { "type": "boolean" }
                        },
                        "required": ["title", "has_table"],
                        "additionalProperties": false
                    }),
                    strict: true,
                },
            }),
            document_annotation_prompt: Some(
                "Extract the document title and whether it contains a table as JSON.".to_string(),
            ),
            extract_footer: None,
            extract_header: None,
            image_limit: None,
            image_min_size: None,
            include_blocks: Some(true),
            include_image_base64: Some(false),
            model: model::V4_1,
            pages: Some(vec![PageSpec::Page(0)].into()),
            table_format: None,
        };
        let val = serde_json::to_value(&req).unwrap();
        assert_eq!(
            serde_json::from_str::<'_, Value>(include_str!(
                "../tests/fixtures/ocr/requests/req_pdf_annotation_block.json"
            ))
            .expect("deserialization"),
            val
        );
    }

    #[test]
    fn test_serialize_pdf_full() {
        let req = OcrRequest {
            bbox_annotation_format: None,
            document: Document::DocumentUrl {
                document_url: sample_pdf_document_url(),
                document_name: Some("sample.pdf".to_string()),
            },
            confidence_scores_granularity: Some(ConfidenceScoresGranularity::Word),
            document_annotation_format: None,
            document_annotation_prompt: None,
            extract_footer: Some(true),
            extract_header: Some(true),
            image_limit: None,
            image_min_size: None,
            include_blocks: Some(true),
            include_image_base64: Some(true),
            model: model::LATEST,
            pages: None,
            table_format: Some(TableFormat::Html),
        };
        let val = serde_json::to_value(&req).unwrap();
        assert_eq!(
            serde_json::from_str::<'_, Value>(include_str!(
                "../tests/fixtures/ocr/requests/req_pdf_full.json"
            ))
            .expect("deserialization"),
            val
        );
    }

    #[test]
    #[expect(clippy::too_many_lines)]
    fn test_deserialize_pdf_full_response() {
        let resp: OcrResponse = serde_json::from_str(include_str!(
            "../tests/fixtures/ocr/responses/resp_pdf_full.json"
        ))
        .expect("deserialization");

        assert_eq!(resp.model.to_string(), "mistral-ocr-latest");
        assert_eq!(resp.document_annotation, None);
        assert_eq!(resp.usage_info.pages_processed, 2);
        assert_eq!(resp.usage_info.doc_size_bytes, Some(6555));
        assert_eq!(resp.pages.len(), 2);

        let page = &resp.pages[0];
        assert_eq!(page.index, 0);
        assert_eq!(
            page.header.as_deref(),
            Some("Test Document Header - Page 1")
        );
        assert_eq!(
            page.footer.as_deref(),
            Some("Test Document Footer - Page 1")
        );
        assert!(page.markdown.starts_with("# Quarterly Report Q4 2026"));
        assert!(
            page.markdown
                .contains("Figure 1: Sample geometric illustration.")
        );
        let dimensions = page.dimensions.as_ref().expect("dimensions");
        assert_eq!(dimensions.dpi, 93);
        assert_eq!(dimensions.height, 1023);
        assert_eq!(dimensions.width, 791);
        assert_eq!(page.hyperlinks, Some(vec![]));

        let blocks = page.blocks.as_ref().expect("blocks");
        assert_eq!(blocks.len(), 12);
        assert!(
            matches!(&blocks[0], Block::Header(data) if data.content == "Test Document Header - Page 1")
        );
        assert!(
            matches!(&blocks[1], Block::Title(data) if data.content == "# Quarterly Report Q4 2026")
        );
        assert!(
            matches!(&blocks[2], Block::Text(data) if data.content == "This is a sample document for testing OCR serialization and deserialization.")
        );
        assert!(
            matches!(&blocks[6], Block::List(data) if data.content.starts_with("- Revenue increased by 12 percent."))
        );
        match &blocks[7] {
            Block::Table { data, table_id } => {
                assert_eq!(table_id.as_deref(), Some("tbl-0.html"));
                assert!(data.content.starts_with("<table><tr><th>Metric</th>"));
                assert!(data.confidence_scores.is_none());
            }
            other => panic!("expected table block, got {other:?}"),
        }
        match &blocks[8] {
            Block::Image { data, image_id } => {
                assert_eq!(image_id, "img-0.jpeg");
                assert_eq!(data.content, "![img-0.jpeg](img-0.jpeg)");
            }
            other => panic!("expected image block, got {other:?}"),
        }
        assert!(
            matches!(&blocks[10], Block::Caption(data) if data.content == "Figure 1: Sample geometric illustration.")
        );
        assert!(
            matches!(&blocks[11], Block::Footer(data) if data.content == "Test Document Footer - Page 1")
        );

        assert_eq!(page.images.len(), 2);
        let image = &page.images[0];
        assert_eq!(image.id, "img-0.jpeg");
        assert_eq!(image.top_left_x, Some(99));
        assert_eq!(image.top_left_y, Some(560));
        assert_eq!(image.bottom_right_x, Some(242));
        assert_eq!(image.bottom_right_y, Some(706));
        assert!(
            image
                .image_base64
                .as_ref()
                .expect("image base64")
                .as_str()
                .starts_with("data:image/jpeg;base64,")
        );
        assert_eq!(image.image_annotation, None);

        assert_eq!(page.tables.len(), 1);
        let table = &page.tables[0];
        assert_eq!(table.id, "tbl-0.html");
        assert!(matches!(&table.format, TableFormat::Html));
        assert!(table.content.starts_with("<table><tr><th>Metric</th>"));
        let table_words = table
            .word_confidence_scores
            .as_ref()
            .expect("table word scores");
        assert_eq!(table_words.len(), 8);
        assert_eq!(table_words[0].text, "Metric");
        assert_eq!(table_words[0].start_index, 15);
        assert_close(table_words[0].confidence, 0.997_165_906_300_754_4);

        let confidence = page.confidence_scores.as_ref().expect("confidence scores");
        assert_close(
            confidence.average_page_confidence_score,
            0.997_635_817_005_053_8,
        );
        assert_close(
            confidence.minimum_page_confidence_score,
            0.880_696_896_474_982_3,
        );
        let page_words = confidence
            .word_confidence_scores
            .as_ref()
            .expect("page word scores");
        assert_eq!(page_words.len(), 73);
        assert_eq!(page_words[0].text, "#");
        assert_eq!(page_words[0].start_index, 0);
        assert_close(page_words[0].confidence, 0.952_571_443_631_459_4);

        let page = &resp.pages[1];
        assert_eq!(page.index, 1);
        assert_eq!(
            page.header.as_deref(),
            Some("Test Document Header - Page 2")
        );
        assert_eq!(
            page.footer.as_deref(),
            Some("Test Document Footer - Page 2")
        );
        assert!(page.markdown.starts_with("## Appendix and Notes"));
        assert_eq!(page.blocks.as_ref().expect("blocks").len(), 7);
        assert!(page.images.is_empty());
        assert_eq!(page.tables.len(), 1);
        assert_eq!(page.tables[0].id, "tbl-1.html");
        assert_eq!(
            page.confidence_scores
                .as_ref()
                .expect("confidence scores")
                .word_confidence_scores
                .as_ref()
                .expect("word scores")
                .len(),
            37
        );
    }

    #[test]
    fn test_deserialize_pdf_annotation_block_response() {
        let resp: OcrResponse = serde_json::from_str(include_str!(
            "../tests/fixtures/ocr/responses/resp_pdf_annotation_block.json"
        ))
        .expect("deserialization");

        assert_eq!(resp.model.to_string(), "mistral-ocr-4-1");
        let annotation = serde_json::from_str::<Value>(
            resp.document_annotation
                .as_deref()
                .expect("document annotation"),
        )
        .expect("annotation json");
        assert_eq!(annotation["title"], "Quarterly Report Q4 2026");
        assert_eq!(annotation["has_table"], true);
        assert_eq!(resp.usage_info.pages_processed, 1);
        assert_eq!(resp.usage_info.doc_size_bytes, Some(6555));
        assert_eq!(resp.pages.len(), 1);

        let page = &resp.pages[0];
        assert_eq!(page.index, 0);
        assert_eq!(page.header, None);
        assert_eq!(page.footer, None);
        assert_eq!(page.hyperlinks, Some(vec![]));
        assert_eq!(page.tables.len(), 0);

        let blocks = page.blocks.as_ref().expect("blocks");
        assert_eq!(blocks.len(), 12);
        assert!(matches!(&blocks[0], Block::Header(_)));
        assert!(matches!(&blocks[1], Block::Title(_)));
        assert!(matches!(&blocks[2], Block::Text(_)));
        assert!(matches!(&blocks[6], Block::List(_)));
        match &blocks[7] {
            Block::Table { data, table_id } => {
                assert!(table_id.is_none());
                assert!(data.content.starts_with("|  Metric | Value  |"));
            }
            other => panic!("expected table block, got {other:?}"),
        }
        match &blocks[8] {
            Block::Image { data, image_id } => {
                assert_eq!(image_id, "img-0.jpeg");
                let scores = data
                    .confidence_scores
                    .as_ref()
                    .expect("block confidence scores");
                assert_eq!(scores.average_content_confidence_score, None);
                assert_eq!(scores.minimum_content_confidence_score, None);
                assert_close(
                    scores
                        .block_type_confidence_score
                        .expect("block type score"),
                    0.999_977_708_360_517_8,
                );
            }
            other => panic!("expected image block, got {other:?}"),
        }
        assert!(matches!(&blocks[10], Block::Caption(_)));
        assert!(matches!(&blocks[11], Block::Footer(_)));

        assert_eq!(page.images.len(), 2);
        assert_eq!(page.images[0].id, "img-0.jpeg");
        assert_eq!(page.images[1].id, "img-1.jpeg");
        assert_eq!(page.images[0].image_base64, None);
        assert_eq!(page.images[0].image_annotation, None);

        let confidence = page.confidence_scores.as_ref().expect("confidence scores");
        assert_close(
            confidence.average_page_confidence_score,
            0.961_394_447_486_395_1,
        );
        assert_close(
            confidence.minimum_page_confidence_score,
            0.262_591_872_103_014_5,
        );
        assert_eq!(
            confidence
                .word_confidence_scores
                .as_ref()
                .expect("word scores")
                .len(),
            0
        );
    }

    #[test]
    fn test_deserialize_image_url_response() {
        let resp: OcrResponse = serde_json::from_str(include_str!(
            "../tests/fixtures/ocr/responses/resp_image_url_page.json"
        ))
        .expect("deserialization");

        assert_eq!(resp.model.to_string(), "mistral-ocr-2512");
        assert_eq!(resp.document_annotation, None);
        assert_eq!(resp.usage_info.pages_processed, 1);
        assert_eq!(resp.usage_info.doc_size_bytes, Some(2445));
        assert_eq!(resp.pages.len(), 1);

        let page = &resp.pages[0];
        assert_eq!(page.index, 0);
        assert_eq!(page.header, None);
        assert_eq!(page.footer, None);
        assert_eq!(page.markdown, "![img-0.jpeg](img-0.jpeg)\n\nSAMPLE IMAGE");
        let dimensions = page.dimensions.as_ref().expect("dimensions");
        assert_eq!(dimensions.dpi, 200);
        assert_eq!(dimensions.height, 200);
        assert_eq!(dimensions.width, 500);
        assert_eq!(page.blocks.as_ref().expect("blocks").len(), 0);
        assert_eq!(page.tables.len(), 0);
        assert_eq!(page.hyperlinks, Some(vec![]));
        assert_eq!(page.images.len(), 1);
        let image = &page.images[0];
        assert_eq!(image.id, "img-0.jpeg");
        assert_eq!(image.top_left_x, Some(7));
        assert_eq!(image.top_left_y, Some(6));
        assert_eq!(image.bottom_right_x, Some(190));
        assert_eq!(image.bottom_right_y, Some(192));
        assert_eq!(image.image_base64, None);
        assert_eq!(image.image_annotation, None);

        let confidence = page.confidence_scores.as_ref().expect("confidence scores");
        assert_close(
            confidence.average_page_confidence_score,
            0.807_515_878_588_865_1,
        );
        assert_close(
            confidence.minimum_page_confidence_score,
            0.143_341_824_239_952_68,
        );
        assert_eq!(
            confidence
                .word_confidence_scores
                .as_ref()
                .expect("word scores")
                .len(),
            0
        );
    }

    #[test]
    fn test_deserialize_file_id_response() {
        let resp: OcrResponse = serde_json::from_str(include_str!(
            "../tests/fixtures/ocr/responses/resp_file_id.json"
        ))
        .expect("deserialization");

        assert_eq!(resp.model.to_string(), "mistral-ocr-3");
        assert_eq!(resp.document_annotation, None);
        assert_eq!(resp.usage_info.pages_processed, 2);
        assert_eq!(resp.usage_info.doc_size_bytes, Some(6555));
        assert_eq!(resp.pages.len(), 2);

        let page = &resp.pages[0];
        assert_eq!(page.index, 0);
        assert_eq!(
            page.header.as_deref(),
            Some("Test Document Header - Page 1")
        );
        assert_eq!(
            page.footer.as_deref(),
            Some("Test Document Footer - Page 1")
        );
        assert!(page.markdown.starts_with("# Quarterly Report Q4 2026"));
        let dimensions = page.dimensions.as_ref().expect("dimensions");
        assert_eq!(dimensions.dpi, 93);
        assert_eq!(dimensions.height, 1023);
        assert_eq!(dimensions.width, 791);
        assert_eq!(page.blocks.as_ref().expect("blocks").len(), 0);
        assert_eq!(page.tables.len(), 0);
        assert_eq!(page.hyperlinks, Some(vec![]));
        assert!(page.confidence_scores.is_none());
        assert_eq!(page.images.len(), 2);
        assert_eq!(page.images[0].id, "img-0.jpeg");
        assert_eq!(page.images[0].top_left_x, Some(98));
        assert_eq!(page.images[0].top_left_y, Some(559));
        assert_eq!(page.images[0].bottom_right_x, Some(241));
        assert_eq!(page.images[0].bottom_right_y, Some(704));
        assert_eq!(page.images[0].image_base64, None);
        assert_eq!(page.images[1].id, "img-1.jpeg");

        let page = &resp.pages[1];
        assert_eq!(page.index, 1);
        assert_eq!(
            page.header.as_deref(),
            Some("Test Document Header - Page 2")
        );
        assert_eq!(
            page.footer.as_deref(),
            Some("Test Document Footer - Page 2")
        );
        assert!(page.markdown.starts_with("# Appendix and Notes"));
        assert_eq!(page.images.len(), 0);
        assert_eq!(page.tables.len(), 0);
        assert!(page.confidence_scores.is_none());
    }
}
