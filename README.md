# RustDiskInfo

[Download the latest Windows release](https://github.com/halimjr11/rustdiskinfo/releases/latest) and choose RustDiskInfo-Setup-x64.exe for per-user installation or RustDiskInfo.exe for portable use. Both are unsigned. Compare the output of `Get-FileHash .\RustDiskInfo-Setup-x64.exe -Algorithm SHA256` with SHA256SUMS.txt before running Setup.

Setup installs under %LOCALAPPDATA%\Programs\RustDiskInfo and adds a Start menu shortcut. Remove via Settings > Apps > Installed apps. Close the application before upgrading. To package locally, install Inno Setup 6 and run `./installer/build.ps1 -Version 0.2.1` after the release build. CI verifies installation, installed binary hash and removal on a temporary Windows runner.

Run RustDiskInfo.exe on 64-bit Windows. Press F5 to scan or use the left and right arrows to switch disks. Only the selected Storage, Battery or RAM page refreshes once per minute. CPU and GPU refresh on selection or F5. Use the arrow keys to switch between multiple devices.

RustDiskInfo is an independent read-only hardware monitor for Windows x64.

Rust embeds a Windows PowerShell script for Get-Disk, partitions and optional reliability counters. Rust reads NVMe log page 02 directly through DeviceIoControl. Other drives depend on Windows counters, which may require administrator rights or be missing. No raw ATA attribute decoding, history, tray alerts or vendor-specific features. Only one NVMe drive was tested.

Drive health reflects Windows status with a warning for nonzero NVMe critical flags. Estimated life is 100 minus reported wear, floored at zero. It measures endurance, not time to failure. If a refresh fails, previous values may remain visible with a failure message.

## Build

With Rust installed on Windows, run cargo test --locked and cargo build --release --locked. The binary is in target/release.

## Hardware menu in 0.2.0

All new queries are read-only. They consume some CPU and memory while running. No benchmarks, device configuration, power policy changes or driver installation are performed.

- [Battery](https://learn.microsoft.com/en-us/windows/win32/api/winbase/ns-winbase-system_power_status) uses GetSystemPowerStatus. Charge is the current percentage, not battery health. Remaining time is hidden on AC or when unknown.
- [RAM](https://learn.microsoft.com/en-us/windows/win32/api/sysinfoapi/ns-sysinfoapi-memorystatusex) uses GlobalMemoryStatusEx. Physical totals reflect memory usable by Windows. Commit figures include virtual memory.
- [CPU](https://learn.microsoft.com/en-us/windows/win32/cimwin32prov/win32-processor) and [GPU](https://learn.microsoft.com/en-us/windows/win32/cimwin32prov/win32-videocontroller) use Get-CimInstance. Windows may omit display modes for inactive adapters. Processor clock is the reported maximum, not a live measurement.

Run cargo test --locked for offline unit tests. Run cargo test --locked hardware::tests::live -- --ignored --nocapture to read all five pages on a Windows host with storage and CIM access.

## CI and releases

Pull requests to main and pushes to main run formatting checks, unit tests and a locked Windows release build. Hardware tests are opt-in. Download windows-x64 from the Actions run for test builds.

To publish, update the package version and Cargo.lock together, push main, then push a matching tag such as v0.2.0. The workflow builds the tagged commit and publishes the executable and SHA-256 checksum after checks pass. Only the release job has write permission.
