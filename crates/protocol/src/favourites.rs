//! The voices and the models a person starred in the admin panel's selector.
//! Each person has their own. Admins only: anyone else gets
//! `permission.denied`.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::envelope::Message;

/// A voice or a model that a person starred.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(rename_all = "snake_case")]
pub enum Favourite {
    /// A voice.
    Voice {
        /// The id of the voice.
        voice_id: String,
    },
    /// A model of an AI provider.
    Model {
        /// The provider.
        provider_name: String,
        /// The name the provider knows the model by.
        model_name: String,
    },
}

/// Device to server: the favourites of the person who asks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
#[ts(type = "Record<string, never>")]
pub struct ListFavourites {}

impl Message for ListFavourites {
    const TYPE: &'static str = "favourites.list";
}

/// Device to server: star a voice or a model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct AddFavourite {
    /// The voice or the model.
    pub favourite: Favourite,
}

impl Message for AddFavourite {
    const TYPE: &'static str = "favourites.add";
}

/// Device to server: take the star off a voice or a model.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct RemoveFavourite {
    /// The voice or the model.
    pub favourite: Favourite,
}

impl Message for RemoveFavourite {
    const TYPE: &'static str = "favourites.remove";
}

/// Server to device: every favourite of the person who asked. Answers
/// `favourites.list`, `favourites.add` and `favourites.remove`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, TS)]
pub struct FavouritesListed {
    /// The voices first, then the models; each in the order they were starred.
    pub favourites: Vec<Favourite>,
}

impl Message for FavouritesListed {
    const TYPE: &'static str = "favourites.listed";
}
