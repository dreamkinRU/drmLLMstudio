use crate::gguf::{inspect_architecture, inspect_model_parameters, inspect_name};
use serde::Serialize;
use serde_json::Value;
use std::fmt::{Display, Formatter};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

const MAX_METADATA_BYTES: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
pub enum CatalogKind {
    #[serde(rename = "ollama")]
    Ollama,
    #[serde(rename = "huggingFace")]
    HuggingFace,
    #[serde(rename = "lmStudio")]
    LmStudio,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogMetadata {
    pub adapter: CatalogKind,
    pub name: Option<String>,
    pub revision: Option<String>,
    pub architecture: Option<String>,
    pub context_length: Option<u32>,
    pub layers: Option<u32>,
    pub parameter_count: Option<String>,
    pub file_type: Option<u32>,
    pub quantization: Option<String>,
    pub declared_sha256: Option<String>,
    pub declared_size_bytes: Option<String>,
}

impl CatalogMetadata {
    pub fn new(adapter: CatalogKind) -> Self {
        Self {
            adapter,
            name: None,
            revision: None,
            architecture: None,
            context_length: None,
            layers: None,
            parameter_count: None,
            file_type: None,
            quantization: None,
            declared_sha256: None,
            declared_size_bytes: None,
        }
    }

    pub fn merge_missing(&mut self, other: Self) {
        if self.name.is_none() {
            self.name = other.name;
        }
        if self.revision.is_none() {
            self.revision = other.revision;
        }
        if self.architecture.is_none() {
            self.architecture = other.architecture;
        }
        if self.context_length.is_none() {
            self.context_length = other.context_length;
        }
        if self.layers.is_none() {
            self.layers = other.layers;
        }
        if self.parameter_count.is_none() {
            self.parameter_count = other.parameter_count;
        }
        if self.file_type.is_none() {
            self.file_type = other.file_type;
        }
        if self.quantization.is_none() {
            self.quantization = other.quantization;
        }
        if self.declared_sha256.is_none() {
            self.declared_sha256 = other.declared_sha256;
        }
        if self.declared_size_bytes.is_none() {
            self.declared_size_bytes = other.declared_size_bytes;
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CatalogError {
    InvalidMetadata,
    TooLarge,
    Io,
    Unsupported,
}

impl Display for CatalogError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        let message = match self {
            Self::InvalidMetadata => "invalid catalog metadata",
            Self::TooLarge => "catalog metadata exceeds the bounded read limit",
            Self::Io => "catalog metadata read failed",
            Self::Unsupported => "unsupported catalog operation",
        };
        formatter.write_str(message)
    }
}

impl std::error::Error for CatalogError {}

fn text(value: &Value) -> Option<String> {
    let text = value.as_str()?.trim();
    (!text.is_empty() && text.len() <= 256 && !text.chars().any(char::is_control))
        .then(|| text.to_owned())
}

fn u32_field(value: Option<&Value>) -> Option<u32> {
    u32::try_from(value?.as_u64()?).ok()
}

fn digest(value: Option<&Value>) -> Option<String> {
    let digest = value?.as_str()?.strip_prefix("sha256:")?;
    (digest.len() == 64 && digest.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| digest.to_ascii_lowercase())
}

pub fn parse_ollama_manifest(raw: &[u8]) -> Result<CatalogMetadata, CatalogError> {
    if raw.len() as u64 > MAX_METADATA_BYTES {
        return Err(CatalogError::TooLarge);
    }
    let manifest: Value = serde_json::from_slice(raw).map_err(|_| CatalogError::InvalidMetadata)?;
    let layers = manifest["layers"]
        .as_array()
        .ok_or(CatalogError::InvalidMetadata)?;
    if layers.is_empty() || layers.len() > 64 {
        return Err(CatalogError::InvalidMetadata);
    }
    let layer = layers
        .iter()
        .find(|layer| layer["mediaType"].as_str() == Some("application/vnd.ollama.image.model"))
        .ok_or(CatalogError::InvalidMetadata)?;
    let mut metadata = CatalogMetadata::new(CatalogKind::Ollama);
    metadata.declared_sha256 =
        Some(digest(layer.get("digest")).ok_or(CatalogError::InvalidMetadata)?);
    metadata.declared_size_bytes = layer
        .get("size")
        .and_then(Value::as_u64)
        .map(|size| size.to_string());
    Ok(metadata)
}

pub fn parse_huggingface_config(raw: &[u8]) -> Result<CatalogMetadata, CatalogError> {
    if raw.len() as u64 > MAX_METADATA_BYTES {
        return Err(CatalogError::TooLarge);
    }
    let config: Value = serde_json::from_slice(raw).map_err(|_| CatalogError::InvalidMetadata)?;
    if !config.is_object() {
        return Err(CatalogError::InvalidMetadata);
    }
    let mut metadata = CatalogMetadata::new(CatalogKind::HuggingFace);
    metadata.architecture = text(&config["model_type"])
        .or_else(|| config["architectures"].as_array()?.first().and_then(text));
    metadata.context_length = ["max_position_embeddings", "n_positions", "seq_length"]
        .iter()
        .find_map(|key| u32_field(config.get(*key)));
    metadata.layers = ["num_hidden_layers", "n_layer", "num_layers"]
        .iter()
        .find_map(|key| u32_field(config.get(*key)));
    metadata.quantization = text(&config["quantization_config"]["quant_method"]);
    Ok(metadata)
}

pub fn read_metadata_file(path: &Path) -> Result<Vec<u8>, CatalogError> {
    let metadata = std::fs::symlink_metadata(path).map_err(|_| CatalogError::Io)?;
    if !metadata.file_type().is_file() {
        return Err(CatalogError::Unsupported);
    }
    if metadata.len() > MAX_METADATA_BYTES {
        return Err(CatalogError::TooLarge);
    }
    let file = File::open(path).map_err(|_| CatalogError::Io)?;
    let mut raw = Vec::new();
    file.take(MAX_METADATA_BYTES + 1)
        .read_to_end(&mut raw)
        .map_err(|_| CatalogError::Io)?;
    if raw.len() as u64 > MAX_METADATA_BYTES {
        return Err(CatalogError::TooLarge);
    }
    Ok(raw)
}

pub fn read_ollama_manifest(path: &Path) -> Result<CatalogMetadata, CatalogError> {
    parse_ollama_manifest(&read_metadata_file(path)?)
}

pub fn read_huggingface_config(path: &Path) -> Result<CatalogMetadata, CatalogError> {
    parse_huggingface_config(&read_metadata_file(path)?)
}

pub fn inspect_gguf_path(
    path: &Path,
    adapter: CatalogKind,
) -> Result<CatalogMetadata, CatalogError> {
    let metadata = std::fs::symlink_metadata(path).map_err(|_| CatalogError::Io)?;
    if !metadata.file_type().is_file() {
        return Err(CatalogError::Unsupported);
    }
    let mut file = File::open(path).map_err(|_| CatalogError::Io)?;
    let architecture =
        inspect_architecture(&mut file).map_err(|_| CatalogError::InvalidMetadata)?;
    file.seek(SeekFrom::Start(0))
        .map_err(|_| CatalogError::Io)?;
    let mut result = CatalogMetadata::new(adapter);
    result.name = inspect_name(&mut file).ok().flatten().and_then(|value| {
        let value = Value::String(value);
        text(&value)
    });
    result.architecture = architecture.clone();
    if let Some(architecture) = architecture {
        file.seek(SeekFrom::Start(0))
            .map_err(|_| CatalogError::Io)?;
        let parameters = inspect_model_parameters(&mut file, &architecture);
        result.context_length = parameters
            .context_length
            .and_then(|value| u32::try_from(value).ok());
        result.layers = parameters
            .layers
            .and_then(|value| u32::try_from(value).ok());
        result.parameter_count = parameters.parameter_count.map(|value| value.to_string());
        result.file_type = parameters
            .file_type
            .and_then(|value| u32::try_from(value).ok());
    }
    Ok(result)
}
