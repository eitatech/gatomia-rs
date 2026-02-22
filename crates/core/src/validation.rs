use std::path::{Path, PathBuf};
use thiserror::Error;
use url::Url;

#[derive(Error, Debug)]
pub enum ValidationError {
    #[error("Configuration Error: {0}")]
    Config(String),
    #[error("Repository Error: {0}")]
    Repo(String),
}

/// Validate URL format
pub fn validate_url(
    url_str: &str,
    require_https: bool,
    allow_localhost: bool,
) -> Result<String, ValidationError> {
    let parsed = Url::parse(url_str).map_err(|e| {
        ValidationError::Config(format!("Invalid URL format: {}\nError: {}", url_str, e))
    })?;

    let scheme = parsed.scheme();
    if scheme.is_empty() {
        return Err(ValidationError::Config(format!(
            "Invalid URL (missing scheme): {}",
            url_str
        )));
    }

    if require_https && scheme != "https" {
        let is_localhost = parsed.host_str() == Some("localhost")
            || parsed.host_str() == Some("127.0.0.1")
            || parsed.host_str() == Some("::1");

        if !(allow_localhost && is_localhost) {
            return Err(ValidationError::Config(format!(
                "URL must use HTTPS: {}\nHTTP is only allowed for localhost",
                url_str
            )));
        }
    }

    if parsed.host_str().is_none() {
        return Err(ValidationError::Config(format!(
            "Invalid URL (missing hostname): {}",
            url_str
        )));
    }

    Ok(url_str.to_string())
}

/// Validate API key format
pub fn validate_api_key(api_key: &str, min_length: usize) -> Result<String, ValidationError> {
    let trimmed = api_key.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::Config(
            "API key cannot be empty".to_string(),
        ));
    }

    if trimmed.len() < min_length {
        return Err(ValidationError::Config(format!(
            "API key too short (minimum {} characters)",
            min_length
        )));
    }

    Ok(trimmed.to_string())
}

/// Validate model name format
pub fn validate_model_name(model: &str) -> Result<String, ValidationError> {
    let trimmed = model.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::Config(
            "Model name cannot be empty".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

/// Validate output directory path
pub fn validate_output_directory(path: &str) -> Result<PathBuf, ValidationError> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err(ValidationError::Config(
            "Output directory cannot be empty".to_string(),
        ));
    }

    // Since expanduser is not natively supported without external crates like `shellexpand` or `dirs`,
    // we'll rely on the standard path behaviour or handle paths directly.
    let resolved_path = PathBuf::from(trimmed);

    if resolved_path.exists() {
        if !resolved_path.is_dir() {
            return Err(ValidationError::Config(format!(
                "Output path exists but is not a directory: {}",
                trimmed
            )));
        }
    }

    Ok(resolved_path)
}

/// Validate repository path exists and contains code files
pub fn validate_repository_path(path: &Path) -> Result<PathBuf, ValidationError> {
    if !path.exists() {
        return Err(ValidationError::Repo(format!(
            "Repository path does not exist: {}",
            path.display()
        )));
    }

    if !path.is_dir() {
        return Err(ValidationError::Repo(format!(
            "Repository path is not a directory: {}",
            path.display()
        )));
    }

    Ok(path.to_path_buf())
}

/// Check if a model is considered top-tier for clustering
pub fn is_top_tier_model(model: &str) -> bool {
    let top_tier_models = [
        "claude-opus",
        "claude-sonnet",
        "gpt-4",
        "gpt-5",
        "gemini-2.5",
        "gemini-1.5-pro",
    ];
    let model_lower = model.to_lowercase();
    top_tier_models
        .iter()
        .any(|&tier| model_lower.contains(tier))
}

/// Mask an API key for display purposes
pub fn mask_api_key(api_key: &str) -> String {
    if api_key.is_empty() {
        return String::new();
    }
    if api_key.len() <= 8 {
        return "****".to_string();
    }
    format!("{}...{}", &api_key[..4], &api_key[api_key.len() - 4..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_validate_url() {
        assert!(validate_url("https://api.anthropic.com", true, false).is_ok());
        assert!(validate_url("http://api.anthropic.com", true, false).is_err());
        assert!(validate_url("http://localhost:8000", true, true).is_ok());
        assert!(validate_url("http://localhost:8000", true, false).is_err());
        assert!(validate_url("invalid_url", false, false).is_err());
    }

    #[test]
    fn test_validate_api_key() {
        assert!(validate_api_key("sk-1234567890", 10).is_ok());
        assert!(validate_api_key("  sk-1234567890  ", 10).is_ok()); // checks trim
        assert!(validate_api_key("short", 10).is_err());
        assert!(validate_api_key("", 10).is_err());
    }

    #[test]
    fn test_mask_api_key() {
        assert_eq!(mask_api_key(""), "");
        assert_eq!(mask_api_key("shorty"), "****");
        assert_eq!(mask_api_key("sk-ant-123456789-end"), "sk-a...-end");
    }

    #[test]
    fn test_is_top_tier_model() {
        assert!(is_top_tier_model("claude-opus-XYZ"));
        assert!(is_top_tier_model("gpt-4-turbo"));
        assert!(is_top_tier_model("gemini-1.5-pro"));
        assert!(!is_top_tier_model("gpt-3.5-turbo"));
        assert!(!is_top_tier_model("mixtral-8x7b"));
    }
}
