use crate::disk::Disk;
use windows_sys::Win32::System::{Power::*, SystemInformation::*};

#[derive(Default, Debug)]
pub struct View {
    pub title: String,
    pub detail: String,
    pub source: String,
    pub cards: [(&'static str, String); 3],
    pub rows: Vec<(String, String)>,
}
impl From<Disk> for View {
    fn from(d: Disk) -> Self {
        Self {
            title: d.name,
            detail: d.detail,
            source: d.source,
            rows: d.rows,
            cards: [
                ("Drive health", d.health),
                ("Temperature", d.temp),
                ("Estimated life left", d.life),
            ],
        }
    }
}
const NA: &str = "—";
fn power(p: SYSTEM_POWER_STATUS) -> View {
    let flags = p.BatteryFlag;
    let absent = flags != 255 && flags & 128 != 0;
    let ac = match p.ACLineStatus {
        0 => "Offline",
        1 => "Online",
        _ => NA,
    };
    let status = if absent {
        "No battery"
    } else if flags == 255 {
        NA
    } else if flags & 8 != 0 {
        "Charging"
    } else if p.ACLineStatus == 0 {
        "On battery"
    } else if p.ACLineStatus == 1 {
        "Plugged in"
    } else {
        NA
    };
    let charge = if !absent && p.BatteryLifePercent <= 100 {
        format!("{}%", p.BatteryLifePercent)
    } else {
        NA.into()
    };
    let seconds = p.BatteryLifeTime;
    let time = if absent || seconds == u32::MAX || p.ACLineStatus != 0 {
        NA.into()
    } else {
        format!("{} h {} m", seconds / 3600, seconds % 3600 / 60)
    };
    let level = if absent || flags == 255 {
        NA
    } else if flags & 4 != 0 {
        "Critical"
    } else if flags & 2 != 0 {
        "Low"
    } else if flags & 1 != 0 {
        "High"
    } else {
        NA
    };
    View {
        title: "Battery".into(),
        detail: "Current charge and power source across the system".into(),
        source: "Windows power status".into(),
        cards: [
            ("Charge", charge),
            ("Status", status.into()),
            ("Time remaining", time),
        ],
        rows: vec![
            ("AC power".into(), ac.into()),
            (
                "Battery saver".into(),
                match p.SystemStatusFlag {
                    0 => "Off",
                    1 => "On",
                    _ => NA,
                }
                .into(),
            ),
            ("Charge level flag".into(), level.into()),
            (
                "Battery detected".into(),
                if absent {
                    "No"
                } else if flags == 255 {
                    NA
                } else {
                    "Yes"
                }
                .into(),
            ),
        ],
    }
}
fn gib(n: u64) -> String {
    format!("{:.2} GiB", n as f64 / 1073741824.0)
}
fn memory(m: MEMORYSTATUSEX) -> View {
    View {
        title: "Physical memory".into(),
        detail: "RAM available to Windows, excluding hardware reservations".into(),
        source: "Windows memory status".into(),
        cards: [
            ("Usable RAM", gib(m.ullTotalPhys)),
            ("Available", gib(m.ullAvailPhys)),
            ("Memory load", format!("{}%", m.dwMemoryLoad)),
        ],
        rows: vec![
            (
                "In use".into(),
                gib(m.ullTotalPhys.saturating_sub(m.ullAvailPhys)),
            ),
            (
                "Commit limit for this process".into(),
                gib(m.ullTotalPageFile),
            ),
            (
                "Available commit for this process".into(),
                gib(m.ullAvailPageFile),
            ),
        ],
    }
}
fn inventory(cpu: bool) -> Result<Vec<View>, String> {
    let script = if cpu {
        "Get-CimInstance Win32_Processor | Select-Object Name,Manufacturer,NumberOfCores,NumberOfLogicalProcessors,MaxClockSpeed,SocketDesignation,L2CacheSize,L3CacheSize"
    } else {
        "Get-CimInstance Win32_VideoController | Select-Object Name,AdapterCompatibility,DriverVersion,VideoProcessor,Status,CurrentHorizontalResolution,CurrentVerticalResolution,CurrentRefreshRate"
    };
    let data=crate::query(&format!("[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false); $ErrorActionPreference='Stop'; ConvertTo-Json -Compress -InputObject @({script})"))?;
    if data.is_empty() {
        return Err("No matching devices reported by Windows".into());
    }
    Ok(data
        .iter()
        .map(|v| {
            let field = |k: &str| {
                v[k].as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .unwrap_or(NA)
                    .to_string()
            };
            let num = |k: &str, unit: &str| {
                v[k].as_u64()
                    .filter(|n| *n > 0)
                    .map_or(NA.into(), |n| format!("{n}{unit}"))
            };
            if cpu {
                View {
                    title: field("Name"),
                    detail: field("Manufacturer"),
                    source: "Processor   /   Windows CIM".into(),
                    cards: [
                        ("Cores", num("NumberOfCores", "")),
                        ("Logical processors", num("NumberOfLogicalProcessors", "")),
                        ("Max clock reported", num("MaxClockSpeed", " MHz")),
                    ],
                    rows: vec![
                        ("Socket".into(), field("SocketDesignation")),
                        ("L2 cache".into(), num("L2CacheSize", " KB")),
                        ("L3 cache".into(), num("L3CacheSize", " KB")),
                    ],
                }
            } else {
                View {
                    title: field("Name"),
                    detail: field("AdapterCompatibility"),
                    source: "Graphics adapter   /   Windows CIM".into(),
                    cards: [
                        ("Status", field("Status")),
                        ("Display width", num("CurrentHorizontalResolution", " px")),
                        ("Display height", num("CurrentVerticalResolution", " px")),
                    ],
                    rows: vec![
                        ("Video processor".into(), field("VideoProcessor")),
                        ("Driver version".into(), field("DriverVersion")),
                        (
                            "Refresh rate".into(),
                            if v["CurrentRefreshRate"].as_u64().unwrap_or(0) > 1 {
                                num("CurrentRefreshRate", " Hz")
                            } else {
                                NA.into()
                            },
                        ),
                    ],
                }
            }
        })
        .collect())
}
pub fn scan(page: usize) -> Result<Vec<View>, String> {
    match page {
        0 => crate::disk::scan().map(|ds| ds.into_iter().map(View::from).collect()),
        1 => unsafe {
            let mut p = std::mem::zeroed();
            if GetSystemPowerStatus(&mut p) == 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
            Ok(vec![power(p)])
        },
        2 => unsafe {
            let mut m: MEMORYSTATUSEX = std::mem::zeroed();
            m.dwLength = std::mem::size_of_val(&m) as u32;
            if GlobalMemoryStatusEx(&mut m) == 0 {
                return Err(std::io::Error::last_os_error().to_string());
            }
            Ok(vec![memory(m)])
        },
        _ => inventory(page == 3),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown() {
        let mut p: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
        p.BatteryFlag = 255;
        p.BatteryLifePercent = 255;
        p.BatteryLifeTime = u32::MAX;
        assert!(power(p).cards.iter().all(|c| c.1 == NA));
    }
    #[test]
    fn unplugged() {
        let mut p: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
        p.BatteryLifeTime = 5400;
        p.BatteryLifePercent = 55;
        let v = power(p);
        assert_eq!(v.cards[2].1, "1 h 30 m");
        assert_eq!(v.cards[0].1, "55%");
    }
    #[test]
    fn absent() {
        let mut p: SYSTEM_POWER_STATUS = unsafe { std::mem::zeroed() };
        p.BatteryFlag = 128;
        let v = power(p);
        assert_eq!(v.cards[1].1, "No battery");
        assert_eq!(v.cards[0].1, NA);
    }
    #[test]
    fn units() {
        assert_eq!(gib(1 << 30), "1.00 GiB")
    }
    #[test]
    #[ignore = "reads live Windows hardware"]
    fn live() {
        for i in 0..5 {
            let views = scan(i).unwrap();
            assert!(!views.is_empty());
            for v in views {
                println!("{} {:?}", v.title, v.cards)
            }
        }
    }
}
