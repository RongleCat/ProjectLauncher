mod launcher_service;
mod library;
mod models;
mod scanner;
mod search;
mod type_detector;
mod ui;

use nsh_core::prelude::*;

#[native_module("project-launcher/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

#[component]
pub fn App() -> impl IntoElement {
    ui::root()
}

#[cfg(test)]
mod tests;
