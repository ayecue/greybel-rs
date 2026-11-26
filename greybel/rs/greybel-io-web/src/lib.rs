pub mod protocol;
#[cfg(feature = "program")]
mod screen;
#[cfg(feature = "program")]
mod stdin;

#[cfg(feature = "program")]
use duplex_driver_web::PostMessageDriver;
#[cfg(feature = "program")]
pub use screen::PageScreen;
#[cfg(feature = "program")]
pub use stdin::PageStdin;

#[cfg(feature = "program")]
pub type PageStdout<D = PostMessageDriver> =
    greybel_io::BufferedStdout<PageScreen<D>, <D as duplex_core::Driver>::Scheduler>;
