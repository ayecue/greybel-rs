mod client;
mod cs;
#[cfg(feature = "game")]
mod game;
mod hook_connection;
#[cfg(feature = "dotnet")]
mod host;
mod payload;
mod support;
mod window;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    pub mod greyhack_provider;
}
