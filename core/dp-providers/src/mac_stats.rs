//! macOS readings for the cpu and memory providers: Mach host statistics and sysctl (Linux reads /proc instead).

use crate::cpu::Times;
use crate::memory::MemorySample;

/// [aggregate, core0, core1, ...] tick counts, the same shape `cpu::parse_stat` gives on Linux.
#[allow(deprecated)] // libc points at the mach2 crate for these; the calls themselves are stable.
pub fn cpu_times() -> Option<Vec<Times>> {
    let mut count: libc::natural_t = 0;
    let mut info: libc::processor_info_array_t = std::ptr::null_mut();
    let mut info_len: libc::mach_msg_type_number_t = 0;
    // SAFETY: out-pointers are valid; the kernel allocates `info`, which is freed below.
    let kr = unsafe {
        libc::host_processor_info(
            libc::mach_host_self(),
            libc::PROCESSOR_CPU_LOAD_INFO,
            &mut count,
            &mut info,
            &mut info_len,
        )
    };
    if kr != libc::KERN_SUCCESS || info.is_null() {
        return None;
    }
    let states = libc::CPU_STATE_MAX as usize;
    // SAFETY: the kernel returned `info_len` integers, `states` per processor.
    let ticks = unsafe { std::slice::from_raw_parts(info, info_len as usize) };
    let mut cores = Vec::with_capacity(count as usize);
    for c in 0..count as usize {
        let t = |s: i32| ticks[c * states + s as usize] as u32 as u64;
        let busy = t(libc::CPU_STATE_USER) + t(libc::CPU_STATE_SYSTEM) + t(libc::CPU_STATE_NICE);
        cores.push(Times {
            busy,
            total: busy + t(libc::CPU_STATE_IDLE),
        });
    }
    // SAFETY: frees exactly the region the kernel handed out.
    unsafe {
        libc::vm_deallocate(
            libc::mach_task_self(),
            info as libc::vm_address_t,
            info_len as usize * std::mem::size_of::<libc::integer_t>(),
        );
    }
    let all = cores.iter().fold(Times::default(), |a, c| Times {
        busy: a.busy + c.busy,
        total: a.total + c.total,
    });
    let mut out = vec![all];
    out.extend(cores);
    Some(out)
}

pub fn load1() -> f64 {
    let mut avg = [0f64; 3];
    // SAFETY: writes at most 3 doubles into `avg`.
    if unsafe { libc::getloadavg(avg.as_mut_ptr(), 3) } < 1 {
        return 0.0;
    }
    avg[0]
}

/// Only for plain C values (integers, C structs), where all-zero bytes are a valid value.
fn sysctl<T: Copy>(name: &str) -> Option<T> {
    let cname = std::ffi::CString::new(name).ok()?;
    // SAFETY: T is a plain C value (see above).
    let mut v: T = unsafe { std::mem::zeroed() };
    let mut len = std::mem::size_of::<T>();
    // SAFETY: `v` is a plain value of `len` bytes.
    let r = unsafe {
        libc::sysctlbyname(
            cname.as_ptr(),
            (&mut v as *mut T).cast(),
            &mut len,
            std::ptr::null_mut(),
            0,
        )
    };
    (r == 0).then_some(v)
}

/// Used = what Activity Monitor calls "Memory Used": app (internal - purgeable) + wired + compressed.
#[allow(deprecated)]
pub fn memory() -> Option<MemorySample> {
    let total: u64 = sysctl("hw.memsize")?;
    let page: u64 = sysctl::<libc::c_int>("hw.pagesize")? as u64;
    // SAFETY: a plain C struct; all zeroes is valid.
    let mut vm: libc::vm_statistics64 = unsafe { std::mem::zeroed() };
    let mut n = libc::HOST_VM_INFO64_COUNT;
    // SAFETY: `vm` has room for HOST_VM_INFO64_COUNT integers.
    let kr = unsafe {
        libc::host_statistics64(
            libc::mach_host_self(),
            libc::HOST_VM_INFO64,
            (&mut vm as *mut libc::vm_statistics64).cast(),
            &mut n,
        )
    };
    if kr != libc::KERN_SUCCESS {
        return None;
    }
    let app = (vm.internal_page_count as u64).saturating_sub(vm.purgeable_count as u64);
    let used = ((app + vm.wire_count as u64 + vm.compressor_page_count as u64) * page).min(total);
    let swap = sysctl::<libc::xsw_usage>("vm.swapusage");
    Some(MemorySample {
        total_bytes: total,
        used_bytes: used,
        available_bytes: total - used,
        swap_total_bytes: swap.map_or(0, |s| s.xsu_total),
        swap_used_bytes: swap.map_or(0, |s| s.xsu_used),
        pressure: None,
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn readings_are_sane() {
        let t = super::cpu_times().unwrap();
        assert!(t.len() >= 2 && t[0].total >= t[0].busy && t[0].total > 0);
        let m = super::memory().unwrap();
        assert!(m.total_bytes > 1 << 30 && m.used_bytes > 0 && m.used_bytes <= m.total_bytes);
        assert!(super::load1() >= 0.0);
    }
}
