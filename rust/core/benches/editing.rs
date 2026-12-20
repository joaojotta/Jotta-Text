use jotta_text_core::Document;
use std::{hint::black_box, time::Instant};

fn main() {
    println!("Core edit/undo latency; excludes UI layout, loading and serialization.");
    println!("document_bytes,iterations,p50_us,p95_us,p99_us");
    for size in [100 * 1024, 1024 * 1024, 10 * 1024 * 1024] {
        let line = "let answer = 42; // sample line\n";
        let text = line.repeat(size / line.len() + 1);
        let mut doc = Document::new(0, "bench".into(), None, &text);
        let mut times = Vec::new();
        for index in 0..1100 {
            let position = doc.len_chars() / 2;
            let start = Instant::now();
            doc.replace(position..position, black_box("x"));
            black_box(doc.len_lines());
            doc.undo();
            if index >= 100 {
                times.push(start.elapsed().as_secs_f64() * 1_000_000.0);
            }
        }
        times.sort_by(f64::total_cmp);
        println!(
            "{},{},{:.3},{:.3},{:.3}",
            doc.len_bytes(),
            times.len(),
            times[499],
            times[949],
            times[989]
        );
    }
}
