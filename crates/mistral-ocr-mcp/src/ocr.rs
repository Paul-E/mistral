use rmcp::{tool_router, tool, tool_handler, handler::server::{ServerHandler, wrapper::Parameters}};
use mistral_types::ocr::{OcrRequest, OcrResponse};

struct Ocr;


#[tool_router]
impl Ocr {
    #[tool(name = "ocr_document", description = "Apply OCR to a document or image", annotations(read_only_hint = true))]
    pub async fn ocr_document(request: Parameters<OcrRequest>) -> Result<OcrResponse, ()> {

    }
}

#[tool_handler]
impl ServerHandler for Ocr {}