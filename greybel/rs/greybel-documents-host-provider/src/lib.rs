pub mod protocol;
#[cfg(feature = "program")]
mod provider;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod documents_client;
}

#[cfg(feature = "program")]
pub use provider::HostProvider;
