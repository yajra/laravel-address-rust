//! Philippine address lookups using the Philippine Statistics Authority's PSGC.
//!
//! Register [`AddressServiceProvider`] and let the application select a Laravel
//! database driver. The package ships its own migrations and [`address`] seeder.
//!
//! ```no_run
//! # fn main() -> std::process::ExitCode {
//! laravel::Application::configure()
//!     .with_providers(|providers| {
//!         providers.add(laravel_address::AddressServiceProvider);
//!     })
//!     .with_seeders(|seeders, _| {
//!         seeders.discover("laravel_address");
//!     })
//!     .run()
//! # }
//! ```

mod config;
mod fields;
mod form;
mod lookup;
mod models;
mod publication;
pub mod routes;
mod schema;

pub use config::{AddressConfig, AddressTables, Middleware};
pub use fields::{Address, HasAddress};
pub use form::AddressForm;
pub use lookup::AddressLookup;
pub use models::{Barangay, City, Province, Region};
pub use publication::{Publication, Worksheet, address};
pub use schema::AddressColumns;

use laravel::{
    config::{Config, Env},
    container::Registrar,
    db,
    foundation::ServiceProvider,
};

db::migrations!(fn migrations = "database/migrations");

/// Installs the address configuration, lookup service, migrations and GET routes.
pub struct AddressServiceProvider;

impl ServiceProvider for AddressServiceProvider {
    fn config(&self, config: &mut Config, _: &Env) {
        config.set(AddressConfig::default());
    }

    fn register(&self, app: &mut Registrar) {
        let config = app.config().section::<AddressConfig>().clone();
        if config.migrations {
            app.migrations().add(migrations());
        }
        app.instance(AddressLookup::new(&config));
        app.views()
            .namespace("address", laravel::embed!("resources/views"));
        app.routing()
            .assets("address", laravel::embed!("resources/js"));
        routes::register(app.routing(), config);
    }
}
