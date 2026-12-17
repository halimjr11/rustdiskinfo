#![windows_subsystem = "windows"]
mod disk;
mod hardware;
use hardware::View;
const PAGES: [&str; 5] = ["Storage", "Battery", "RAM", "CPU", "GPU"];
use std::{
    ptr::{null, null_mut},
    sync::mpsc::{self, Receiver, TryRecvError},
};
use windows_sys::Win32::{
    Foundation::*, Graphics::Gdi::*, System::LibraryLoader::GetModuleHandleW,
    UI::WindowsAndMessaging::*,
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
const W: i32 = 740;
const H: i32 = 680;
const INK: u32 = 0x39251b;
const MUTED: u32 = 0x806c5c;
const BLUE: u32 = 0xb25c23;
const WHITE: u32 = 0xffffff;
#[derive(Default)]
struct App {
    page: usize,
    views: Vec<View>,
    index: usize,
    job: Option<Receiver<Result<Vec<View>, String>>>,
    err: String,
}
thread_local! {static STATE:std::cell::RefCell<App>=Default::default();}
impl App {
    fn refresh(&mut self) {
        if self.job.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        self.job = Some(rx);
        let page = self.page;
        std::thread::spawn(move || {
            let _ = tx.send(hardware::scan(page));
        });
    }
    fn poll(&mut self) -> bool {
        let Some(rx) = &self.job else { return false };
        match rx.try_recv() {
            Err(TryRecvError::Empty) => return false,
            Ok(Ok(ds)) => {
                self.index = self.index.min(ds.len() - 1);
                self.views = ds;
                self.err.clear()
            }
            Ok(Err(e)) => self.err = e,
            Err(_) => self.err = "Scan interrupted".into(),
        }
        self.job = None;
        true
    }
    unsafe fn draw(&self, dc: HDC) {
        let fill = |x, y, w, h, c| {
            let brush = CreateSolidBrush(c);
            FillRect(
                dc,
                &RECT {
                    left: x,
                    top: y,
                    right: x + w,
                    bottom: y + h,
                },
                brush,
            );
            DeleteObject(brush);
        };
        let label = |x, y, w, size: i32, bold, c, s: &str, right: bool| {
            let font = CreateFontW(
                -size,
                0,
                0,
                0,
                if bold { 600 } else { 400 },
                0,
                0,
                0,
                1,
                0,
                0,
                5,
                0,
                wide("Segoe UI").as_ptr(),
            );
            let old = SelectObject(dc, font);
            SetTextColor(dc, c);
            let mut r = RECT {
                left: x,
                top: y,
                right: x + w,
                bottom: y + size + 12,
            };
            DrawTextW(
                dc,
                wide(s).as_ptr(),
                -1,
                &mut r,
                DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX | if right { DT_RIGHT } else { 0 },
            );
            SelectObject(dc, old);
            DeleteObject(font);
        };
        SetBkMode(dc, TRANSPARENT as i32);
        fill(0, 0, W, H, 0xfaf7f4);
        fill(0, 0, W, 64, INK);
        fill(24, 21, 5, 24, 0xc8df58);
        label(40, 15, 260, 24, true, WHITE, "RustDiskInfo", false);
        let n = self.views.len();
        if n > 1 {
            label(
                330,
                20,
                145,
                16,
                true,
                WHITE,
                &format!("{} {} of {}", PAGES[self.page], self.index + 1, n),
                true,
            );
            for (x, s) in [(490, "‹"), (536, "›")] {
                fill(x, 13, 40, 38, 0x573e30);
                label(x + 15, 13, 24, 24, true, WHITE, s, false)
            }
        }
        fill(596, 13, 120, 38, BLUE);
        label(
            619,
            20,
            96,
            16,
            true,
            WHITE,
            if self.job.is_some() {
                "Scanning…"
            } else {
                "Refresh   F5"
            },
            false,
        );
        if let Some(d) = self.views.get(self.index) {
            label(24, 76, 692, 26, true, INK, &d.title, false);
            label(25, 112, 690, 16, false, MUTED, &d.detail, false);
            for (i, (k, v)) in d.cards.iter().enumerate() {
                let c = match (i, v.as_str()) {
                    (0, "Healthy" | "OK" | "Charging") => 0x607e09,
                    (0, "Warning" | "Unhealthy" | "Error") => 0x2440bd,
                    (0, _) => MUTED,
                    (1, _) => BLUE,
                    _ => INK,
                };
                let x = 24 + i as i32 * 234;
                fill(x, 148, 224, 86, WHITE);
                fill(x, 148, 4, 86, c);
                label(x + 17, 158, 200, 15, true, MUTED, k, false);
                label(x + 16, 181, 203, 29, true, c, v, false)
            }
            label(25, 248, 690, 16, true, BLUE, &d.source, false);
            for (i, (k, v)) in d.rows.iter().enumerate() {
                let y = 280 + 27 * i as i32;
                fill(24, y, 692, 27, if i % 2 == 0 { WHITE } else { 0xf6f1ed });
                label(38, y + 3, 390, 15, false, INK, k, false);
                label(432, y + 3, 268, 15, true, INK, v, true);
            }
        } else {
            label(
                25,
                112,
                690,
                21,
                true,
                INK,
                if self.job.is_some() {
                    "Reading hardware information…"
                } else {
                    "Hardware information unavailable"
                },
                false,
            );
        }
        let (msg, c) = if !self.err.is_empty() {
            (format!("Scan failed. {}", self.err), 0x2440bd)
        } else {
            (
                if self.page < 3 {
                    "Refreshes every 60 seconds     •     — indicates unavailable data"
                } else {
                    "Press F5 to refresh     •     — indicates unavailable data"
                }
                .into(),
                MUTED,
            )
        };
        label(24, 644, 692, 14, false, c, &msg, false);
    }
}
unsafe extern "system" fn proc_win(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_CREATE => {
            STATE.with_borrow_mut(App::refresh);
            SetTimer(h, 1, 200, None);
            SetTimer(h, 2, 60000, None);
        }
        WM_COMMAND if (1..=5).contains(&w) => {
            STATE.with_borrow_mut(|a| {
                *a = App {
                    page: w - 1,
                    ..Default::default()
                };
                a.refresh();
            });
            CheckMenuRadioItem(GetMenu(h), 1, 5, w as u32, MF_BYCOMMAND);
            InvalidateRect(h, null(), 0);
        }
        WM_TIMER | WM_LBUTTONUP | WM_KEYDOWN => {
            let changed = STATE.with_borrow_mut(|a| {
                if m == WM_TIMER && w == 1 {
                    return a.poll();
                }
                let x = l as i16 as i32;
                let y = (l >> 16) as i16 as i32;
                let click = m == WM_LBUTTONUP && (13..51).contains(&y);
                if m == WM_TIMER && a.page < 3
                    || m == WM_KEYDOWN && w == 116
                    || click && (596..716).contains(&x)
                {
                    a.refresh()
                } else if !a.views.is_empty() {
                    let n = a.views.len();
                    if click && (490..530).contains(&x) || m == WM_KEYDOWN && w == 37 {
                        a.index = (a.index + n - 1) % n
                    }
                    if click && (536..576).contains(&x) || m == WM_KEYDOWN && w == 39 {
                        a.index = (a.index + 1) % n
                    }
                }
                true
            });
            if changed {
                InvalidateRect(h, null(), 0);
            }
        }
        WM_PAINT => {
            let mut ps = std::mem::zeroed();
            let target = BeginPaint(h, &mut ps);
            let dc = CreateCompatibleDC(target);
            let bmp = CreateCompatibleBitmap(target, W, H);
            let old = SelectObject(dc, bmp);
            STATE.with_borrow(|a| a.draw(dc));
            BitBlt(target, 0, 0, W, H, dc, 0, 0, SRCCOPY);
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            EndPaint(h, &ps);
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}
fn main() {
    unsafe {
        let module = GetModuleHandleW(null());
        let name = wide("RustDiskInfo");
        let cls = WNDCLASSW {
            hInstance: module,
            lpszClassName: name.as_ptr(),
            lpfnWndProc: Some(proc_win),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..std::mem::zeroed()
        };
        assert_ne!(RegisterClassW(&cls), 0);
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut r = RECT {
            left: 0,
            top: 0,
            right: W,
            bottom: H,
        };
        AdjustWindowRect(&mut r, style, 1);
        let menu = CreateMenu();
        for (i, title) in PAGES.iter().enumerate() {
            AppendMenuW(menu, MF_STRING, i + 1, wide(&format!("&{title}")).as_ptr());
        }
        CheckMenuRadioItem(menu, 1, 5, 1, MF_BYCOMMAND);
        let h = CreateWindowExW(
            0,
            name.as_ptr(),
            name.as_ptr(),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            r.right - r.left,
            r.bottom - r.top,
            null_mut(),
            menu,
            module,
            null(),
        );
        assert!(!h.is_null());
        ShowWindow(h, SW_SHOW);
        let mut msg = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
pub fn query(script: &str) -> Result<Vec<serde_json::Value>, String> {
    use serde_json::Value;
    use std::{os::windows::process::CommandExt, process::Command};
    let shell = std::path::PathBuf::from(
        std::env::var_os("SystemRoot").ok_or("Missing Windows directory")?,
    )
    .join(r"System32\WindowsPowerShell\v1.0\powershell.exe");
    let out = Command::new(shell)
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(0x08000000)
        .output()
        .map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr)
            .lines()
            .next()
            .unwrap_or("Windows query failed")
            .into());
    }
    let items: Vec<Value> = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    Ok(items)
}
