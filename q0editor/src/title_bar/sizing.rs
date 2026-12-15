//! Windows uses a borderless client area. Leave sizing to the OS, including
//! capture, cursors, minimum size and multi-monitor DPI changes.
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM},
    UI::{
        HiDpi::GetDpiForWindow,
        Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass},
        WindowsAndMessaging::{
            GetWindowLongW, GetWindowRect, IsZoomed, GWL_STYLE, HTBOTTOM, HTBOTTOMLEFT,
            HTBOTTOMRIGHT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, WM_NCDESTROY,
            WM_NCHITTEST, WS_THICKFRAME,
        },
    },
};

pub(crate) fn install(cc: &eframe::CreationContext<'_>) -> bool {
    let Ok(handle) = cc.window_handle() else {
        return false;
    };
    let RawWindowHandle::Win32(win) = handle.as_raw() else {
        return false;
    };
    // The creation callback runs on the window thread. No Rust data is
    // retained by Windows, and the subclass removes itself on destruction.
    unsafe { SetWindowSubclass(win.hwnd.get() as HWND, Some(window_proc), 1, 0) != 0 }
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: comctl32 supplies the live HWND and original message parameters.
    unsafe {
        if msg == WM_NCDESTROY {
            RemoveWindowSubclass(hwnd, Some(window_proc), id);
        }
        if msg == WM_NCHITTEST
            && IsZoomed(hwnd) == 0
            && GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_THICKFRAME != 0
        {
            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetWindowRect(hwnd, &mut rect) != 0 {
                // Screen coordinates are signed, including on monitors to the left.
                let x = l as i16 as i32;
                let y = (l >> 16) as i16 as i32;
                if let Some(hit) = edge(rect, x, y, GetDpiForWindow(hwnd)) {
                    return hit as LRESULT;
                }
            }
        }
        DefSubclassProc(hwnd, msg, w, l)
    }
}

fn edge(r: RECT, x: i32, y: i32, dpi: u32) -> Option<u32> {
    if x < r.left || x >= r.right || y < r.top || y >= r.bottom {
        return None;
    }
    let border = (5 * dpi.max(96) / 96) as i32;
    let left = x - r.left;
    let right = r.right - 1 - x;
    let top = y - r.top;
    let bottom = r.bottom - 1 - y;
    if left.min(right).min(top).min(bottom) >= border {
        return None;
    }
    let corner = 2 * border;
    Some(
        match (left < corner, right < corner, top < corner, bottom < corner) {
            (true, _, true, _) => HTTOPLEFT,
            (_, true, true, _) => HTTOPRIGHT,
            (true, _, _, true) => HTBOTTOMLEFT,
            (_, true, _, true) => HTBOTTOMRIGHT,
            _ if left < border => HTLEFT,
            _ if right < border => HTRIGHT,
            _ if top < border => HTTOP,
            _ => HTBOTTOM,
        },
    )
}

#[test]
fn borders_follow_dpi_and_negative_monitor_coordinates() {
    let r = RECT {
        left: -1500,
        right: -500,
        top: -100,
        bottom: 600,
    };
    for (x, y, hit) in [
        (-1499, -99, HTTOPLEFT),
        (-502, -99, HTTOPRIGHT),
        (-1499, 598, HTBOTTOMLEFT),
        (-503, 599, HTBOTTOMRIGHT),
        (-1496, 0, HTLEFT),
        (-501, 0, HTRIGHT),
        (-1000, -100, HTTOP),
        (-1000, 599, HTBOTTOM),
    ] {
        assert_eq!(edge(r, x, y, 96), Some(hit));
    }
    assert_eq!(edge(r, -1492, 0, 96), None);
    assert_eq!(edge(r, -1492, 0, 192), Some(HTLEFT));
    assert_eq!(edge(r, -1501, 0, 96), None);
}
