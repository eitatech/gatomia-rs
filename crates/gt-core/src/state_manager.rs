use anyhow::Result;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const STATE_FILENAME: &str = "generation_state.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModuleState {
    pub status: String,
    pub hash: String,
    pub timestamp: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StateMetadata {
    pub created_at: DateTime<Utc>,
    pub last_run: Option<DateTime<Utc>>,
    pub structure_hash: Option<String>,
    pub commit_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GenerationState {
    pub modules: HashMap<String, ModuleState>,
    pub metadata: StateMetadata,
}

impl Default for GenerationState {
    fn default() -> Self {
        Self {
            modules: HashMap::new(),
            metadata: StateMetadata {
                created_at: Utc::now(),
                last_run: None,
                structure_hash: None,
                commit_id: None,
            },
        }
    }
}

pub struct StateManager {
    working_dir: PathBuf,
    state_path: PathBuf,
    pub state: GenerationState,
}

impl StateManager {
    pub fn new<P: AsRef<Path>>(working_dir: P) -> Self {
        let working_dir = working_dir.as_ref().to_path_buf();
        let state_path = working_dir.join(STATE_FILENAME);
        let state = Self::load_state(&state_path).unwrap_or_default();

        Self {
            working_dir,
            state_path,
            state,
        }
    }

    fn load_state(path: &Path) -> Result<GenerationState> {
        if path.exists() {
            let content = fs::read_to_string(path)?;
            let state: GenerationState = serde_json::from_str(&content)?;
            return Ok(state);
        }
        anyhow::bail!("State file not found")
    }

    pub fn save_state(&mut self) -> Result<()> {
        self.state.metadata.last_run = Some(Utc::now());
        fs::create_dir_all(&self.working_dir)?;
        let json = serde_json::to_string_pretty(&self.state)?;
        fs::write(&self.state_path, json)?;
        Ok(())
    }

    pub fn is_module_up_to_date(&self, module_name: &str, current_hash: &str) -> bool {
        if let Some(module_data) = self.state.modules.get(module_name) {
            if module_data.status == "completed" {
                return module_data.hash == current_hash;
            }
        }
        false
    }

    pub fn update_module_state(
        &mut self,
        module_name: &str,
        hash_value: &str,
        status: &str,
    ) -> Result<()> {
        self.state.modules.insert(
            module_name.to_string(),
            ModuleState {
                status: status.to_string(),
                hash: hash_value.to_string(),
                timestamp: Utc::now(),
            },
        );
        self.save_state()
    }

    pub fn calculate_structure_hash(&self, leaf_nodes: &[String]) -> String {
        let mut sorted_files = leaf_nodes.to_vec();
        sorted_files.sort();
        let content = sorted_files.join("\n");
        let digest = md5::compute(content.as_bytes());
        format!("{:x}", digest)
    }

    pub fn get_last_structure_hash(&self) -> Option<String> {
        self.state.metadata.structure_hash.clone()
    }

    pub fn set_structure_hash(&mut self, hash_value: &str) -> Result<()> {
        self.state.metadata.structure_hash = Some(hash_value.to_string());
        self.save_state()
    }

    pub fn get_last_commit_id(&self) -> Option<String> {
        self.state.metadata.commit_id.clone()
    }

    pub fn set_commit_id(&mut self, commit_id: &str) -> Result<()> {
        self.state.metadata.commit_id = Some(commit_id.to_string());
        self.save_state()
    }

    pub fn clear_state(&mut self) -> Result<()> {
        self.state = GenerationState::default();
        self.save_state()
    }
}

pub fn calculate_file_hash(file_path: &Path) -> String {
    let mut file = match fs::File::open(file_path) {
        Ok(f) => f,
        Err(_) => return String::new(),
    };
    let mut hasher = Sha256::new();
    let mut buffer = [0; 4096];

    while let Ok(n) = file.read(&mut buffer) {
        if n == 0 {
            break;
        }
        hasher.update(&buffer[..n]);
    }

    hex::encode(hasher.finalize())
}
