use super::*;
use laravel::{
    auth::{Authenticatable, RememberToken},
    cache, db,
    hash::PasswordHash,
    model::{self, model},
    testing::prelude::*,
};
use laravel_address::{AddressColumns, AddressLookup, AddressTables, Publication, address};
use serde_json::json;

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
async fn caches_collections_until_forgotten(app: Application) -> laravel::Result<()> {
    let url = "/api/address/provinces/01";
    app.get(url).await.assert_exact_json(json!([]));
    db::table("provinces").insert(db::values! {
        code: "0102800000", province_id:"01028",name:"Ilocos Norte",region_id:"01",correspondence_code:"012800000",
    }).await?;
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
    db::table("barangays").insert(db::values! {
        code:"1999908010", correspondence_code:"124712034", name:"Existing", region_id:"19", province_id:"19999",city_id:"1999908",
    }).await?;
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
