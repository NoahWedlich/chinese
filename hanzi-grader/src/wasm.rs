use serde::Serialize;
use wasm_bindgen::prelude::*;

use crate::hanzi::{GradingConfig, GradingResult, Point, Word};
use crate::reference::ReferenceCollection;

#[derive(Debug, Serialize)]
pub struct CharacterInfoResponse {
    pub character: char,
    pub stroke_count: usize,
    pub outline_svgs: Vec<String>,
    pub medians: Vec<Vec<Point>>,
}

#[derive(Debug, Serialize)]
pub struct WordGradeResponse {
    pub result: GradingResult,
    pub outline_svgs: Vec<Vec<String>>,
    pub medians: Vec<Vec<Point>>,
}

#[wasm_bindgen]
pub struct GraderEngine {
    collection: ReferenceCollection,
}

#[wasm_bindgen]
impl GraderEngine {
    #[wasm_bindgen(constructor)]
    pub fn new(bin_data: &[u8]) -> Result<GraderEngine, JsValue> {
        let collection = ReferenceCollection::from_bytes(bin_data)
            .map_err(|e| JsValue::from_str(&format!("Failed to deserialize binary refs: {}", e)))?;
        Ok(GraderEngine { collection })
    }

    pub fn character_count(&self) -> usize {
        self.collection.characters.len()
    }

    pub fn default_config() -> Result<JsValue, JsValue> {
        serde_wasm_bindgen::to_value(&GradingConfig::default())
            .map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn get_character_info(&self, ch: char) -> Result<JsValue, JsValue> {
        let reference = self
            .collection
            .characters
            .get(&ch)
            .ok_or_else(|| JsValue::from_str(&format!("Character '{}' not found", ch)))?;

        let info = CharacterInfoResponse {
            character: reference.character,
            stroke_count: reference.medians.len(),
            outline_svgs: reference.outline_svgs.clone(),
            medians: reference.medians.clone(),
        };

        serde_wasm_bindgen::to_value(&info).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn grade_word(
        &self,
        word: &str,
        raw_strokes_js: JsValue,
        config_js: JsValue,
    ) -> Result<JsValue, JsValue> {
        let raw_strokes: Vec<Vec<Point>> = serde_wasm_bindgen::from_value(raw_strokes_js)
            .map_err(|e| JsValue::from_str(&format!("Invalid strokes payload: {}", e)))?;

        let config: GradingConfig = serde_wasm_bindgen::from_value(config_js)
            .map_err(|e| JsValue::from_str(&format!("Invalid config payload: {}", e)))?;

        let clean_strokes: Vec<Vec<Point>> = raw_strokes
            .into_iter()
            .filter(|s| s.len() >= 2)
            .collect();

        let targets = self
            .collection
            .build_word_targets(word, config.min_scale, config.min_dist, config.max_dist)
            .map_err(|e| JsValue::from_str(&e))?;

        let outline_svgs: Vec<Vec<String>> = word
            .chars()
            .filter_map(|ch| self.collection.characters.get(&ch))
            .map(|r| r.outline_svgs.clone())
            .collect();

        let user_word = Word::new(clean_strokes.clone());
        let result = user_word.grade(&targets, &config);

        let response = WordGradeResponse {
            result,
            outline_svgs,
            medians: clean_strokes
        };

        serde_wasm_bindgen::to_value(&response).map_err(|e| JsValue::from_str(&e.to_string()))
    }

    pub fn export_bin(&self) -> Result<Vec<u8>, JsValue> {
        self.collection
            .to_bytes()
            .map_err(|e| JsValue::from_str(&format!("Failed to serialize binary refs: {}", e)))
    }
}
