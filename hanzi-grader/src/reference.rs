use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::path::Path;

use crate::hanzi::{Character, Point};

#[derive(Debug, Deserialize)]
struct RawHanziEntry {
    character: char,
    strokes: Vec<String>,
    medians: Vec<Vec<[f32; 2]>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HanziReference {
    pub character: char,
    pub medians: Vec<Vec<Point>>,
    pub outline_svgs: Vec<String>,
}

impl HanziReference {
    pub fn to_character(&self, min_scale: f32, min_dist: f32, max_dist: f32) -> Character {
        Character::new(
            self.medians.clone(),
            min_scale,
            min_dist,
            max_dist,
        )
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ReferenceCollection {
    pub characters: HashMap<char, HanziReference>,
}

impl ReferenceCollection {
    pub fn new() -> Self {
        Self {
            characters: HashMap::new(),
        }
    }

    pub fn from_text_file<R: Read>(
        reader: R
    ) -> Result<Self, serde_json::Error> {
        let buf = BufReader::new(reader);
        let mut characters = HashMap::new();

        for line in buf.lines() {
            let line = line.expect("I/O error reading graphics.txt");
            if line.trim().is_empty() {
                continue;
            }

            let raw: RawHanziEntry = serde_json::from_str(&line)?;

            if raw.medians.is_empty() || raw.medians.iter().any(|s| s.len() < 2) {
                continue;
            }

            let medians: Vec<Vec<Point>> = raw
                .medians
                .into_iter()
                .map(|stroke| {
                    stroke
                        .into_iter()
                        .map(|[x, y]| Point::new(x, 900.0 - y))
                        .collect()
                })
                .collect();

            characters.insert(
                raw.character,
                HanziReference {
                    character: raw.character,
                    medians,
                    outline_svgs: raw.strokes,
                },
            );
        }

        Ok(Self { characters })
    }

    pub fn load_from_json<P: AsRef<Path>>(path: P) -> Result<Self, Box<dyn std::error::Error>> {
        let file = File::open(path)?;
        let collection = serde_json::from_reader(BufReader::new(file))?;
        Ok(collection)
    }

    pub fn save_to_json<P: AsRef<Path>>(&self, path: P) -> Result<(), Box<dyn std::error::Error>> {
        let file = File::create(path)?;
        let mut writer = BufWriter::new(file);
        serde_json::to_writer(&mut writer, self)?;
        writer.flush()?;
        Ok(())
    }
    
    pub fn to_bytes(&self) -> Result<Vec<u8>, postcard::Error> {
        postcard::to_stdvec(self)
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, postcard::Error> {
        postcard::from_bytes(bytes)
    }

    pub fn save_to_bin<P: AsRef<Path>>(&self, path: P) -> Result<(), Box<dyn std::error::Error>> {
        let bytes = self.to_bytes()?;
        std::fs::write(path, bytes)?;
        Ok(())
    }

    pub fn load_from_bin<P: AsRef<Path>>(path: P) -> Result<Self, Box<dyn std::error::Error>> {
        let bytes = std::fs::read(path)?;
        let collection = Self::from_bytes(&bytes)?;
        Ok(collection)
    }

    pub fn build_word_targets(
        &self,
        word: &str,
        min_scale: f32,
        min_dist: f32,
        max_dist: f32,
    ) -> Result<Vec<Character>, String> {
        word.chars()
            .map(|ch| {
                self.characters
                    .get(&ch)
                    .map(|r| r.to_character(min_scale, min_dist, max_dist))
                    .ok_or_else(|| format!("Character '{}' not found in reference collection", ch))
            })
            .collect()
    }
}
