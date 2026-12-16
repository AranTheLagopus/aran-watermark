use crate::config::MacField;

pub fn format_mac(field: &MacField) -> Option<String> {
    let (name, bytes) = pick_adapter(field)?;
    let hex: Vec<String> = bytes.iter().map(|b| format!("{b:02X}")).collect();
    let mut s = match field.mac_style.as_str() {
        "colon" => hex.join(":"),
        "none" | "plain" => hex.concat(),
        _ => hex.join("-"), // dash
    };
    if !field.mac_uppercase {
        s = s.to_ascii_lowercase();
    }
    if field.show_interface {
        Some(format!("{name} {s}"))
    } else {
        Some(s)
    }
}

fn pick_adapter(field: &MacField) -> Option<(String, [u8; 6])> {
    let adapters = list_adapters();
    if adapters.is_empty() {
        return None;
    }
    if field.interface.eq_ignore_ascii_case("auto") {
        // Prefer Ethernet / Wi-Fi with non-zero MAC
        adapters
            .into_iter()
            .find(|a| a.1 != [0u8; 6])
            .or_else(|| list_adapters().into_iter().next())
    } else {
        adapters
            .into_iter()
            .find(|a| a.0.eq_ignore_ascii_case(&field.interface))
    }
}

#[cfg(windows)]
fn list_adapters() -> Vec<(String, [u8; 6])> {
    use std::mem;
    use windows::Win32::Foundation::ERROR_BUFFER_OVERFLOW;
    use windows::Win32::NetworkManagement::IpHelper::{
        GetAdaptersAddresses, GAA_FLAG_SKIP_ANYCAST, GAA_FLAG_SKIP_DNS_SERVER,
        GAA_FLAG_SKIP_MULTICAST, IP_ADAPTER_ADDRESSES_LH,
    };
    use windows::Win32::Networking::WinSock::AF_UNSPEC;

    unsafe {
        let mut size: u32 = 0;
        let flags = GAA_FLAG_SKIP_ANYCAST | GAA_FLAG_SKIP_MULTICAST | GAA_FLAG_SKIP_DNS_SERVER;
        let r = GetAdaptersAddresses(AF_UNSPEC.0 as u32, flags, None, None, &mut size);
        if r != ERROR_BUFFER_OVERFLOW.0 && size == 0 {
            return vec![];
        }
        let mut buf = vec![0u8; size as usize];
        let head = buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH;
        let r = GetAdaptersAddresses(AF_UNSPEC.0 as u32, flags, None, Some(head), &mut size);
        if r != 0 {
            return vec![];
        }

        let mut out = Vec::new();
        let mut cur = head;
        while !cur.is_null() {
            let a = &*cur;
            let name = a.FriendlyName.to_string().unwrap_or_default();
            let len = a.PhysicalAddressLength as usize;
            if len >= 6 {
                let mut mac = [0u8; 6];
                mac.copy_from_slice(&a.PhysicalAddress[..6]);
                // Skip all-zero and obviously virtual empty
                if mac != [0u8; 6] {
                    out.push((name, mac));
                }
            }
            cur = a.Next;
        }
        // Prefer longer / more "real" names first: keep order from API (usually fine)
        let _ = mem::size_of::<IP_ADAPTER_ADDRESSES_LH>();
        out
    }
}

#[cfg(not(windows))]
fn list_adapters() -> Vec<(String, [u8; 6])> {
    vec![]
}
