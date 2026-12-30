use std::io;
use std::process::Output;

const WHAT_TO_DO: &str = "Restore the missing file or fix the Swift error, check that xcode-select points to Xcode 26 or later, and build again.";

pub fn compiled(part: &str, swiftc: io::Result<Output>) -> bool {
    match failure(swiftc) {
        Some(reason) => {
            left_out(part, &reason);
            false
        }
        None => true,
    }
}

pub fn left_out(part: &str, reason: &str) {
    let message = format!("{part} is missing from this build: {reason}\n{WHAT_TO_DO}");
    if is_release() {
        panic!("{message}");
    }
    for line in message.lines() {
        println!("cargo:warning={line}");
    }
}

fn failure(swiftc: io::Result<Output>) -> Option<String> {
    match swiftc {
        Ok(output) if output.status.success() => None,
        Ok(output) => Some(format!(
            "swiftc stopped with {}\n{}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )),
        Err(error) => Some(format!("swiftc could not run: {error}")),
    }
}

fn is_release() -> bool {
    std::env::var("REQUIRE_NATIVE_BAR").as_deref() == Ok("1")
}
