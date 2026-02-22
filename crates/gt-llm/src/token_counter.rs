use tiktoken_rs::get_bpe_from_model;

pub struct TokenCounter;

impl TokenCounter {
    pub fn count_tokens(text: &str) -> usize {
        // We use "gpt-4" as the baseline counting model matching original python logic
        if let Ok(bpe) = get_bpe_from_model("gpt-4") {
            let tokens = bpe.encode_with_special_tokens(text);
            tokens.len()
        } else {
            // Fallback estimation (roughly 4 characters per token)
            text.len() / 4
        }
    }
}
