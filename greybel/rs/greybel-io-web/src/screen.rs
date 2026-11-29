use std::borrow::Cow;

use duplex_core::{Channel, Driver};
use duplex_driver_web::PostMessageDriver;
use greybel_io::{BatchSummary, Output, Screen};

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
        self.show_batch(batch, BatchSummary::default());
    }

    fn show_batch(&self, batch: &[Output], summary: BatchSummary) {
        let _ = self.channel.send(&OutputBatch {
            entries: Cow::Borrowed(batch),
            prints: summary
                .prints
                .map(|prints| u32::try_from(prints).unwrap_or(u32::MAX)),
            replacement: summary.is_replacement,
            work_microseconds: summary
                .work_time
                .map(|time| u64::try_from(time.as_micros()).unwrap_or(u64::MAX)),
        });
    }

    fn report_output_limit(&self, discarded_units: usize) {
        let _ = self.channel.send(&OutputLimit {
            excess_units: discarded_units as u64,
        });
    }
}
