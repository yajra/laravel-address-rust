use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    let tables = laravel::config().section::<crate::AddressConfig>().models;
    tx.schema()
        .create(tables.region, crate::schema::region)
        .await
}
