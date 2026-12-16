use laravel::{
    Result,
    db::{self, FromRow},
};
use serde::Serialize;

use crate::{AddressConfig, AddressTables, Barangay, City, Province, Region};

/// The five nullable columns added by [`crate::AddressColumns::address`].
/// Use `#[embed(prefix = "")]` on a Laravel model field, or parse a submitted
/// form with `request.parse::<Address>()?`. Applications supply validation rules.
#[laravel::input]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, db::Embed)]
pub struct Address {
    pub street: Option<String>,
    pub barangay_id: Option<String>,
    pub city_id: Option<String>,
    pub province_id: Option<String>,
    pub region_id: Option<String>,
}

/// Resolve the four address relationships on an application model.
///
/// ```
/// use laravel::model::model;
/// use laravel_address::{Address, HasAddress};
///
/// #[model]
/// pub struct Office {
///     pub id: i64,
///     #[embed(prefix = "")]
///     pub location: Address,
/// }
///
/// impl HasAddress for Office {
///     fn address_fields(&self) -> &Address { &self.location }
/// }
/// ```
pub trait HasAddress: Sync {
    fn address_fields(&self) -> &Address;

    fn region(&self) -> impl Future<Output = Result<Option<Region>>> + Send {
        related(
            |tables| tables.region,
            "region_id",
            self.address_fields().region_id.as_deref(),
        )
    }

    fn province(&self) -> impl Future<Output = Result<Option<Province>>> + Send {
        related(
            |tables| tables.province,
            "province_id",
            self.address_fields().province_id.as_deref(),
        )
    }

    fn city(&self) -> impl Future<Output = Result<Option<City>>> + Send {
        related(
            |tables| tables.city,
            "city_id",
            self.address_fields().city_id.as_deref(),
        )
    }

    fn barangay(&self) -> impl Future<Output = Result<Option<Barangay>>> + Send {
        related(
            |tables| tables.barangay,
            "code",
            self.address_fields().barangay_id.as_deref(),
        )
    }

    /// Match the PHP accessor's punctuation, including when a relationship is missing.
    fn address(&self) -> impl Future<Output = Result<String>> + Send {
        async move {
            let street = self.address_fields().street.as_deref().unwrap_or_default();
            let barangay = self.barangay().await?.map(|b| b.name).unwrap_or_default();
            let city = self.city().await?.map(|c| c.name).unwrap_or_default();
            let province = self.province().await?.map(|p| p.name).unwrap_or_default();
            Ok(format!("{street} {barangay}, {city}, {province}"))
        }
    }
}

impl HasAddress for Address {
    fn address_fields(&self) -> &Address {
        self
    }
}

async fn related<T: FromRow>(
    table: fn(AddressTables) -> &'static str,
    key: &str,
    value: Option<&str>,
) -> Result<Option<T>> {
    let Some(value) = value else {
        return Ok(None);
    };
    let tables = laravel::config().section::<AddressConfig>().models;
    db::table(table(tables))
        .filter(db::col(key).eq(value))
        .first()
        .await
}
