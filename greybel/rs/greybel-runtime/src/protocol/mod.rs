mod failure;
#[cfg(feature = "protocol")]
mod launch;
#[cfg(feature = "program")]
mod location;
#[cfg(feature = "program")]
pub(crate) mod profile;
#[cfg(feature = "program")]
mod step_mode;
mod window_cover;

duplex_core::include_protocol!("$PROTOCOLS/runtime", major = 1, role = provider);
