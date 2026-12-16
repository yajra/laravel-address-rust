use super::*;
use laravel::{
    auth::{Authenticatable, RememberToken},
    cache, db,
    hash::PasswordHash,
    model::{self, model},
    testing::prelude::*,
};
use laravel_address::{
    AddressColumns, AddressLookup, AddressTables, Publication, Region, address, routes,
};

db::migrations!(fn migrations = "tests/migrations");

#[model]
#[derive(Authenticatable)]
pub struct User {
    pub id: i64,
    pub email: String,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
}

fn builder() -> ApplicationBuilder {
    configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("DB_CONNECTION", "testing")
        .with_env(
            "DATABASE_URL",
            std::env::var("ADDRESS_TEST_DATABASE_URL").unwrap_or_else(|_| "sqlite::memory:".into()),
        )
        .with_migrations(migrations())
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .refresh_database()
}

fn authenticated() -> Application {
    builder().create()
}

fn public() -> Application {
    builder()
        .with_config(|config, _| {
            config.section_mut::<AddressConfig>().middleware = Middleware::Web;
        })
        .create()
}

#[laravel::test(app = authenticated)]
async fn protects_all_six_endpoints_by_default(app: Application) -> laravel::Result<()> {
    db::table("users")
        .insert(db::values! { email: "editor@example.test", password: "disabled" })
        .await?;
    let user = User::query().first_or_fail().await?;
    for path in [
        "regions",
        "provinces",
        "provinces/01",
        "cities/01028",
        "cities/01/01028",
        "barangays/0102801",
    ] {
        let url = format!("/api/address/{path}");
        app.get(&url)
            .header("Accept", "application/json")
            .await
            .assert_status(401);
        app.get(&url)
            .acting_as(&user)
            .await
            .assert_ok()
            .assert_exact_json(json!([]));
    }
    Ok(())
}

// The source is yajra/laravel-address c44c86a, seeded with the same workbook on SQLite.
#[laravel::test(app = public)]
async fn publication_and_lookups(app: Application) -> laravel::Result<()> {
    app.seed(address).await;
    let lookup = app.resolve::<AddressLookup>().await;
    for (table, count) in [
        ("regions", 18),
        ("provinces", 118),
        ("cities", 1655),
        ("barangays", 42010),
    ] {
        assert_eq!(db::table(table).count().await?, count, "{table}");
    }
    let expected = [
        ("01", 3267),
        ("02", 2311),
        ("03", 3105),
        ("04", 3992),
        ("05", 3471),
        ("06", 3389),
        ("07", 2312),
        ("08", 4365),
        ("09", 2314),
        ("10", 2022),
        ("11", 1162),
        ("12", 1097),
        ("13", 1715),
        ("14", 1178),
        ("16", 1312),
        ("17", 1460),
        ("18", 1353),
        ("19", 2185),
    ];
    let regions = app.get("/api/address/regions").await;
    regions.assert_ok().assert_json_count(expected.len());
    for (row, (id, count)) in regions.json().as_array().unwrap().iter().zip(expected) {
        assert_eq!(row["region_id"], id);
        assert_eq!(
            db::table("barangays")
                .filter(db::col("region_id").eq(id))
                .count()
                .await?,
            count
        );
    }
    regions.assert_json_path("16.correspondence_code", "");
    app.get("/api/address/provinces")
        .await
        .assert_ok()
        .assert_json_count(118)
        .assert_json_path("0.name", "City of Caloocan");
    app.get("/api/address/provinces/13")
        .await
        .assert_ok()
        .assert_json_count(17);
    app.get("/api/address/provinces/01")
        .await
        .assert_ok()
        .assert_json_count(4)
        .assert_json_path("0.province_id", "01028")
        .assert_json_path("0.name", "Ilocos Norte");
    let cities = app.get("/api/address/cities/01028").await;
    cities.assert_ok().assert_json_count(23);
    let fields = cities.json();
    let names: Vec<_> = fields
        .as_array()
        .unwrap()
        .iter()
        .map(|row| row["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "Adams",
            "Bacarra",
            "Badoc",
            "Bangui",
            "Banna",
            "Batac",
            "Burgos",
            "Carasi",
            "Currimao",
            "Dingras",
            "Dumalneg",
            "Laoag",
            "Marcos",
            "Nueva Era",
            "Pagudpud",
            "Paoay",
            "Pasuquin",
            "Piddig",
            "Pinili",
            "San Nicolas",
            "Sarrat",
            "Solsona",
            "Vintar"
        ]
    );
    app.get("/api/address/cities/01/01028")
        .await
        .assert_ok()
        .assert_exact_json(fields);
    app.get("/api/address/cities/13806")
        .await
        .assert_ok()
        .assert_json_count(14)
        .assert_json_path("13.name", "Tondo I/II");
    assert!(
        !db::table("cities")
            .filter(db::col("code").eq("1380600000"))
            .exists()
            .await?
    );
    let result = app.get("/api/address/barangays/0102801").await;
    result
        .assert_ok()
        .assert_header_contains("content-type", "application/json");
    let id = result.json()[0]["id"].as_i64().unwrap();
    result.assert_exact_json(
        json!([{"id":id,"code":"0102801001","name":"Adams","region_id":"01",
        "province_id":"01028","city_id":"0102801","correspondence_code":"012801001"}]),
    );
    assert_eq!(lookup.cities_by_region("01").await?.len(), 125);
    assert_eq!(
        lookup
            .barangays_by_region_province_and_city("01", "01028", "0102801")
            .await?[0]
            .code,
        "0102801001"
    );
    assert!(
        lookup
            .barangays_by_region_province_and_city("02", "01028", "0102801")
            .await?
            .is_empty()
    );
    for path in [
        "provinces/1",
        "cities/02/01028",
        "cities/bad",
        "cities/01.01028",
        "barangays/9999999",
    ] {
        app.get(format!("/api/address/{path}"))
            .await
            .assert_ok()
            .assert_exact_json(json!([]));
    }
    for key in [
        "regions.all",
        "provinces",
        "provinces.01",
        "cities.01028",
        "cities.01.01028",
        "cities.region.01",
        "barangays.0102801",
        "barangays.01.01028.0102801",
    ] {
        assert!(cache::has(key).await?, "{key}");
    }
    Ok(())
}

#[laravel::test(app = public)]
async fn supports_native_model_queries(_app: Application) -> laravel::Result<()> {
    let region = Region::create()
        .name("Region I")
        .code("0100000000")
        .correspondence_code("010000000")
        .region_id("01")
        .await?;
    let page = Region::query()
        .order_by(Region::id.asc())
        .paginate(10)
        .await?;
    assert_eq!(page.items()[0].id, region.id);
    Region::query()
        .filter(Region::id.eq(region.id))
        .update()
        .name("Ilocos Region")
        .await?;
    let persisted = Region::find_or_fail(region.id).await?;
    assert_eq!(persisted.name, "Ilocos Region");
    persisted.delete().await?;
    assert_eq!(Region::query().count().await?, 0);
    Ok(())
}

#[laravel::test(app = public)]
async fn caches_collections_until_forgotten(app: Application) -> laravel::Result<()> {
    let url = "/api/address/provinces/01";
    app.get(url).await.assert_exact_json(json!([]));
    db::table("provinces")
        .insert(db::values! {
            code: "0102800000", province_id: "01028", name: "Ilocos Norte",
            region_id: "01", correspondence_code: "012800000",
        })
        .await?;
    app.get(url).await.assert_exact_json(json!([]));
    cache::forget("provinces.01").await?;
    app.get(url)
        .await
        .assert_json_path("0.name", "Ilocos Norte");
    Ok(())
}

fn customized() -> Application {
    builder()
        .with_config(|config, _| {
            let settings = config.section_mut::<AddressConfig>();
            settings.prefix = "/places".into();
            settings.middleware = Middleware::Public;
            settings.cache_ttl = None;
        })
        .create()
}

#[laravel::test(app = customized)]
async fn uses_the_application_prefix_and_cache_policy(app: Application) -> laravel::Result<()> {
    let url = route!(routes::cities_by_region_and_province, "01", "01028")?;
    assert!(url.ends_with("/places/cities/01/01028"), "{url}");
    app.get("/api/address/regions").await.assert_not_found();
    app.get("/places/regions")
        .await
        .assert_ok()
        .assert_exact_json(json!([]));
    assert!(!cache::has("regions.all").await?);
    Ok(())
}

#[laravel::test(app = public)]
async fn late_duplicate_rolls_back_the_entire_import(_app: Application) -> laravel::Result<()> {
    db::table("barangays")
        .insert(db::values! {
            code: "1999908010", correspondence_code: "124712034", name: "Existing",
            region_id: "19", province_id: "19999", city_id: "1999908",
        })
        .await?;
    let error = Publication::default()
        .seed(AddressTables::default())
        .await
        .unwrap_err();
    assert!(db::is_unique_violation(&error), "{error:#}");
    for table in ["regions", "provinces", "cities"] {
        assert_eq!(db::table(table).count().await?, 0);
    }
    assert_eq!(
        db::table("barangays").pluck::<String>("name").await?,
        ["Existing"]
    );
    Ok(())
}

#[laravel::test(app = public)]
async fn adds_and_removes_address_columns(_app: Application) -> laravel::Result<()> {
    let connection = db::default_connection()?;
    connection
        .schema()
        .alter("users", |table| table.address())
        .await?;
    let columns = connection.schema().columns("users").await?;
    let indexes = connection.schema().indexes("users").await?;
    for field in [
        "street",
        "barangay_id",
        "city_id",
        "province_id",
        "region_id",
    ] {
        assert!(columns.iter().any(|c| c.name == field && c.nullable));
        assert_eq!(
            indexes.iter().any(|i| i.columns == [field]),
            field != "street"
        );
    }
    connection
        .schema()
        .alter("users", |table| table.drop_address())
        .await?;
    let names: Vec<_> = connection
        .schema()
        .columns("users")
        .await?
        .into_iter()
        .map(|column| column.name)
        .collect();
    assert_eq!(names, ["id", "email", "password", "remember_token"]);
    Ok(())
}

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

#[laravel::test(app = public)]
async fn resolves_an_application_models_address(app: Application) -> laravel::Result<()> {
    app.seed(address).await;
    let fields = Address {
        street: Some("12 Main & Broad".into()),
        barangay_id: Some("0102801001".into()),
        city_id: Some("0102801".into()),
        province_id: Some("01028".into()),
        region_id: Some("01".into()),
    };
    let office = Office::create().location(fields.clone()).await?;
    let office = Office::find_or_fail(office.id).await?;
    assert_eq!(office.location, fields);
    assert_eq!(
        office.region().await?.unwrap().name,
        "Region I (Ilocos Region)"
    );
    assert_eq!(office.province().await?.unwrap().name, "Ilocos Norte");
    assert_eq!(office.city().await?.unwrap().name, "Adams");
    assert_eq!(office.barangay().await?.unwrap().code, "0102801001");
    assert_eq!(
        office.address().await?,
        "12 Main & Broad Adams, Adams, Ilocos Norte"
    );

    let missing = Address {
        street: Some("Unit A".into()),
        barangay_id: Some("bad".into()),
        ..Address::default()
    };
    assert!(missing.barangay().await?.is_none());
    assert_eq!(missing.address().await?, "Unit A , , ");
    assert_eq!(Address::default().address().await?, " , , ");
    Ok(())
}

#[laravel::test(app = public)]
async fn form_and_preview_use_the_package_views_and_assets(
    app: Application,
) -> laravel::Result<()> {
    app.seed(address).await;
    let form = app.get("/").await;
    form.assert_ok()
        .assert_see_html(r#"data-prefix="/api/address""#)
        .assert_see_html(r#"<option value="01">Region I (Ilocos Region)</option>"#)
        .assert_see_html("/vendor/address/address.js?id=");
    app.get("/vendor/address/address.js")
        .await
        .assert_ok()
        .assert_see_html("new Option(");

    let response = app
        .post("/")
        .form([
            ("region_id", "13"),
            ("province_id", "13806"),
            ("city_id", "1380609"),
            ("barangay_id", "1380609004"),
            ("street", "12 <Broad> & Luna"),
        ])
        .await;
    response
        .assert_ok()
        .assert_see_html(r#"<option value="13" selected>"#)
        .assert_see_html(r#"data-selected="13806""#)
        .assert_see_html(r#"data-selected="1380609""#)
        .assert_see_html(r#"data-selected="1380609004""#)
        .assert_see_html("12 &lt;Broad&gt; &amp; Luna Barangay 657, Intramuros, City of Manila")
        .assert_dont_see_html("<Broad>");
    Ok(())
}

fn invalid_form() -> Application {
    builder()
        .with_config(|config, _| {
            config.section_mut::<AddressConfig>().prefix = "/locations/".into();
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post(
                    "/invalid",
                    |lookup: Inject<AddressLookup>, request: Request| async move {
                        let saved = Address {
                            street: Some("Old street".into()),
                            city_id: Some("0102801".into()),
                            ..Default::default()
                        };
                        let address = lookup.form(&saved).await?;
                        let errors = laravel::validation::InvalidInput::new()
                            .with("street", "Enter <street>");
                        Ok::<_, laravel::Error>(
                            view("address::form", data! { address })
                                .with_errors(errors)
                                .with_input(&request),
                        )
                    },
                );
            });
        })
        .create()
}

#[laravel::test(app = invalid_form)]
async fn old_input_and_validation_errors_are_escaped(app: Application) {
    app.post("/invalid")
        .form([("city_id", "1380609"), ("street", "New <street>")])
        .await
        .assert_ok()
        .assert_see_html(r#"data-prefix="/locations""#)
        .assert_see_html(r#"data-selected="1380609""#)
        .assert_see_html(r#"value="New &lt;street&gt;""#)
        .assert_see_html(r#"aria-describedby="street_error""#)
        .assert_see_html("Enter &lt;street&gt;")
        .assert_dont_see_html("Old street")
        .assert_dont_see_html("0102801")
        .assert_dont_see_html("<street>");
}

#[laravel::test(app = public)]
async fn selects_the_sheet_and_aligns_uneven_rows(_app: Application) -> laravel::Result<()> {
    // The PHP OpenSpout fixture has a notes tab, then a PSGC sheet without
    // dimensions. Region I omits its last cell and Region II has one extra.
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/uneven-rows.xlsx");
    for sheet in [2.into(), "2".into(), "PSGC".into()] {
        Publication {
            path: Some(path.clone()),
            sheet,
        }
        .seed(AddressTables::default())
        .await?;
        let rows = db::table("regions").order_by("id").get::<Region>().await?;
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].name, "Region I");
        assert_eq!(rows[0].region_id, "01");
        assert_eq!(rows[0].code, "0100000000");
        assert_eq!(rows[1].name, "Region II");
        assert_eq!(rows[1].correspondence_code, "020000000");
        db::table("regions").delete().await?;
    }
    Ok(())
}

#[laravel::test(app = public)]
async fn invalid_worksheets_leave_empty_tables(_app: Application) -> laravel::Result<()> {
    for (sheet, message) in [
        (0, "worksheet 0 does not exist"),
        (1, "Missing PSGC column"),
    ] {
        let publication = Publication {
            sheet: sheet.into(),
            ..Default::default()
        };
        let error = publication
            .seed(AddressTables::default())
            .await
            .unwrap_err();
        assert!(error.to_string().contains(message), "{error:#}");
    }
    for table in ["regions", "provinces", "cities", "barangays"] {
        assert_eq!(db::table(table).count().await?, 0);
    }
    Ok(())
}

// Use a fresh database for migrations that differ from the shared test schema.
#[cfg(feature = "sqlite")]
mod custom_schema {
    use super::*;
    use std::path::Path;

    fn remapped() -> Application {
        builder()
            .with_env("DATABASE_URL", "sqlite::memory:")
            .with_config(|config, _| {
                let settings = config.section_mut::<AddressConfig>();
                settings.models.city = "ph_cities";
                settings.publication.path = Some(Path::new(env!("CARGO_MANIFEST_DIR")).join(
                    "../../database/seeders/publication/PSGC-1Q-2026-Publication-Datafile.xlsx",
                ));
                settings.middleware = Middleware::Manual;
                settings.prefix = "/districts".into();
            })
            .with_routing(|routing, _| {
                routing.web(|route| {
                    route
                        .prefix("/districts")
                        .group(laravel_address::routes::routes);
                });
            })
            .create()
    }

    #[laravel::test(app = remapped)]
    async fn uses_configured_tables_workbook_and_route_group(
        app: Application,
    ) -> laravel::Result<()> {
        app.seed(address).await;
        let db = db::default_connection()?;
        assert!(!db.schema().has_table("cities").await?);
        assert_eq!(db::table("ph_cities").count().await?, 1655);
        app.get("/api/address/cities/01028")
            .await
            .assert_not_found();
        app.get("/districts/cities/01028")
            .await
            .assert_ok()
            .assert_json_path("0.name", "Adams");
        assert!(cache::has("ph_cities:cities.01028").await?);
        assert!(!cache::has("cities.01028").await?);
        let location = Address {
            city_id: Some("0102801".into()),
            ..Default::default()
        };
        assert_eq!(location.city().await?.unwrap().name, "Adams");
        Ok(())
    }

    fn managed() -> Application {
        builder()
            .with_env("DATABASE_URL", "sqlite::memory:")
            .with_config(|config, _| {
                config.section_mut::<AddressConfig>().migrations = false;
            })
            .create()
    }

    #[laravel::test(app = managed)]
    async fn lets_applications_own_the_schema(_app: Application) -> laravel::Result<()> {
        let db = db::default_connection()?;
        assert!(db.schema().has_table("offices").await?);
        for table in ["regions", "provinces", "cities", "barangays"] {
            assert!(!db.schema().has_table(table).await?);
        }
        Ok(())
    }
}
