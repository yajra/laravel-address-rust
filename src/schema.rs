use laravel::db::schema::Blueprint;

/// Add the five nullable address fields to an application table, or remove them.
pub trait AddressColumns {
    fn address(&mut self);
    fn drop_address(&mut self);
}

impl AddressColumns for Blueprint {
    fn address(&mut self) {
        self.string("street").nullable();
        for (name, length) in [
            ("barangay_id", 10),
            ("city_id", 7),
            ("province_id", 5),
            ("region_id", 2),
        ] {
            self.string(name).length(length).nullable().index();
        }
    }

    fn drop_address(&mut self) {
        // SQLite refuses to drop columns referenced by an index.
        for name in ["region_id", "province_id", "city_id", "barangay_id"] {
            self.drop_index([name]);
        }
        self.drop_column([
            "region_id",
            "province_id",
            "city_id",
            "barangay_id",
            "street",
        ]);
    }
}

pub(crate) fn region(table: &mut Blueprint) {
    table.id();
    table.string("code").length(10).unique();
    table.string("name");
    table.string("region_id").length(2).index();
    table.string("correspondence_code").length(9);
}

pub(crate) fn province(table: &mut Blueprint) {
    region(table);
    table.string("province_id").length(5).index();
    table.index(["region_id", "province_id"]);
}

pub(crate) fn city(table: &mut Blueprint) {
    province(table);
    table.string("city_id").length(7).index();
    table.index(["region_id", "province_id", "city_id"]);
}
