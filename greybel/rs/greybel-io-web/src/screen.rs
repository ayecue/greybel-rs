use std::borrow::Cow;

use duplex_core::{Channel, Driver};
use duplex_driver_web::PostMessageDriver;
use greybel_io::{Output, Screen};

use crate::protocol::{OutputBatch, OutputLimit, Program};

pub struct PageScreen<D: Driver = PostMessageDriver> {
    channel: Channel<Program, D>,
}

impl<D: Driver> PageScreen<D> {
    #[must_use]
    pub fn new(channel: &Channel<Program, D>) -> Self {
        Self {
            channel: channel.clone(),
        }
    }
}

impl<D: Driver> Screen for PageScreen<D> {
    fn show(&self, batch: &[Output]) {
        let _ = self.channel.send(&OutputBatch {
            entries: Cow::Borrowed(batch),
        });
    }

    fn report_output_limit(&self, discarded_units: usize) {
        let _ = self.channel.send(&OutputLimit {
            excess_units: discarded_units as u64,
        });
    }
}
