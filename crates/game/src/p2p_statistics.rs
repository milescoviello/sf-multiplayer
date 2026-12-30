use std::collections::BTreeMap;

use sf_protocol::MsgType;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PacketTypeStatistics {
    pub number_of_packages: u32,
    pub amount_of_data_sent: u32,
}

impl PacketTypeStatistics {
    pub fn add_package(&mut self, size: u32) {
        self.number_of_packages = self.number_of_packages.wrapping_add(1);
        self.amount_of_data_sent = self.amount_of_data_sent.wrapping_add(size);
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SentInAMatch {
    pub kilobits: u32,
    pub kilobits_at_the_peak: u32,
    pub seconds: f32,
    pub packages: u32,
    pub kilobits_per_second: f32,
    pub of_each_type: Vec<(MsgType, PacketTypeStatistics)>,
}

#[derive(Clone, Debug, Default)]
pub struct P2PStatistics {
    package_type_stats: BTreeMap<u8, PacketTypeStatistics>,
    is_recording: bool,
    pub bytes_sent_last_interval: u32,
    pub bytes_sent_total: u32,
    pub bytes_peak: u32,
    pub total_packages: u32,
    current_timer: f32,
    pub total_time: f32,
}

fn kilobits(bytes: u32) -> u32 {
    bytes.wrapping_mul(8) / 1000
}

impl P2PStatistics {
    pub fn update(&mut self, delta_time: f32) -> Option<u32> {
        const INTERVAL: f32 = 1.0;
        if !self.is_recording {
            return None;
        }
        self.current_timer += delta_time;
        self.total_time += delta_time;
        (self.current_timer >= INTERVAL).then(|| self.count_the_interval())
    }

    fn count_the_interval(&mut self) -> u32 {
        self.current_timer = 0.0;
        let kilobits = kilobits(self.bytes_sent_last_interval);
        self.bytes_sent_total = self.bytes_sent_total.wrapping_add(self.bytes_sent_last_interval);
        self.bytes_peak = self.bytes_peak.max(self.bytes_sent_last_interval);
        self.bytes_sent_last_interval = 0;
        kilobits
    }

    pub fn bytes_was_sent(&mut self, bytes: u32, kind: MsgType) {
        if self.is_recording {
            self.bytes_sent_last_interval = self.bytes_sent_last_interval.wrapping_add(bytes);
            self.total_packages = self.total_packages.wrapping_add(1);
            self.package_type_stats.entry(kind.0).or_default().add_package(bytes);
        }
    }

    pub fn start_recording(&mut self) {
        let Self { package_type_stats, current_timer, .. } = std::mem::take(self);
        *self = Self { package_type_stats, current_timer, is_recording: true, ..Self::default() };
    }

    pub fn stop_recording(&mut self) -> SentInAMatch {
        self.is_recording = false;
        let total = f64::from(self.bytes_sent_total);
        SentInAMatch {
            kilobits: kilobits(self.bytes_sent_total),
            kilobits_at_the_peak: kilobits(self.bytes_peak),
            seconds: self.total_time,
            packages: self.total_packages,
            kilobits_per_second: (total / f64::from(self.total_time) * 8.0 / 1000.0) as f32,
            of_each_type: self.take_the_types(),
        }
    }

    fn take_the_types(&mut self) -> Vec<(MsgType, PacketTypeStatistics)> {
        let types = std::mem::take(&mut self.package_type_stats);
        types.into_iter().map(|(kind, own)| (MsgType(kind), own)).collect()
    }
}
