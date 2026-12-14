//! How fast documents are parsed, validated, resolved and written.
//!
//! Run with `cargo bench`.
//! This is a plain program without a benchmark framework, to keep the crate's
//! dependencies few: it reports the median of several runs, which is enough
//! to see a regression of tens of percent, and not enough to see one of two.

use std::hint::black_box;
use std::time::{Duration, Instant};

use jsonapi_kit::lossless;
use jsonapi_kit::{Document, Pointer, Query};

/// A compound document of `articles` articles, each with an author and three
/// comments, the way a list endpoint with `include` returns them.
fn compound(articles: usize) -> String {
    let mut data = Vec::new();
    let mut included = Vec::new();
    for i in 0..articles {
        let author = i % 50;
        data.push(format!(
            r#"{{"type":"articles","id":"{i}","attributes":{{"title":"Article number {i}","body":"Lorem ipsum dolor sit amet, consectetur adipiscing elit.","views":{},"rating":4.50,"published":true}},"relationships":{{"author":{{"links":{{"related":"/articles/{i}/author"}},"data":{{"type":"people","id":"{author}"}}}},"comments":{{"data":[{{"type":"comments","id":"{i}-0"}},{{"type":"comments","id":"{i}-1"}},{{"type":"comments","id":"{i}-2"}}]}}}},"links":{{"self":"/articles/{i}"}}}}"#,
            i * 7
        ));
        for c in 0..3 {
            included.push(format!(
                r#"{{"type":"comments","id":"{i}-{c}","attributes":{{"body":"Comment {c} on article {i}"}},"relationships":{{"author":{{"data":{{"type":"people","id":"{author}"}}}}}}}}"#
            ));
        }
    }
    for author in 0..articles.min(50) {
        included.push(format!(
            r#"{{"type":"people","id":"{author}","attributes":{{"firstName":"First{author}","lastName":"Last{author}"}}}}"#
        ));
    }
    format!(
        r#"{{"jsonapi":{{"version":"1.1"}},"links":{{"self":"/articles","next":"/articles?page[number]=2"}},"data":[{}],"included":[{}],"meta":{{"total":{articles}}}}}"#,
        data.join(","),
        included.join(",")
    )
}

/// Time `work`, and print the median time and the throughput.
fn measure<T>(name: &str, bytes: usize, mut work: impl FnMut() -> T) {
    // Find how many calls take about twenty milliseconds.
    let mut calls = 1u32;
    loop {
        let start = Instant::now();
        for _ in 0..calls {
            black_box(work());
        }
        if start.elapsed() > Duration::from_millis(20) || calls >= 1 << 20 {
            break;
        }
        calls *= 2;
    }

    let mut samples: Vec<Duration> = (0..15)
        .map(|_| {
            let start = Instant::now();
            for _ in 0..calls {
                black_box(work());
            }
            start.elapsed() / calls
        })
        .collect();
    samples.sort();
    let median = samples[samples.len() / 2];

    let throughput = if bytes == 0 {
        String::new()
    } else {
        let megabytes = bytes as f64 / (1024.0 * 1024.0);
        format!("{:8.1} MiB/s", megabytes / median.as_secs_f64())
    };
    println!("{name:<34} {median:>12.1?} {throughput}");
}

fn main() {
    // `cargo test --benches` runs this file too: do one small pass there.
    let quick = !std::env::args().any(|argument| argument == "--bench");
    let sizes: &[usize] = if quick { &[2] } else { &[1, 100, 2000] };

    for &articles in sizes {
        let json = compound(articles);
        let bytes = json.len();
        println!(
            "\n{articles} article(s), {} resources, {bytes} bytes",
            articles * 4 + articles.min(50)
        );

        let typed = Document::parse(&json).expect("the document parses");
        let loose = lossless::Document::parse(&json).expect("the document parses");
        assert!(typed.validate().is_ok());
        assert_eq!(loose.diagnostics(), []);
        if quick {
            assert_eq!(loose.to_json(), json);
            continue;
        }

        measure("serde_json::Value parse", bytes, || {
            serde_json::from_str::<serde_json::Value>(&json).unwrap()
        });
        measure("typed parse", bytes, || Document::parse(&json).unwrap());
        measure("typed validate", bytes, || typed.validate().is_ok());
        measure("typed index", bytes, || typed.index().len());
        measure("typed write", bytes, || typed.to_json().unwrap());
        measure("lossless parse", bytes, || {
            lossless::Document::parse(&json).unwrap()
        });
        measure("lossless diagnostics", bytes, || loose.diagnostics().len());
        measure("lossless index", bytes, || loose.index().len());
        measure("lossless write", bytes, || loose.to_json());
        measure("lossless edit one attribute", bytes, || {
            let mut copy = loose.clone();
            copy.set_attribute(&Pointer::from("/data/0"), "title", "Edited")
                .unwrap();
            copy
        });
    }

    if !quick {
        println!();
        let query = "include=author,comments.author&fields[articles]=title,body&fields[people]=name&sort=-created,title&page[number]=2&page[size]=10&filter[tag]=rust";
        measure("query parse", query.len(), || Query::parse(query).unwrap());
    }
}
