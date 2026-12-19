// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! SigmaOS-apt-cdrom — identify APT CD-ROM sources.
//!
//! `apt-cdrom probe <path> [suite] [components...]` probes a mounted
//! disc image for `.disk/info` + `dists/` and prints the sources.list
//! line; `suites <path>` lists available suites under `dists/`.

use std::path::PathBuf;
use std::process::ExitCode;

use apt_cdrom::CdromSource;

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("apt-cdrom: {msg}");
    ExitCode::FAILURE
}

const USAGE: &str = "usage: apt-cdrom <command>\n\
         \n\
         commands:\n\
         \x20 probe <path> [suite] [components...]   identify a disc, print sources line\n\
         \x20 suites <path>                          list suites under dists/";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        help();
    }
    let (cmd, rest) = match args.split_first() {
        Some((c, r)) => (c.as_str(), r),
        None => usage(),
    };

    match cmd {
        "probe" => {
            let path = match rest.first() {
                Some(p) => PathBuf::from(p),
                None => usage(),
            };
            let suite = rest.get(1).map(String::as_str).unwrap_or("stable");
            let components: Vec<&str> = rest
                .get(2..)
                .map(|s| s.iter().map(String::as_str).collect())
                .unwrap_or_else(|| vec!["main"]);
            match CdromSource::probe(&path, suite, &components) {
                Ok(src) => println!("{}", src.sources_line()),
                Err(e) => return fail(e),
            }
        }
        "suites" => {
            let path = match rest.first() {
                Some(p) => PathBuf::from(p),
                None => usage(),
            };
            // Probe to validate the disc layout, then list suites.
            let src = match CdromSource::probe(&path, "stable", &["main"]) {
                Ok(s) => s,
                Err(e) => return fail(e),
            };
            match src.available_suites() {
                Ok(suites) => {
                    for s in suites {
                        println!("{s}");
                    }
                }
                Err(e) => return fail(e),
            }
        }
        _ => usage(),
    }
    ExitCode::SUCCESS
}
