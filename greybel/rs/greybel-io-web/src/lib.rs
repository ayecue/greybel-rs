#[cfg(feature = "program")]
mod gui;
mod page_gui;
pub mod protocol;
#[cfg(feature = "program")]
mod screen;
#[cfg(feature = "program")]
mod stdin;
#[allow(
    clippy::all,
    clippy::pedantic,
    clippy::nursery,
    reason = "the modules of `typeport generate`, from typeport.toml"
)]
#[rustfmt::skip]
mod bindings {
    use greybel_io::schema as io;

    pub mod io_client;
}

#[cfg(feature = "program")]
use duplex_driver_web::PostMessageDriver;
#[cfg(feature = "program")]
pub use gui::{PageGui, PageGuiChannel};
pub use page_gui::PageGuiServer;
#[cfg(feature = "program")]
pub use screen::PageScreen;
#[cfg(feature = "program")]
pub use stdin::PageStdin;

#[cfg(feature = "program")]
pub type PageStdout<D = PostMessageDriver> =
    greybel_io::BufferedStdout<PageScreen<D>, <D as duplex_core::Driver>::Scheduler>;
