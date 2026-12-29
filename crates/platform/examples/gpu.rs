//! Prints what the graphics card tells about itself.
fn main() {
    let t = std::time::Instant::now();
    let Some(mut r) = smooth_platform::gpu::Reader::new() else { return println!("no graphics card") };
    println!("found in {:?}", t.elapsed());
    for _ in 0..3 {
        let t = std::time::Instant::now();
        let c = r.read();
        println!("{c:#?} in {:?}", t.elapsed());
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}
