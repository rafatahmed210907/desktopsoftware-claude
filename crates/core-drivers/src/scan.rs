// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! Builds a [`ScanReport`] from the device inventory and Windows Update offers.

use std::collections::HashSet;

use crate::{DeviceDriver, DriverOffer, DriverStatus, ScanItem, ScanReport, now_ms, problems};

/// Finds the offer published for one of the device's hardware IDs.
fn offer_for<'a>(
    device: &DeviceDriver,
    offers: &'a [DriverOffer],
    taken: &HashSet<usize>,
) -> Option<(usize, &'a DriverOffer)> {
    // Hardware IDs are ordered most to least specific; prefer the earliest match.
    for hardware_id in &device.hardware_ids {
        let wanted = hardware_id.to_ascii_uppercase();
        if let Some(found) = offers.iter().enumerate().find(|(index, offer)| {
            !taken.contains(index) && offer.hardware_id.to_ascii_uppercase() == wanted
        }) {
            return Some(found);
        }
    }
    None
}

/// Joins devices and offers. `ignored` holds update IDs the user hid.
pub fn build_report(
    devices: Vec<DeviceDriver>,
    offers: Result<Vec<DriverOffer>, String>,
    ignored: &HashSet<String>,
) -> ScanReport {
    let (offers, online, offer_error) = match offers {
        Ok(offers) => (offers, true, None),
        Err(error) => (Vec::new(), false, Some(error)),
    };
    let mut taken = HashSet::new();
    let mut items = Vec::with_capacity(devices.len());
    for device in devices {
        let offer = offer_for(&device, &offers, &taken).map(|(index, offer)| {
            taken.insert(index);
            offer.clone()
        });
        let ignored_offer = offer
            .as_ref()
            .is_some_and(|offer| ignored.contains(&offer.update_id));
        let status = if offer.is_some() && !ignored_offer {
            DriverStatus::Outdated
        } else if device.problem_code == problems::NO_DRIVER {
            DriverStatus::Missing
        } else if device.problem_code != 0 && device.problem_code != problems::DISABLED {
            DriverStatus::Problem
        } else {
            DriverStatus::UpToDate
        };
        items.push(ScanItem {
            device,
            status,
            offer,
            ignored: ignored_offer,
        });
    }
    let unmatched_offers = offers
        .into_iter()
        .enumerate()
        .filter(|(index, offer)| !taken.contains(index) && !ignored.contains(&offer.update_id))
        .map(|(_, offer)| offer)
        .collect();
    ScanReport {
        scanned_at_ms: now_ms(),
        items,
        unmatched_offers,
        online,
        offer_error,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::DriverCategory;

    fn device(id: &str, hardware: &str, problem: u32) -> DeviceDriver {
        DeviceDriver {
            device_id: id.into(),
            name: id.into(),
            category: DriverCategory::Display,
            class: "Display".into(),
            manufacturer: String::new(),
            provider: String::new(),
            version: "1.0".into(),
            date: None,
            inf: "oem1.inf".into(),
            signed: true,
            signer: String::new(),
            hardware_ids: vec![hardware.into()],
            problem_code: problem,
            problem: None,
            is_virtual: false,
        }
    }

    fn offer(id: &str, hardware: &str) -> DriverOffer {
        DriverOffer {
            update_id: id.into(),
            title: id.into(),
            provider: String::new(),
            manufacturer: String::new(),
            model: String::new(),
            hardware_id: hardware.into(),
            class: String::new(),
            version: None,
            date: None,
            size_bytes: None,
            description: String::new(),
        }
    }

    #[test]
    fn classifies_devices() {
        let devices = vec![
            device("gpu", "PCI\\VEN_1&DEV_2", 0),
            device("nic", "PCI\\VEN_3&DEV_4", 28),
            device("cam", "USB\\VID_5", 10),
            device("ok", "USB\\VID_6", 0),
        ];
        let offers = Ok(vec![
            offer("u1", "pci\\ven_1&dev_2"),
            offer("u2", "ACPI\\NOPE"),
        ]);
        let report = build_report(devices, offers, &HashSet::new());
        let status: Vec<_> = report.items.iter().map(|item| item.status).collect();
        assert_eq!(
            status,
            vec![
                DriverStatus::Outdated,
                DriverStatus::Missing,
                DriverStatus::Problem,
                DriverStatus::UpToDate
            ]
        );
        assert_eq!(report.unmatched_offers.len(), 1);
        assert!(report.online);
    }

    #[test]
    fn ignored_offers_do_not_count_as_outdated() {
        let ignored = HashSet::from(["u1".to_owned()]);
        let report = build_report(
            vec![device("gpu", "X", 0)],
            Ok(vec![offer("u1", "X")]),
            &ignored,
        );
        assert_eq!(report.items[0].status, DriverStatus::UpToDate);
        assert!(report.items[0].ignored);
    }

    #[test]
    fn offline_scan_keeps_inventory() {
        let report = build_report(
            vec![device("gpu", "X", 0)],
            Err("offline".into()),
            &HashSet::new(),
        );
        assert!(!report.online);
        assert_eq!(report.items.len(), 1);
    }
}
