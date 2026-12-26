//! Какая сейчас сеть: Wi-Fi (или провод), сотовая или никакой. По ней загрузки ждут Wi-Fi, а приложение
//! без сети сразу берёт скачанное, не дожидаясь таймаутов.
//!
//! macOS и iOS — SCNetworkReachability: флаги для «любого адреса» отвечают мгновенно и без запроса в
//! сеть. Android и Windows сообщают сеть сами (`Host::network`); не сообщили — узнаём по ответу сервера.

use crate::config::NetKind;

#[cfg(target_vendor = "apple")]
pub fn kind() -> NetKind {
    use std::ffi::c_void;

    /// `struct sockaddr_in` для 0.0.0.0 — «любой адрес», как в примере Reachability от Apple.
    #[repr(C)]
    struct SockaddrIn {
        sin_len: u8,
        sin_family: u8,
        sin_port: u16,
        sin_addr: u32,
        sin_zero: [u8; 8],
    }

    const AF_INET: u8 = 2;
    const REACHABLE: u32 = 1 << 1;
    const CONNECTION_REQUIRED: u32 = 1 << 2;
    const IS_WWAN: u32 = 1 << 18;

    #[link(name = "SystemConfiguration", kind = "framework")]
    unsafe extern "C" {
        fn SCNetworkReachabilityCreateWithAddress(
            allocator: *const c_void,
            address: *const SockaddrIn,
        ) -> *mut c_void;
        fn SCNetworkReachabilityGetFlags(target: *mut c_void, flags: *mut u32) -> u8;
    }
    #[link(name = "CoreFoundation", kind = "framework")]
    unsafe extern "C" {
        fn CFRelease(cf: *const c_void);
    }

    let addr = SockaddrIn {
        sin_len: std::mem::size_of::<SockaddrIn>() as u8,
        sin_family: AF_INET,
        sin_port: 0,
        sin_addr: 0,
        sin_zero: [0; 8],
    };
    let mut flags = 0u32;
    // SAFETY: адрес живёт до конца вызова, объект освобождается CFRelease
    let ok = unsafe {
        let r = SCNetworkReachabilityCreateWithAddress(std::ptr::null(), &addr);
        if r.is_null() {
            return NetKind::Unknown;
        }
        let ok = SCNetworkReachabilityGetFlags(r, &mut flags) != 0;
        CFRelease(r);
        ok
    };
    if !ok {
        NetKind::Unknown
    } else if flags & REACHABLE == 0 || flags & CONNECTION_REQUIRED != 0 {
        NetKind::None
    } else if flags & IS_WWAN != 0 {
        NetKind::Cellular
    } else {
        NetKind::Wifi
    }
}

#[cfg(not(target_vendor = "apple"))]
pub fn kind() -> NetKind {
    NetKind::Unknown
}
