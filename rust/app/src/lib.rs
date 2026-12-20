mod app;
mod color_swatches;
mod fonts;
mod formatter;
mod migration;
mod platform;
mod preview;
mod project_search;
mod syntax;
mod theme;

pub use app::EditorApp;

#[cfg(target_arch = "wasm32")]
mod web {
    use super::EditorApp;
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen]
    pub struct WebHandle {
        runner: eframe::WebRunner,
    }

    #[wasm_bindgen]
    impl WebHandle {
        #[wasm_bindgen(constructor)]
        pub fn new() -> Self {
            Self {
                runner: eframe::WebRunner::new(),
            }
        }

        pub async fn start(&self, canvas: web_sys::HtmlCanvasElement) -> Result<(), JsValue> {
            self.runner
                .start(
                    canvas,
                    eframe::WebOptions::default(),
                    Box::new(|cc| Ok(Box::new(EditorApp::new(cc)))),
                )
                .await
        }
    }
}
