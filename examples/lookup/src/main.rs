use std::process::ExitCode;

use laravel::{
    crypt::{Cipher, Encrypter},
    foundation::ApplicationBuilder,
    prelude::*,
};
use laravel_address::{AddressConfig, AddressServiceProvider, Middleware};

fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|providers| {
            providers.add(AddressServiceProvider);
        })
        .with_seeders(|seeders, _| {
            seeders.discover("laravel_address");
        })
}

fn main() -> ExitCode {
    configure()
        .with_envs([
            ("APP_ENV", "local"),
            ("SERVER_HOST", "127.0.0.1"),
            ("DB_CONNECTION", "address"),
            ("SESSION_DRIVER", "memory"),
            ("CACHE_STORE", "memory"),
        ])
        .with_env(
            "DATABASE_URL",
            std::env::var("ADDRESS_DEMO_DATABASE_URL")
                .unwrap_or_else(|_| "sqlite:address-demo.sqlite?mode=rwc".into()),
        )
        .with_config(|config, _| {
            config.app.key = Some(Encrypter::generate_key(Cipher::Aes256Cbc));
            // The local demo has no user accounts. Installed apps default to web + auth.
            config.section_mut::<AddressConfig>().middleware = Middleware::Web;
        })
        .run()
}

#[cfg(test)]
mod tests;
