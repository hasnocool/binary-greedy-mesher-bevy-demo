//! Provides a collection of atmospheric models.
//!
//! To create a new atmospheric model, refer to [crate::model].

/// [`Nishita`](crate::collection::nishita::Nishita) sky model.
#[cfg(any(doc, feature = "nishita"))]
pub mod nishita;

/// [`Gradient`](crate::collection::gradient::Gradient) sky model.
#[cfg(any(doc, feature = "gradient"))]
pub mod gradient;

/// [`Sunset`](crate::collection::sunset::Sunset) sky model.
#[cfg(any(doc, feature = "sunset"))]
pub mod sunset;

/// [`NightSky`](crate::collection::nightsky::NightSky) sky model.
#[cfg(any(doc, feature = "nightsky"))]
pub mod nightsky;

/// [`Alien`](crate::collection::alien::Alien) sky model.
#[cfg(any(doc, feature = "alien"))]
pub mod alien;

/// [`Overcast`](crate::collection::overcast::Overcast) sky model.
#[cfg(any(doc, feature = "overcast"))]
pub mod overcast;

/// [`Martian`](crate::collection::martian::Martian) sky model.
#[cfg(any(doc, feature = "martian"))]
pub mod martian;
