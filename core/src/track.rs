use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Point {
    pub x: f32,
    pub z: f32,
}

/// Portion nommée du circuit. `end` peut être plus petit que `start`
/// quand la portion traverse la ligne de départ.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Section {
    pub name: String,
    pub start: f32,
    pub end: f32,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct TrackMap {
    pub outline: Vec<Point>,
    pub sections: Vec<Section>,
}
