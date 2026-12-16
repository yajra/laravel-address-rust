use std::time::Duration;

use laravel::{
    Result, cache,
    db::{self, FromRow, col},
};
use serde::{Serialize, de::DeserializeOwned};

use crate::{AddressConfig, AddressTables, Barangay, City, Province, Region};

/// Cached lookup queries. Inject this service in a handler with
/// `Inject<AddressLookup>`. All codes are compared as strings.
#[derive(Clone, Debug)]
pub struct AddressLookup {
    pub(crate) tables: AddressTables,
    pub(crate) prefix: String,
    ttl: Option<Duration>,
}

impl AddressLookup {
    pub fn new(config: &AddressConfig) -> Self {
        Self {
            tables: config.models,
            prefix: config.prefix.clone(),
            ttl: config.cache_ttl,
        }
    }

    /// All regions, in ascending region ID order.
    pub async fn regions(&self) -> Result<Vec<Region>> {
        self.list("regions.all", self.tables.region, &[], "region_id")
            .await
    }

    /// All provinces, in publication order.
    pub async fn provinces(&self) -> Result<Vec<Province>> {
        self.list("provinces", self.tables.province, &[], "id")
            .await
    }

    pub async fn provinces_by_region(&self, region: &str) -> Result<Vec<Province>> {
        self.list(
            "provinces",
            self.tables.province,
            &[("region_id", region)],
            "name",
        )
        .await
    }

    pub async fn cities_by_province(&self, province: &str) -> Result<Vec<City>> {
        self.list(
            "cities",
            self.tables.city,
            &[("province_id", province)],
            "name",
        )
        .await
    }

    pub async fn cities_by_region(&self, region: &str) -> Result<Vec<City>> {
        self.list(
            "cities.region",
            self.tables.city,
            &[("region_id", region)],
            "name",
        )
        .await
    }

    pub async fn cities_by_region_and_province(
        &self,
        region: &str,
        province: &str,
    ) -> Result<Vec<City>> {
        self.list(
            "cities",
            self.tables.city,
            &[("region_id", region), ("province_id", province)],
            "name",
        )
        .await
    }

    pub async fn barangays_by_city(&self, city: &str) -> Result<Vec<Barangay>> {
        self.list(
            "barangays",
            self.tables.barangay,
            &[("city_id", city)],
            "name",
        )
        .await
    }

    pub async fn barangays_by_region_province_and_city(
        &self,
        region: &str,
        province: &str,
        city: &str,
    ) -> Result<Vec<Barangay>> {
        self.list(
            "barangays",
            self.tables.barangay,
            &[
                ("region_id", region),
                ("province_id", province),
                ("city_id", city),
            ],
            "name",
        )
        .await
    }

    async fn list<T: FromRow + Serialize + DeserializeOwned>(
        &self,
        base: &str,
        table: &str,
        filters: &[(&str, &str)],
        order: &str,
    ) -> Result<Vec<T>> {
        let mut key = base.to_owned();
        let mut query = db::table(table).order_by(order);
        for &(column, value) in filters {
            // Keep distinct cache keys for a single ID and a multi-part lookup.
            if value.is_empty() || value.len() > 7 || !value.bytes().all(|c| c.is_ascii_digit()) {
                return Ok(Vec::new());
            }
            query = query.filter(col(column).eq(value));
            key.push('.');
            key.push_str(value);
        }

        match self.ttl {
            Some(ttl) => {
                if self.tables != AddressTables::default() {
                    key = format!("{table}:{key}");
                }
                cache::remember(&key, ttl, || query.get::<T>()).await
            }
            None => query.get::<T>().await,
        }
    }
}
