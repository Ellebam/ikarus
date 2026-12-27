use super::Ticks;
use std::{ptr, sync::LazyLock};

unsafe extern "C" {
    fn mach_host_self() -> libc::host_t;
}

// One send right for the life of this process. Each call would acquire another.
// SAFETY: mach_host_self takes no arguments and returns a port in the calling task.
static HOST: LazyLock<libc::host_t> = LazyLock::new(|| unsafe { mach_host_self() });

pub(super) fn ticks() -> Option<Ticks> {
    let mut ticks = [0u32; 4];
    let mut count = libc::HOST_CPU_LOAD_INFO_COUNT;
    // SAFETY: HOST_CPU_LOAD_INFO writes four 32-bit tick counts into this array.
    let result = unsafe {
        libc::host_statistics(
            *HOST,
            libc::HOST_CPU_LOAD_INFO,
            ticks.as_mut_ptr().cast(),
            &mut count,
        )
    };
    if result != libc::KERN_SUCCESS || count != libc::HOST_CPU_LOAD_INFO_COUNT {
        return None;
    }
    let [user, system, idle, nice] = ticks.map(u64::from);
    // Mach accounts for interrupts in system time.
    Some([idle, user, nice, system, 0])
}

pub(super) fn memory() -> Option<(u64, u64)> {
    let mut total = 0u64;
    let mut size = size_of::<u64>();
    // SAFETY: hw.memsize returns a 64-bit byte count. The null input makes this read-only.
    let result = unsafe {
        libc::sysctlbyname(
            c"hw.memsize".as_ptr(),
            (&raw mut total).cast(),
            &mut size,
            ptr::null_mut(),
            0,
        )
    };
    if result != 0 || size != size_of::<u64>() || total == 0 {
        return None;
    }
    let mut count = libc::HOST_VM_INFO64_COUNT;
    // SAFETY: the structure contains only integers. The count is its size in Mach words.
    let mut vm: libc::vm_statistics64 = unsafe { std::mem::zeroed() };
    let result = unsafe {
        libc::host_statistics64(
            *HOST,
            libc::HOST_VM_INFO64,
            (&raw mut vm).cast(),
            &mut count,
        )
    };
    // Older kernels return a shorter structure. Only the prefix through inactive_count is needed.
    const WORDS: u32 = ((std::mem::offset_of!(libc::vm_statistics64, inactive_count)
        + size_of::<libc::natural_t>())
        / size_of::<libc::integer_t>()) as u32;
    if result != libc::KERN_SUCCESS || !(WORDS..=libc::HOST_VM_INFO64_COUNT).contains(&count) {
        return None;
    }
    // Inactive pages can be reclaimed, as can the cache in Linux MemAvailable.
    let pages = u64::from(vm.free_count) + u64::from(vm.inactive_count);
    // SAFETY: sysconf takes a supported page-size selector and no pointers.
    let size = unsafe { libc::sysconf(libc::_SC_PAGESIZE) };
    let bytes = pages.checked_mul(u64::try_from(size).ok().filter(|s| *s > 0)?)?;
    Some((total, bytes))
}

pub(super) fn load() -> Option<[f64; 3]> {
    let mut load = [0.0; 3];
    // SAFETY: getloadavg writes at most three doubles, in 1, 5 and 15 minute order.
    let count = unsafe { libc::getloadavg(load.as_mut_ptr(), 3) };
    (count == 3).then_some(load)
}
