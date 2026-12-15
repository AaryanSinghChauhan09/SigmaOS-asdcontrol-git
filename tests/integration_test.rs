// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for sigmaos-asdcontrol-git (AAA pattern).

use sigmaos_asdcontrol_git::{AsdController, AsdError, ConfigSnapshot, DisplaySettings};
use std::path::PathBuf;

fn tmp_path(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sigmaos-asd-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn dev(id: &str, brightness: u32) -> DisplaySettings {
    let mut d = DisplaySettings::new(id);
    d.set_brightness(brightness).unwrap();
    d
}

#[test]
fn display_settings_defaults_are_calibrated() {
    // Arrange & Act
    let d = DisplaySettings::new("eDP-1");

    // Assert
    assert_eq!(d.device_id, "eDP-1");
    assert_eq!(d.brightness, 75);
    assert_eq!(d.contrast, 50);
    assert!(!d.auto_brightness);
    assert_eq!(d.color_temperature_k, 6500);
}

#[test]
fn boundary_values_100_are_accepted() {
    // Arrange
    let mut d = DisplaySettings::new("HDMI-1");

    // Act
    d.set_brightness(100).unwrap();
    d.set_contrast(100).unwrap();

    // Assert
    assert_eq!(d.brightness, 100);
    assert_eq!(d.contrast, 100);
}

#[test]
fn diff_reports_added_and_removed_devices() {
    // Arrange
    let mut old = ConfigSnapshot::new("c1", "a", "m");
    old.add_device(dev("old-only", 50));
    let mut new = ConfigSnapshot::new("c2", "a", "m");
    new.add_device(dev("new-only", 80));

    // Act
    let changes = new.diff(&old);

    // Assert
    assert!(changes.iter().any(|c| c.contains("new-only: device added")));
    assert!(changes
        .iter()
        .any(|c| c.contains("old-only: device removed")));
}

#[test]
fn diff_reports_auto_brightness_toggle() {
    // Arrange
    let mut old = ConfigSnapshot::new("c1", "a", "m");
    old.add_device(dev("disp", 70));
    let mut new = ConfigSnapshot::new("c2", "a", "m");
    let mut d = dev("disp", 70);
    d.auto_brightness = true;
    new.add_device(d);

    // Act
    let changes = new.diff(&old);

    // Assert
    assert_eq!(changes, vec!["disp: auto_brightness toggled to true"]);
}

#[test]
fn identical_snapshots_have_empty_diff() {
    // Arrange
    let mut a = ConfigSnapshot::new("c1", "a", "m");
    a.add_device(dev("disp", 60));
    let mut b = ConfigSnapshot::new("c2", "a", "m");
    b.add_device(dev("disp", 60));

    // Act & Assert
    assert!(a.diff(&b).is_empty());
}

#[test]
fn rollback_to_unknown_commit_is_snapshot_conflict() {
    // Arrange
    let mut ctl = AsdController::new();
    ctl.register_device(dev("mon", 50));
    ctl.commit_snapshot("c1", "u", "m").unwrap();

    // Act
    let err = ctl.rollback_to("nonexistent").unwrap_err();

    // Assert
    assert!(matches!(err, AsdError::SnapshotConflict(_)));
}

#[test]
fn multiple_commits_keep_full_history() {
    // Arrange
    let mut ctl = AsdController::new();
    ctl.register_device(dev("mon", 50));

    // Act
    for i in 0..3 {
        ctl.get_device_mut("mon").unwrap().brightness = 50 + i * 10;
        ctl.commit_snapshot(format!("c{i}"), "u", "m").unwrap();
    }

    // Assert
    assert_eq!(ctl.history_len(), 3);
    assert_eq!(ctl.history().count(), 3);
}

#[test]
fn save_and_load_roundtrip_preserves_devices_and_history() {
    // Arrange
    let mut ctl = AsdController::new();
    ctl.register_device(dev("mon-a", 40));
    ctl.register_device(dev("mon-b", 90));
    ctl.commit_snapshot("snap-1", "alice", "initial").unwrap();
    let path = tmp_path("asd.json");

    // Act
    ctl.save_to(&path).unwrap();
    let loaded = AsdController::load_from(&path).unwrap();

    // Assert
    assert_eq!(loaded.device_count(), 2);
    assert_eq!(loaded.history_len(), 1);
    assert_eq!(loaded.get_device("mon-a").unwrap().brightness, 40);
}

#[test]
fn load_from_corrupt_json_is_io_error() {
    // Arrange
    let path = tmp_path("bad-asd.json");
    std::fs::write(&path, "{corrupt").unwrap();

    // Act
    let err = AsdController::load_from(&path).unwrap_err();

    // Assert
    assert!(matches!(err, AsdError::Io(_)));
}
