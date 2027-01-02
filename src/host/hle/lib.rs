//! Windows host adapter for shared gameplay. `settings` owns shop and phone
//! state; `input` reads the title's GameInput; `modules::xgamesave` observes
//! save calls; `overlay` supplies the furniture editor and prompts.

pub mod input;
pub mod modules;
pub mod overlay;
pub mod runtime;
pub mod settings;
pub mod title;
