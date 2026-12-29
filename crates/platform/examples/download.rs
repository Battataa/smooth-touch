//! Prints what the bar would say about a download of Steam.
fn main() {
    let Some(mut w) = smooth_platform::download::Watch::new() else { return println!("no Steam") };
    for _ in 0..std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(5) {
        let t = std::time::Instant::now();
        let p = w.look();
        println!("{:?} took {:.1} ms; {:.2} %, left {:?} s", p, t.elapsed().as_secs_f64() * 1000.0, p.as_ref().map_or(0.0, |p| p.part() * 100.0), p.as_ref().and_then(|p| p.left()));
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
}
