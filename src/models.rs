use laravel::model::model;
use serde::Deserialize;

/// A PSGC region. Codes are strings to retain leading zeroes.
#[model(table = "regions")]
#[derive(Deserialize)]
pub struct Region {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub region_id: String,
    pub correspondence_code: String,
}

/// A province, district or province-level city.
#[model(table = "provinces")]
#[derive(Deserialize)]
pub struct Province {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub region_id: String,
    pub province_id: String,
    pub correspondence_code: String,
}

/// A city, municipality or submunicipality.
#[model(table = "cities")]
#[derive(Deserialize)]
pub struct City {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub region_id: String,
    pub province_id: String,
    pub city_id: String,
    pub correspondence_code: String,
}

/// A barangay. The full ten-digit `code` is the address's `barangay_id`.
#[model(table = "barangays")]
#[derive(Deserialize)]
pub struct Barangay {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub region_id: String,
    pub province_id: String,
    pub city_id: String,
    pub correspondence_code: String,
}
