use schemars::{JsonSchema as JsonSchemaDerive, Schema};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchemaDerive)]
#[serde(rename_all = "snake_case")]
pub struct JsonSchema {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub name: String,
    pub schema: Schema,
    pub strict: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize, JsonSchemaDerive)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ResponseFormat {
    Text,
    /// Setting to `JsonObject` enables JSON mode, which guarantees the message the model generates
    /// is in JSON. When using JSON mode you MUST also instruct the model to produce JSON yourself
    /// with a system or a user message
    JsonObject,
    /// Setting to `JsonSchema` enables JSON schema mode, which guarantees the message the model
    /// generates is in JSON and follows the schema you provide. Note: on third-party models
    /// (for example GLM), the schema is still enforced, but field descriptions may not influence
    /// the output; put field-level requirements in the prompt.
    JsonSchema {
        json_schema: JsonSchema,
    },
}
