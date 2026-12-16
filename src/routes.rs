//! The six GET handlers. Use Laravel's `route!` macro with a handler path to
//! generate URLs for the configured prefix.
use laravel::{Result, auth::Authenticate, prelude::*, routing::Routing};

use crate::{AddressConfig, AddressLookup, Barangay, City, Middleware, Province, Region};

pub(crate) fn register(routing: &mut Routing, config: AddressConfig) {
    let prefix = config.prefix;
    match config.middleware {
        Middleware::WebAuth => routing.web(move |route| {
            route.prefix(&prefix).middleware(Authenticate).group(routes);
        }),
        Middleware::Web => routing.web(move |route| {
            route.prefix(&prefix).group(routes);
        }),
        Middleware::Public => routing.routes(move |route| {
            route.prefix(&prefix).group(routes);
        }),
        Middleware::Manual => return,
    };
}

/// Mount these endpoints within an application's own route group when using
/// [`Middleware::Manual`]. Supply the prefix and middleware on the group.
pub fn routes(route: &mut Router) {
    route.get("/regions", regions);
    route.get("/provinces", provinces);
    route.get("/provinces/{regionId}", provinces_by_region);
    route.get("/cities/{provinceId}", cities_by_province);
    route.get(
        "/cities/{regionId}/{provinceId}",
        cities_by_region_and_province,
    );
    route.get("/barangays/{cityId}", barangays_by_city);
}

pub async fn regions(lookup: Inject<AddressLookup>) -> Result<Json<Vec<Region>>> {
    Ok(Json(lookup.regions().await?))
}

pub async fn provinces(lookup: Inject<AddressLookup>) -> Result<Json<Vec<Province>>> {
    Ok(Json(lookup.provinces().await?))
}

pub async fn provinces_by_region(
    lookup: Inject<AddressLookup>,
    Params(region): Params<String>,
) -> Result<Json<Vec<Province>>> {
    Ok(Json(lookup.provinces_by_region(&region).await?))
}

pub async fn cities_by_province(
    lookup: Inject<AddressLookup>,
    Params(province): Params<String>,
) -> Result<Json<Vec<City>>> {
    Ok(Json(lookup.cities_by_province(&province).await?))
}

pub async fn cities_by_region_and_province(
    lookup: Inject<AddressLookup>,
    Params((region, province)): Params<(String, String)>,
) -> Result<Json<Vec<City>>> {
    Ok(Json(
        lookup
            .cities_by_region_and_province(&region, &province)
            .await?,
    ))
}

pub async fn barangays_by_city(
    lookup: Inject<AddressLookup>,
    Params(city): Params<String>,
) -> Result<Json<Vec<Barangay>>> {
    Ok(Json(lookup.barangays_by_city(&city).await?))
}
