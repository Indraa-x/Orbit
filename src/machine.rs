#[repr(C)]
#[derive(Default)]
pub struct Stats {
    pub idle: u64,
    pub total: u64,
    pub cpu: f64,
    pub mem: f64,
    pub ram: u64,
    pub free: u64,
}

#[link(name = "kernel32")]
extern "system" {
    fn GetSystemTimes(idle: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
    fn GlobalMemoryStatusEx(data: *mut u64) -> i32;
}
pub extern "system" fn read(stats: &mut Stats) {
    let (mut idle, mut kernel, mut user) = (0, 0, 0);
    if unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) } != 0 {
        let total = kernel + user;
        if stats.total > 0 && total > stats.total {
            stats.cpu = (100.
                * (1. - idle.saturating_sub(stats.idle) as f64 / (total - stats.total) as f64))
                .clamp(0., 100.);
        }
        stats.idle = idle;
        stats.total = total;
    }
    let mut memory = [0u64; 8];
    memory[0] = 64;
    if unsafe { GlobalMemoryStatusEx(memory.as_mut_ptr()) } != 0 {
        stats.ram = memory[1];
        stats.free = memory[2];
        stats.mem = 100. * (stats.ram - stats.free) as f64 / stats.ram.max(1) as f64;
    }
}
#[test]
fn valid_reading() {
    let mut s = Stats::default();
    read(&mut s);
    assert!(s.total > 0 && s.ram >= s.free && s.ram > 0 && (0.0..=100.0).contains(&s.mem));
}
