// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use apt_cdrom::parse_cdrom_line;
use std::process::Command;

#[test]
fn parse_cdrom_line_accepts_deb_and_skips_non_cdrom() {
    // Arrange
    let cdrom = "deb cdrom:[SigmaOS Trixie amd64]/ trixie main contrib";
    let http = "deb https://deb.debian.org/debian trixie main";

    // Act
    let parsed = parse_cdrom_line(1, cdrom).expect("should parse cdrom line");
    let skipped = parse_cdrom_line(2, http);

    // Assert
    assert_eq!(parsed.label, "SigmaOS Trixie amd64");
    assert!(!parsed.commented);
    assert!(skipped.is_none());
}

#[test]
fn cli_help_and_missing_args_exit_codes() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_apt-cdrom");

    // Act
    let help = Command::new(bin).arg("--help").output().expect("help");
    let no_args = Command::new(bin).output().expect("no args");

    // Assert
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("probe"));
    assert_eq!(no_args.status.code(), Some(2));
}
