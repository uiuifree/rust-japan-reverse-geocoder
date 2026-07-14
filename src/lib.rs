#![doc = include_str!("../README.md")]

mod error;
mod geocoder;
mod store;

pub use error::Error;
pub use geocoder::{Address, Geocoder, ReverseGeocodeResult};
