# Philippine address lookup for Laravel for Rust

Look up Philippine regions, provinces, cities and barangays from your own database.
The package includes the **Philippine Statistics Authority (PSA)** [Philippine Standard Geographic Code](https://psa.gov.ph/classification/psgc/) workbook for the first quarter of 2026. No remote API is required.

This is the Rust port of [yajra/laravel-address](https://github.com/yajra/laravel-address/tree/c44c86a83b1a8dd03f4c5d2bf2af52de0380d8a1). It targets Laravel for Rust 0.3 and Rust 1.99 or newer.

## Install

Use the Git dependency until the first crates.io release. Keep your application's existing Laravel dependency and database driver. A minimal SQLite application uses the following entries.

```toml
[dependencies]
laravel = { package = "laravel-rust", version = "0.3", default-features = false, features = ["database-sqlite"] }
laravel-address = { git = "https://github.com/yajra/laravel-address-rust.git", branch = "main" }
```

Choose `database-postgres` for PostgreSQL or `database-mysql` for MySQL and MariaDB. The address crate leaves driver selection to the application.

Register the provider and make the package seeder discoverable in your application builder.

```rust
use laravel::Application;
use laravel_address::AddressServiceProvider;

fn main() -> std::process::ExitCode {
    Application::configure()
        .with_providers(|providers| {
            providers.add(AddressServiceProvider);
        })
        .with_seeders(|seeders, _| {
            seeders.discover("laravel_address");
        })
        .run()
}
```

Configure your database and session guard, then run the migrations and seed **once on empty address tables**.

```sh
laravel migrate
laravel db:seed address
```

The importer reads worksheet 4 and inserts 18 regions, 118 province-level entries, 1,655 cities and municipalities including submunicipalities, and 42,010 barangays. Highly urbanized cities and NCR cities and municipalities have their own province-level entries. Select Manila as a province to get its submunicipalities. Duplicate codes fail the import and roll back all four tables.

## Lookups

All endpoints use GET. By default they run in the web group with Laravel's `Authenticate` middleware. Send `Accept: application/json` to receive HTTP 401 when signed out. A valid request with no matches returns an empty array. Keep IDs as strings, including leading zeroes.

| Path | Example |
| --- | --- |
| `/api/address/regions` | All regions in region ID order |
| `/api/address/provinces` | All province-level entries in publication order |
| `/api/address/provinces/{regionId}` | `/api/address/provinces/01` |
| `/api/address/cities/{provinceId}` | `/api/address/cities/01028` |
| `/api/address/cities/{regionId}/{provinceId}` | `/api/address/cities/01/01028` |
| `/api/address/barangays/{cityId}` | `/api/address/barangays/0102801` |

Filtered results are sorted by name. A barangay's ten-digit `code` is the value to store in `barangay_id`. The numeric `id` is the database key. Use the public functions in `laravel_address::routes` with Laravel's `route!` macro to generate URLs.

You can also inject the lookup service into your own handlers.

```rust
use laravel::prelude::*;
use laravel_address::{AddressLookup, City};

async fn cities(lookup: Inject<AddressLookup>) -> laravel::Result<Json<Vec<City>>> {
    Ok(Json(lookup.cities_by_province("01028").await?))
}
```

The service also offers `cities_by_region` and `barangays_by_region_province_and_city`. The four Laravel models `Region`, `Province`, `City` and `Barangay` support direct queries on the default tables.

## Configuration

Override the fields you need in the application builder. The example below exposes the lookups to guests in the web group.

```rust
use laravel_address::{AddressConfig, Middleware};

// Chain this on Application::configure().
.with_config(|config, _| {
    let address = config.section_mut::<AddressConfig>();
    address.prefix = "/places".into();
    address.middleware = Middleware::Web;
})
```

- `middleware` defaults to `Middleware::WebAuth`. Use `Web` for sessions without authentication, `Public` for ungrouped routes, or `Manual` to mount `laravel_address::routes::routes` inside your own group.
- `publication.path` can point to a local PSGC XLSX file. `publication.sheet` starts at 1. The required headers are `10-digit PSGC`, `Correspondence Code`, `Name`, `Geographic Level` and `City Class`.
- `models` maps each level to a compatible table. For example, set `address.models.city = "local_cities"` before migration. Set `migrations = false` when the application manages all four tables.
- `cache_ttl` defaults to one year because Laravel for Rust requires an expiry. Use `None` to disable caching. Clear the relevant keys after updating data. For example, `laravel::cache::forget("provinces.01").await?` refreshes the next Region I lookup.

## Local example

From a checkout, run the [example application](https://github.com/yajra/laravel-address-rust/tree/main/examples/lookup) with a fresh SQLite file.

```sh
cargo run --locked -p address-demo -- migrate --seeder address
SERVER_PORT=8080 cargo run --locked -p address-demo
```

The app listens on loopback and permits guest lookups. In another terminal, run `curl http://127.0.0.1:8080/api/address/cities/01028`. Reuse the database on subsequent starts by skipping the seed command.

## Checks

```sh
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
```

The default tests use in-memory SQLite. For a disposable database server, set `ADDRESS_TEST_DATABASE_URL` and run `cargo test --locked -p address-demo --no-default-features --features postgres` or use `--features mysql`. Use the `mariadb://` scheme with MariaDB. Laravel's test runner needs permission to create numbered test databases.

## License and source

The code is [MIT licensed](https://github.com/yajra/laravel-address-rust/blob/main/LICENSE.md). The bundled publication is supplied by the Philippine Statistics Authority. The lookup tables follow the PHP package's grouping rules.
