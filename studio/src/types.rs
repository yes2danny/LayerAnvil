use serde_json::Value;
use std::collections::BTreeMap;
#[derive(Default, Clone, Debug)]
pub struct Mesh {
    pub vertices: Vec<[f64; 3]>,
    pub faces: Vec<[u32; 3]>,
}
#[derive(Default, Clone, Debug)]
pub struct Part {
    pub name: String,
    pub color: String,
    pub mesh: Mesh,
}
#[derive(Default, Clone, Debug)]
pub struct Model {
    // Retain the exact STL that passed read-back checks for export.
    pub checked_stl: Vec<u8>,
    pub mesh: Mesh,
    pub colors: Vec<(usize, String, i32)>,
    pub parts: Vec<Part>,
    pub report: Value,
    pub files: BTreeMap<String, Vec<u8>>,
    pub shapes: Option<Value>,
    pub surface: Vec<u8>,
}
