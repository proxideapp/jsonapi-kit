//! Any text into the query-string parsers.

#![no_main]

use jsonapi_kit::{IncludePaths, Query, Sort};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &str| {
    if let Ok(query) = Query::parse(data) {
        let _ = query.reserved_unknown();
        let _ = query.page.number();
    }
    let _ = Sort::parse(data);
    let _ = IncludePaths::parse(data);
});
