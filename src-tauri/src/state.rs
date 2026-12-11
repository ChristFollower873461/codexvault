use std::path::PathBuf;

use parking_lot::Mutex;
use zeroize::Zeroizing;

use crate::models::{KdfMetadata, UnlockedVaultSnapshot, VaultPayload};

#[derive(Default)]
pub struct AppState {
    session: Mutex<Option<VaultSession>>,
}

pub struct VaultSession {
    pub vault_path: PathBuf,
    pub kdf: KdfMetadata,
    pub key: Zeroizing<Vec<u8>>,
    pub payload: VaultPayload,
}

impl AppState {
    pub fn replace_session(&self, session: VaultSession) {
        *self.session.lock() = Some(session);
    }

    pub fn lock(&self) {
        *self.session.lock() = None;
    }

    pub fn snapshot(&self) -> Option<UnlockedVaultSnapshot> {
        self.session
            .lock()
            .as_ref()
            .map(|session| UnlockedVaultSnapshot {
                vault_name: session.payload.vault_name.clone(),
                current_path: session.vault_path.to_string_lossy().to_string(),
                settings: session.payload.settings.clone(),
                entries: session
                    .payload
                    .entries
                    .iter()
                    .map(|entry| entry.to_record())
                    .collect(),
            })
    }

    pub fn with_session<T>(&self, action: impl FnOnce(&VaultSession) -> T) -> Option<T> {
        self.session.lock().as_ref().map(action)
    }

    pub fn with_session_mut<T>(&self, action: impl FnOnce(&mut VaultSession) -> T) -> Option<T> {
        self.session.lock().as_mut().map(action)
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use zeroize::Zeroizing;

    use crate::{
        crypto::default_kdf_metadata,
        models::{EntryStatus, VaultEntry, VaultPayload, VaultSettings},
    };

    use super::{AppState, VaultSession};

    fn sample_session() -> VaultSession {
        VaultSession {
            vault_path: PathBuf::from("/tmp/test-vault.cvault"),
            kdf: default_kdf_metadata(),
            key: Zeroizing::new(vec![7_u8; 32]),
            payload: VaultPayload {
                vault_name: "Test Vault".into(),
                settings: VaultSettings::default(),
                entries: vec![VaultEntry {
                    id: "entry-1".into(),
                    name: "OpenAI".into(),
                    provider: "OpenAI".into(),
                    env_var_name: "OPENAI_API_KEY".into(),
                    secret_value: "sk-hidden-secret".into(),
                    model_family: None,
                    models: vec![],
                    tags: vec!["prod".into()],
                    notes: String::new(),
                    environment: "production".into(),
                    agent_access_tags: vec![],
                    status: EntryStatus::Active,
                    created_at: "2026-03-21T10:00:00Z".into(),
                    updated_at: "2026-03-21T10:00:00Z".into(),
                    rotated_at: None,
                    last_tested_at: None,
                    last_used_at: None,
                }],
            },
        }
    }

    #[test]
    fn app_state_lifecycle_tracks_session_and_clears_on_lock() {
        let state = AppState::default();
        assert!(state.snapshot().is_none());
        assert!(state.with_session(|_| ()).is_none());

        state.replace_session(sample_session());
        let snapshot = state.snapshot().unwrap();
        assert_eq!(snapshot.vault_name, "Test Vault");
        assert_eq!(snapshot.current_path, "/tmp/test-vault.cvault");
        assert_eq!(snapshot.entries.len(), 1);
        assert_eq!(snapshot.entries[0].id, "entry-1");

        state
            .with_session_mut(|session| {
                session.payload.vault_name = "Renamed Vault".into();
            })
            .unwrap();
        assert_eq!(state.snapshot().unwrap().vault_name, "Renamed Vault");

        state.lock();
        assert!(state.snapshot().is_none());
        assert!(state.with_session(|_| ()).is_none());
    }
}
