# Philippine address lookup for Laravel for Rust

Look up Philippine regions, provinces, cities and barangays from your own database.
The package includes the **Philippine Statistics Authority (PSA)** [Philippine Standard Geographic Code](https://psa.gov.ph/classification/psgc/) workbook for the first quarter of 2026. No remote API is required.

This is the Rust port of [yajra/laravel-address](https://github.com/yajra/laravel-address/tree/c44c86a83b1a8dd03f4c5d2bf2af52de0380d8a1). It requires Rust 1.99 or newer.

## Install

Add [`laravel-address`](https://crates.io/crates/laravel-address) to your application's `Cargo.toml`. Use `laravel-address` 0.2.x with Laravel 0.4.x. For Laravel 0.3.x, keep `laravel-address` at 0.1.x. Keep your existing database driver. A minimal SQLite application uses the following entries.

```toml
[dependencies]
laravel = { package = "laravel-rust", version = "0.4", default-features = false, features = ["database-sqlite"] }
laravel-address = "0.2"
```

Choose `database-postgres` for PostgreSQL or `database-mysql` for MySQL and MariaDB. The address crate leaves driver selection to the application. See the [API documentation](https://docs.rs/laravel-address/latest/laravel_address/) for the available models, handlers and configuration.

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

Configure your database and session guard, then run the application's migrations and seed **once on empty address tables**. From the directory containing the application manifest, run

```sh
cargo run -- migrate
cargo run -- db:seed address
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

Filtered results are sorted by name. A barangay's ten-digit `code` is the value to store in `barangay_id`. The numeric `id` is the database key. Use `route!(laravel_address::routes::cities_by_region_and_province, "01", "01028")?` to generate a URL with the configured prefix.

You can also inject the lookup service into your own handlers.

```rust
use laravel::prelude::*;
use laravel_address::{AddressLookup, City};

async fn cities(lookup: Inject<AddressLookup>) -> laravel::Result<Json<Vec<City>>> {
    Ok(Json(lookup.cities_by_province("01028").await?))
}
```

The service also offers `cities_by_region` and `barangays_by_region_province_and_city`. For writes and pagination, use the four Laravel models `Region`, `Province`, `City` and `Barangay` on the default tables. For example, `Region::query().order_by(Region::id.asc()).paginate(10).await?` returns a page of regions. Direct model operations bypass the lookup cache.

## Store and format an address

In an application migration, import `laravel_address::AddressColumns` and call `table.address()` in the table builder. It adds a nullable `street` and four indexed, nullable string columns. To remove them, use `table.drop_address()` in an alter migration. See the [office migration](https://github.com/yajra/laravel-address-rust/blob/main/examples/lookup/tests/migrations/2026_01_01_000002_create_offices.rs).

Embed the fields without a column prefix and implement `HasAddress` on your Laravel model.

```rust
use laravel::model::model;
use laravel_address::{Address, HasAddress};

#[model]
pub struct Office {
    pub id: i64,
    #[embed(prefix = "")]
    pub location: Address,
}

impl HasAddress for Office {
    fn address_fields(&self) -> &Address {
        &self.location
    }
}
```

Use `office.region().await?`, `office.province().await?`, `office.city().await?` and `office.barangay().await?` to load the related models. Missing matches return `None`. Calling `office.address().await?` formats the street, barangay, city and province just like the PHP accessor, including the separators when a field is missing.

## Cascading form

For HTML forms, enable the `minijinja` feature on the application's `laravel` dependency. In the handler, pass either a saved model or an empty `Address` to the lookup service.

```rust
use laravel::{prelude::*, view::View};
use laravel_address::{Address, AddressLookup};

async fn edit(lookup: Inject<AddressLookup>) -> laravel::Result<View> {
    let address = lookup.form(&Address::default()).await?;
    Ok(view("office", data! { address }))
}
```

Include the partial once inside your page's form.

```html
<form method="post" action="/offices">
    {{ csrf_field() }}
    {% include "address::form" %}
    <button type="submit">Save</button>
</form>
```

The embedded JavaScript loads each dependent list from the configured endpoints. Laravel's old input takes precedence over the saved values. The partial displays field errors. Parse submitted fields with `let location: Address = request.parse()?;` and apply your application's validation rules before saving.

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
- `publication.path` can point to a local PSGC XLSX file. Select a one-based position with `address.publication.sheet = 4.into()` or an exact name with `address.publication.sheet = "PSGC".into()`. Numeric strings select positions. The required headers are `10-digit PSGC`, `Correspondence Code`, `Name`, `Geographic Level` and `City Class`.
- `models` maps each level to a compatible table. For example, set `address.models.city = "local_cities"` before migration. This affects the importer, lookups and address relationships. The Rust result types stay the same. Set `migrations = false` when the application manages all four tables.
- `cache_ttl` defaults to one year because Laravel for Rust requires an expiry. Use `None` to disable caching. Clear the relevant keys after updating data. For example, `laravel::cache::forget("provinces.01").await?` refreshes the next Region I lookup.

## Local example

From a checkout, run the [example application](https://github.com/yajra/laravel-address-rust/tree/main/examples/lookup) with a fresh SQLite file.

```sh
cargo run --locked -p address-demo -- migrate --seeder address
SERVER_PORT=8080 cargo run --locked -p address-demo
```

Open [the local form](http://127.0.0.1:8080/) and choose a region, province, city and barangay. Preview the formatted address or try `curl http://127.0.0.1:8080/api/address/cities/01028` in another terminal. The demo listens on loopback and permits guest lookups. Reuse the database on subsequent starts by skipping the seed command.

## Checks

```sh
cargo fmt --all --check
rustfmt --edition 2024 --check database/migrations/*.rs examples/lookup/tests/migrations/*.rs
node --check resources/js/address.js
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked --workspace
python3 -B .github/scripts/check_publication.py
python3 -B -m unittest discover -s .github/scripts
```

The default tests use in-memory SQLite. The publication check seeds a temporary SQLite file and compares every row, in insertion order, with checksums calculated from the PHP package. The workflow tests require Python 3.11 or newer.

For a disposable database server, set `ADDRESS_TEST_DATABASE_URL` and run `cargo test --locked -p address-demo --no-default-features --features postgres` or use `--features mysql`. Use the `mariadb://` scheme with MariaDB. Laravel's test runner needs permission to create numbered test databases.

## Releases

Pull requests run CI. Publishing requires a manual dispatch on `main`. Maintainers can verify the package locally without uploading it.

```sh
cargo publish --locked -p laravel-address --features laravel/database-sqlite --dry-run
```

The release workflow requires [Trusted Publishing](https://crates.io/docs/trusted-publishing) for `yajra/laravel-address-rust`, workflow `publish.yml` and environment `crates-io`. The workflow needs permission to push its version commit to `main`.

Run **Actions → Publish crate → Run workflow** on `main`. The workflow chooses a version from Conventional Commits since the last published source revision, runs CI, verifies the package, uploads it and creates a matching GitHub Release. A docs-only or CI-only change produces no release.

To recover missing GitHub Releases after an upload, wait for the version to appear in the crates.io index. Run the same workflow with **sync_only** enabled. This skips upload and can create tags and releases for multiple stable, non-yanked versions. It verifies archive checksums and source commits, and stops on conflicting tags.

## License and source

The code is [MIT licensed](https://github.com/yajra/laravel-address-rust/blob/main/LICENSE.md). The bundled publication is supplied by the Philippine Statistics Authority. The lookup tables follow the PHP package's grouping rules.
