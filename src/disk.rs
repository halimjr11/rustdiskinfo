use serde_json::Value;
use std::ptr::null_mut;
use windows_sys::Win32::{Foundation::*, Storage::FileSystem::*, System::IO::DeviceIoControl};
#[derive(Debug, Default)]
pub struct Disk {
    pub name: String,
    pub detail: String,
    pub health: String,
    pub temp: String,
    pub life: String,
    pub source: String,
    pub rows: Vec<(String, String)>,
}
fn field(v: &Value) -> String {
    match v {
        Value::Null => "Unavailable".into(),
        Value::String(s) if s.trim().is_empty() => "Unavailable".into(),
        Value::String(s) => s.trim().into(),
        _ => v.to_string(),
    }
}
pub fn scan() -> Result<Vec<Disk>, String> {
    let items = crate::query(include_str!("disks.ps1"))?;
    if items.is_empty() {
        return Err("No disks reported by Windows".into());
    }
    Ok(items
        .iter()
        .map(|v| {
            let mut d = Disk {
                name: field(&v["model"]),
                detail: format!(
                    "Disk {}    /    {}    /    {:.1} GB    /    {}",
                    v["id"],
                    field(&v["bus"]),
                    v["size"].as_f64().unwrap_or_default() / 1e9,
                    v["volumes"].as_str().unwrap_or("")
                ),
                health: field(&v["health"]),
                source: "Windows storage counters".into(),
                ..Default::default()
            };
            d.add("Firmware", field(&v["firmware"]));
            d.add("Windows health", d.health.clone());
            if v["bus"] == "NVMe" {
                if let Some(log) = v["id"].as_u64().and_then(nvme) {
                    if d.decode(&log) {
                        return d;
                    }
                }
                d.source = "NVMe log unavailable   /   Windows counters".into();
            }
            d.metrics(v["temp"].as_i64().filter(|t| *t != 0), v["wear"].as_u64());
            for (k, label) in [
                ("hours", "Power-on hours"),
                ("reads", "Uncorrected read errors"),
                ("writes", "Uncorrected write errors"),
            ] {
                d.add(label, field(&v[k]))
            }
            d
        })
        .collect())
}
impl Disk {
    fn add(&mut self, k: &str, val: String) {
        self.rows.push((k.into(), val))
    }
    fn metrics(&mut self, t: Option<i64>, wear: Option<u64>) {
        self.temp = t.map_or("—".into(), |v| format!("{v} °C"));
        self.life = wear.map_or("—".into(), |v| format!("{}%", 100u64.saturating_sub(v)));
    }
    fn decode(&mut self, b: &[u8]) -> bool {
        if b.len() < 512 || b.iter().all(|&x| x == 0) || b.iter().all(|&x| x == 255) {
            return false;
        }
        self.source = "NVMe SMART   /   Health information".into();
        let kelvin = u16::from_le_bytes([b[1], b[2]]);
        self.metrics(
            (kelvin != 0 && kelvin != 65535).then_some(kelvin as i64 - 273),
            Some(b[5] as u64),
        );
        if b[0] != 0 && self.health != "Unhealthy" {
            self.health = "Warning".into()
        }
        self.add("Critical warning flags", format!("0x{:02X}", b[0]));
        self.add(
            "Available spare / threshold",
            format!("{}% / {}%", b[3], b[4]),
        );
        self.add("Endurance used", format!("{}%", b[5]));
        for (i, k) in [
            (32, "Host reads"),
            (48, "Host writes"),
            (96, "Controller busy time (min)"),
            (112, "Power cycles"),
            (128, "Power-on hours"),
            (144, "Unsafe shutdowns"),
            (160, "Media and data integrity errors"),
            (176, "Error log entries"),
        ] {
            let n = u128::from_le_bytes(b[i..i + 16].try_into().unwrap());
            self.add(
                k,
                if i < 64 {
                    format!("{:.2} TB", n as f64 * 512000.0 / 1e12)
                } else {
                    n.to_string()
                },
            )
        }
        true
    }
}
// IOCTL_STORAGE_QUERY_PROPERTY, StorageDeviceProtocolSpecificProperty.
// The protocol data offset is relative to the protocol structure at byte 8.
fn nvme(id: u64) -> Option<Vec<u8>> {
    let path = format!("\\\\.\\PhysicalDrive{id}\0");
    unsafe {
        let h = CreateFileA(
            path.as_ptr(),
            0,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            null_mut(),
            OPEN_EXISTING,
            0,
            null_mut(),
        );
        if h == INVALID_HANDLE_VALUE {
            return None;
        }
        let mut buf = [0u8; 560];
        for (dst, n) in buf.chunks_exact_mut(4).zip([50u32, 0, 3, 2, 2, 0, 40, 512]) {
            dst.copy_from_slice(&n.to_le_bytes())
        }
        let mut count = 0;
        let p = buf.as_mut_ptr().cast();
        let ok = DeviceIoControl(h, 0x2d1400, p, 560, p, 560, &mut count, null_mut());
        CloseHandle(h);
        if ok == 0 {
            return None;
        }
        let b = buf.get(..count as usize)?;
        let offset = u32::from_le_bytes(b.get(24..28)?.try_into().ok()?) as usize;
        if offset < 40 || u32::from_le_bytes(b.get(28..32)?.try_into().ok()?) < 512 {
            return None;
        }
        Some(b.get(8 + offset..520 + offset)?.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_pages() {
        for page in [&[0u8; 512][..], &[255; 512], &[1; 511]] {
            assert!(!Disk::default().decode(page))
        }
    }
    #[test]
    fn decodes_counters() {
        let mut b = [0; 512];
        b[1..3].copy_from_slice(&318u16.to_le_bytes());
        b[5] = 1;
        b[32..48].copy_from_slice(&1953125u128.to_le_bytes());
        b[128..144].copy_from_slice(&u128::MAX.to_le_bytes());
        let mut d = Disk::default();
        assert!(d.decode(&b));
        assert_eq!(d.temp, "45 °C");
        assert_eq!(d.life, "99%");
        assert!(d.rows.contains(&("Host reads".into(), "1.00 TB".into())));
        assert!(d
            .rows
            .contains(&("Power-on hours".into(), u128::MAX.to_string())));
    }
    #[test]
    fn handles_warning_and_exhausted_endurance() {
        let mut b = [0; 512];
        b[0] = 4;
        b[5] = 137;
        let mut d = Disk::default();
        assert!(d.decode(&b));
        assert_eq!(d.temp, "—");
        assert_eq!(d.life, "0%");
        assert_eq!(d.health, "Warning");
    }
}
