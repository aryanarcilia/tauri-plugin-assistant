use tauri::{
  plugin::{Builder, TauriPlugin},
  Manager, Runtime,
};

pub use models::*;

#[cfg(desktop)]
mod desktop;
#[cfg(mobile)]
mod mobile;

mod commands;
mod error;
mod models;

pub use error::{Error, Result};

#[cfg(desktop)]
use desktop::Assistant;
#[cfg(mobile)]
use mobile::Assistant;

/// Extensions to [`tauri::App`], [`tauri::AppHandle`] and [`tauri::Window`] to access the assistant APIs.
pub trait AssistantExt<R: Runtime> {
  fn assistant(&self) -> &Assistant<R>;
}

impl<R: Runtime, T: Manager<R>> crate::AssistantExt<R> for T {
  fn assistant(&self) -> &Assistant<R> {
    self.state::<Assistant<R>>().inner()
  }
}

/// Initializes the plugin.
pub fn init<R: Runtime>() -> TauriPlugin<R> {
  Builder::new("assistant")
    .invoke_handler(tauri::generate_handler![commands::ping])
    .setup(|app, api| {
      #[cfg(mobile)]
      let assistant = mobile::init(app, api)?;
      #[cfg(desktop)]
      let assistant = desktop::init(app, api)?;
      app.manage(assistant);
      Ok(())
    })
    .build()
}
