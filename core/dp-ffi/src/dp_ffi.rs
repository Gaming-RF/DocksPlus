//! UniFFI surface for Swift: DockPlusCore.open/call/subscribe. Generated Swift lands in macos/Shared/gen.

use std::sync::Arc;

uniffi::setup_scaffolding!();

#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum CoreError {
    #[error("{code}: {message}")]
    Failed { code: String, message: String },
}

impl From<dp_core::Error> for CoreError {
    fn from(e: dp_core::Error) -> Self {
        CoreError::Failed {
            code: e.code().to_string(),
            message: e.to_string(),
        }
    }
}

/// Implemented in Swift; called on a core thread, so hop to the main actor before touching UI.
#[uniffi::export(callback_interface)]
pub trait EventListener: Send + Sync {
    fn on_event(&self, topic: String, payload: String);
}

#[derive(uniffi::Object)]
pub struct DockPlusCore {
    core: dp_core::Core,
}

#[uniffi::export]
impl DockPlusCore {
    /// `path`: SQLite file, normally inside the App Group container so the widget extension can read it.
    #[uniffi::constructor]
    pub fn open(path: String) -> Result<Arc<Self>, CoreError> {
        Ok(Arc::new(DockPlusCore {
            core: dp_core::Core::open(std::path::Path::new(&path))?,
        }))
    }

    pub fn call(&self, method: String, args: String) -> Result<String, CoreError> {
        Ok(self.core.call(&method, &args)?)
    }

    pub fn subscribe(&self, listener: Box<dyn EventListener>) -> u64 {
        let l: Arc<dyn EventListener> = Arc::from(listener);
        self.core
            .subscribe(move |e| l.on_event(e.topic.clone(), e.payload.to_string()))
    }

    pub fn unsubscribe(&self, id: u64) {
        self.core.unsubscribe(id)
    }

    pub fn api_version(&self) -> u32 {
        dp_core::API_VERSION
    }
}
