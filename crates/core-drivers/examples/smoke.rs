//! Read-only smoke test: inventory, Windows Update offers, game components.
//! `cargo run -p core-drivers --example smoke`
fn main() {
    let started = std::time::Instant::now();
    let devices = core_drivers::inventory::list_devices().expect("inventory");
    println!("devices: {} in {:?}", devices.len(), started.elapsed());
    for device in devices.iter().take(6) {
        println!(
            "  {:?} | {} | {} | {:?} | {}",
            device.category, device.name, device.version, device.date, device.inf
        );
    }
    let problems: Vec<_> = devices.iter().filter(|d| d.problem_code != 0).collect();
    println!("problem devices: {}", problems.len());
    let started = std::time::Instant::now();
    let client = core_drivers::wua::WuaClient::start();
    let offers = client.search();
    match &offers {
        Ok(list) => {
            println!("offers: {} in {:?}", list.len(), started.elapsed());
            for offer in list.iter().take(8) {
                println!(
                    "  {} | hw={} | ver={:?} | date={:?} | size={:?}",
                    offer.title, offer.hardware_id, offer.version, offer.date, offer.size_bytes
                );
            }
        }
        Err(error) => println!("offers error: {error}"),
    }
    let report = core_drivers::scan::build_report(devices, offers, &Default::default());
    let outdated = report
        .items
        .iter()
        .filter(|i| i.status == core_drivers::DriverStatus::Outdated)
        .count();
    println!(
        "outdated: {outdated}, unmatched: {}",
        report.unmatched_offers.len()
    );
    for component in core_drivers::components::detect_all() {
        println!(
            "  [{}] {} {:?}",
            if component.installed { "x" } else { " " },
            component.name,
            component.version
        );
    }
    println!(
        "ghosts: {:?}",
        core_drivers::fixes::ghost_devices().map(|g| g.len())
    );
}
