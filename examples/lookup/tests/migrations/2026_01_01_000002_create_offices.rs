use laravel_address::AddressColumns;

pub async fn migrate(tx: &mut laravel::db::Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("offices", |table| {
            table.id();
            table.address();
        })
        .await
}
