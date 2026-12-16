use std::process::ExitCode;

use laravel::view::View;
use laravel::{
    crypt::{Cipher, Encrypter},
    foundation::ApplicationBuilder,
    prelude::*,
};
use laravel_address::{
    Address, AddressConfig, AddressLookup, AddressServiceProvider, HasAddress, Middleware,
};

async fn index(lookup: Inject<AddressLookup>) -> laravel::Result<View> {
    let address = lookup.form(&Address::default()).await?;
    Ok(view(
        "demo::index",
        data! { address, preview => None::<String> },
    ))
}

async fn preview(lookup: Inject<AddressLookup>, request: Request) -> laravel::Result<View> {
    let fields: Address = request.parse()?;
    let preview = fields.address().await?;
    let address = lookup.form(&fields).await?;
    Ok(view("demo::index", data! { address, preview }))
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_providers(|providers| {
            providers.add(AddressServiceProvider);
        })
        .with_views(|views, _| {
            views.namespace("demo", laravel::embed!("resources/views"));
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/", index);
                route.post("/", preview);
            });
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
