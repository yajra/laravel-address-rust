use std::time::Duration;

use crate::Publication;

/// Application configuration for the `address` package.
/// Override fields with `config.section_mut::<AddressConfig>()` in `with_config`.
#[derive(Clone, Debug)]
pub struct AddressConfig {
    /// Base path for the six lookup endpoints.
    pub prefix: String,
    /// The web group and authentication are both on by default.
    pub middleware: Middleware,
    /// Table mapping used by the package migrations, seeder and lookups.
    pub models: AddressTables,
    /// Source workbook for the address seeder.
    pub publication: Publication,
    /// Skip the package migrations if the application already owns these tables.
    pub migrations: bool,
    /// Laravel requires a finite duration. Set to `None` to bypass the cache.
    pub cache_ttl: Option<Duration>,
}

impl Default for AddressConfig {
    fn default() -> Self {
        Self {
            prefix: "/api/address".into(),
            middleware: Middleware::WebAuth,
            models: AddressTables::default(),
            publication: Publication::default(),
            migrations: true,
            cache_ttl: Some(Duration::from_secs(365 * 24 * 60 * 60)),
        }
    }
}

/// Choose a framework middleware group or mount [`crate::routes::routes`] yourself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Middleware {
    /// Web sessions plus Laravel's `Authenticate` middleware.
    WebAuth,
    /// Web sessions without authentication.
    Web,
    /// No group or authentication middleware.
    Public,
    /// Skip automatic registration, for application-defined middleware.
    Manual,
}

/// Table names for the four lookup models. Use an application model's
/// `Model::META.table` to point the package at an existing compatible schema.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AddressTables {
    pub region: &'static str,
    pub province: &'static str,
    pub city: &'static str,
    pub barangay: &'static str,
}

impl Default for AddressTables {
    fn default() -> Self {
        use crate::{Barangay, City, Province, Region};
        use laravel::model::Model;
        Self {
            region: Region::META.table,
            province: Province::META.table,
            city: City::META.table,
            barangay: Barangay::META.table,
        }
    }
}
