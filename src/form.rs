use crate::{Address, AddressLookup, HasAddress, Region};
use serde::Serialize;

/// Data for the `address::form` MiniJinja partial. Pass this as the `address`
/// template variable. A host page owns the surrounding form and submit action.
#[derive(Clone, Debug, Serialize)]
pub struct AddressForm {
    pub regions: Vec<Region>,
    pub model: Address,
    pub prefix: String,
}

impl AddressLookup {
    /// Preload the region choices and preselect the model's address.
    /// The template gives Laravel's old input precedence over these values.
    pub async fn form(&self, model: &impl HasAddress) -> laravel::Result<AddressForm> {
        let prefix = self.prefix.trim_matches('/');
        Ok(AddressForm {
            regions: self.regions().await?,
            model: model.address_fields().clone(),
            prefix: if prefix.is_empty() {
                String::new()
            } else {
                format!("/{prefix}")
            },
        })
    }
}
