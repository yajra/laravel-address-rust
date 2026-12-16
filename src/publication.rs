use std::{
    fs::File,
    io::{BufReader, Cursor, Read, Seek},
    path::PathBuf,
};

use calamine::{Data, Reader, Xlsx};
use laravel::{Error, Result, db};

use crate::{AddressConfig, AddressTables};

const PSGC: &[u8] =
    include_bytes!("../database/seeders/publication/PSGC-1Q-2026-Publication-Datafile.xlsx");

/// Settings corresponding to `address.publication`. A missing path selects the
/// embedded Philippine Statistics Authority PSGC publication for Q1 2026.
#[derive(Clone, Debug)]
pub struct Publication {
    pub path: Option<PathBuf>,
    /// One-based Excel worksheet number or exact sheet name.
    pub sheet: Worksheet,
}

impl Default for Publication {
    fn default() -> Self {
        Self {
            path: None,
            sheet: Worksheet::Number(4),
        }
    }
}

/// Select a worksheet by number or name. Numeric strings such as `"4"`
/// select a number. Use `Worksheet::Name` for a literal numeric sheet name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Worksheet {
    Number(usize),
    Name(String),
}

impl From<usize> for Worksheet {
    fn from(number: usize) -> Self {
        Self::Number(number)
    }
}

impl From<&str> for Worksheet {
    fn from(sheet: &str) -> Self {
        match sheet.trim().parse() {
            Ok(number) => Self::Number(number),
            Err(_) => Self::Name(sheet.to_owned()),
        }
    }
}

/// Seed the configured address tables. Register with
/// `seeders.discover("laravel_address")` and run `db:seed address`.
#[db::seeder]
pub async fn address() -> Result<()> {
    let config = laravel::config();
    let settings = config.section::<AddressConfig>();
    settings.publication.seed(settings.models).await
}

impl Publication {
    /// Read the selected workbook and insert all four levels in one transaction.
    /// Duplicate codes are errors, including when seeding the same tables twice.
    pub async fn seed(&self, tables: AddressTables) -> Result<()> {
        let path = self.path.clone();
        let sheet = self.sheet.clone();
        let data = laravel::task::spawn_blocking(move || match path {
            Some(path) => read(BufReader::new(File::open(path)?), sheet),
            None => read(Cursor::new(PSGC), sheet),
        })
        .await??;
        db::transaction(async move |_| {
            insert(tables.region, &data.regions, Level::Region).await?;
            insert(tables.province, &data.provinces, Level::Province).await?;
            insert(tables.city, &data.cities, Level::City).await?;
            insert(tables.barangay, &data.barangays, Level::Barangay).await
        })
        .await
    }
}

#[derive(Default)]
struct Dataset {
    regions: Vec<Record>,
    provinces: Vec<Record>,
    cities: Vec<Record>,
    barangays: Vec<Record>,
}

#[derive(Clone)]
struct Record {
    code: String,
    name: String,
    correspondence_code: String,
}

impl Dataset {
    fn push(&mut self, mut record: Record, level: &str, class: &str) {
        let ncr = record.code.starts_with("13") && matches!(level, "City" | "Mun");
        if ncr || (level == "City" && class == "HUC") {
            self.provinces.push(record.clone());
        }
        match level {
            "Reg" => self.regions.push(record),
            "Prov" | "Dist" | "" => self.provinces.push(record),
            "Bgy" => self.barangays.push(record),
            // Manila is a province-level choice with submunicipalities for cities.
            _ if record.code == "1380600000" => {}
            _ => {
                record.name = record.name.replace("City of ", "");
                self.cities.push(record);
            }
        }
    }
}

fn read(input: impl Read + Seek, sheet: Worksheet) -> Result<Dataset> {
    let mut workbook = Xlsx::new(input)?;
    let range = match sheet {
        Worksheet::Number(number) => number
            .checked_sub(1)
            .and_then(|index| workbook.worksheet_range_at(index))
            .ok_or_else(|| Error::msg(format!("PSGC worksheet {number} does not exist")))??,
        Worksheet::Name(name) => workbook.worksheet_range(&name)?,
    };
    let mut rows = range.rows();
    let headers = rows
        .next()
        .ok_or_else(|| Error::msg("Empty PSGC worksheet"))?;
    let column = |name: &str| {
        headers
            .iter()
            .position(|cell| cell.to_string().trim() == name)
            .ok_or_else(|| Error::msg(format!("Missing PSGC column '{name}'")))
    };
    let code = column("10-digit PSGC")?;
    let name = column("Name")?;
    let correspondence = column("Correspondence Code")?;
    let level = column("Geographic Level")?;
    let class = column("City Class")?;
    let mut data = Dataset::default();
    for (index, row) in rows.enumerate() {
        if row.iter().all(|cell| matches!(cell, Data::Empty)) {
            continue;
        }
        let code = row[code].to_string();
        if code.len() != 10 || !code.bytes().all(|c| c.is_ascii_digit()) {
            return Err(Error::msg(format!(
                "Invalid 10-digit PSGC at row {}",
                index + 2
            )));
        }
        // PHP trim() leaves non-breaking spaces intact.
        let name = row[name]
            .to_string()
            .trim_matches([' ', '\t', '\n', '\r', '\0', '\x0b'])
            .to_owned();
        let record = Record {
            code,
            name,
            correspondence_code: row[correspondence].to_string(),
        };
        data.push(record, &row[level].to_string(), &row[class].to_string());
    }
    Ok(data)
}

#[derive(Clone, Copy)]
enum Level {
    Region,
    Province,
    City,
    Barangay,
}

async fn insert(table: &str, records: &[Record], level: Level) -> Result<()> {
    for chunk in records.chunks(500) {
        let rows = chunk
            .iter()
            .map(|record| {
                let code = &record.code;
                let mut row = db::values! {
                    code: code.as_str(),
                    correspondence_code: record.correspondence_code.as_str(),
                    name: record.name.as_str(),
                    region_id: &code[..2],
                };
                if !matches!(level, Level::Region) {
                    row = row.set("province_id", &code[..5]);
                }
                if matches!(level, Level::City | Level::Barangay) {
                    row = row.set("city_id", &code[..7]);
                }
                row
            })
            .collect::<Vec<_>>();
        db::table(table).insert(rows).await?;
    }
    Ok(())
}
