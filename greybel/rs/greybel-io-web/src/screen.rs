use std::borrow::Cow;

use duplex_core::{Channel, Driver};
use duplex_driver_web::PostMessageDriver;
use greybel_io::{BatchSummary, Output, Screen};
use greybel_terminal_extension::{TransactionResult, TransactionStatus};

use crate::protocol::{OutputBatch, OutputLimit, Program, TextRevision, TransactionEnd};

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

    fn report_text_revision(&self, original: &str) {
        let _ = self.channel.send(&TextRevision {
            original: Cow::Borrowed(original),
        });
    }

    fn report_transaction(&self, result: &TransactionResult) {
        let status = match result.status {
            TransactionStatus::Success => "Success",
            TransactionStatus::Incomplete => "Incomplete",
            TransactionStatus::OverLimit => "OverLimit",
            TransactionStatus::Abandonment => "Abandonment",
        };
        let _ = self.channel.send(&TransactionEnd {
            transaction: result.transaction,
            status: Cow::Borrowed(status),
            arrival_count: result.arrival_count,
            failures: Cow::Owned(result.failures.iter().map(|failure| failure.kind).collect()),
        });
    }
}
