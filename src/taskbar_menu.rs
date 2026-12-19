#![allow(dead_code)]

#[cfg(not(windows))]
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl MenuRect {
    pub fn width(&self) -> i32 {
        (self.right - self.left).max(0)
    }

    pub fn height(&self) -> i32 {
        (self.bottom - self.top).max(0)
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.left && x < self.right && y >= self.top && y < self.bottom
    }
}

const TASK_MGR_NAMES: &[&str] = &[
    "görev yöneticisi",
    "task manager",
    "task-manager",
    "gestionnaire des tâches",
    "administrador de tareas",
    "gestione attività",
    "диспетчер задач",
    "gerenciador de tarefas",
    "menedżer zadań",
    "タスク マネージャー",
    "任务管理器",
    "작업 관리자",
];

const TASKBAR_SETTINGS_NAMES: &[&str] = &[
    "görev çubuğu ayarları",
    "taskbar settings",
    "taskleisteneinstellungen",
    "paramètres de la barre",
    "configuración de la barra",
    "impostazioni della barra",
    "параметры панели задач",
    "configurações da barra",
    "ustawienia paska zadań",
    "タスク バーの設定",
    "任务栏设置",
    "작업 표시줄 설정",
];

const WINX_ONLY_NAMES: &[&str] = &[
    "aygıt yöneticisi",
    "device manager",
    "disk yönetimi",
    "disk management",
    "olay görüntüleyici",
    "event viewer",
    "bilgisayar yönetimi",
    "computer management",
];

/// Normalizes Turkish dotted/dotless I case folding so `"GÖREV YÖNETİCİSİ"` matches `"görev yöneticisi"`.
pub fn normalize_match_text(s: &str) -> String {
    s.trim().to_lowercase().replace('\u{0307}', "")
}

/// Returns `true` for known non-menu shell windows that must never be treated as a context menu.
pub fn is_excluded_non_menu_class(cls: &str) -> bool {
    let lower = cls.trim().to_ascii_lowercase();
    matches!(
        lower.as_str(),
        "shell_traywnd"
            | "shell_secondarytraywnd"
            | "progman"
            | "workerw"
            | "cabinetwclass"
            | "shell_inputswitchtoplevelwindow"
            | "tasklistthumbnailwnd"
    )
}

/// Returns `true` when a window class name commonly hosts a Windows 10/11 taskbar context menu.
pub fn is_candidate_popup_class(cls: &str) -> bool {
    let trimmed = cls.trim();
    if trimmed.is_empty() || is_excluded_non_menu_class(trimmed) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower == "xaml_windowedpopupclass"
        || lower == "#32768"
        || lower == "microsoft.ui.content.popupwindowsitebridge"
        || lower == "popuphost"
        || lower.contains("popup")
        || lower.contains("menu")
}

/// Pure classifier: returns `true` only when the inspected menu items represent
/// the Windows 10/11 empty-space taskbar context menu (alongside Task Manager),
/// never WinX (`Win+X`), Jump Lists, or File Explorer menus.
pub fn is_taskbar_context_menu_items(items: &[(String, String)]) -> bool {
    let mut has_task_manager = false;
    let mut has_taskbar_settings = false;
    let mut has_winx_only = false;

    for (name, auto_id) in items {
        let nl = normalize_match_text(name);
        let al = normalize_match_text(auto_id);

        if WINX_ONLY_NAMES.iter().any(|k| nl.contains(k)) {
            has_winx_only = true;
        }
        if TASK_MGR_NAMES.iter().any(|k| nl.contains(k)) || al.contains("taskmanager") {
            has_task_manager = true;
        }
        if TASKBAR_SETTINGS_NAMES.iter().any(|k| nl.contains(k)) || al.contains("taskbarsettings") {
            has_taskbar_settings = true;
        }
    }

    !has_winx_only && has_task_manager && (has_taskbar_settings || items.len() <= 5)
}

/// Extracts localized Task Manager and Taskbar Settings labels from the native menu items.
pub fn extract_localized_menu_labels(items: &[(String, String)]) -> (String, String) {
    let mut task_mgr: Option<String> = None;
    let mut settings: Option<String> = None;

    for (name, auto_id) in items {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            continue;
        }
        let nl = normalize_match_text(trimmed);
        let al = normalize_match_text(auto_id);

        if task_mgr.is_none()
            && (TASK_MGR_NAMES.iter().any(|k| nl.contains(k)) || al.contains("taskmanager"))
        {
            task_mgr = Some(trimmed.to_string());
        }
        if settings.is_none()
            && (TASKBAR_SETTINGS_NAMES.iter().any(|k| nl.contains(k))
                || al.contains("taskbarsettings"))
        {
            settings = Some(trimmed.to_string());
        }
    }

    let tm_is_tr = task_mgr
        .as_deref()
        .map(|s| normalize_match_text(s).contains("görev"))
        .unwrap_or(true);
    let tm_label = task_mgr.unwrap_or_else(|| "Görev Yöneticisi".to_string());
    let set_label = settings.unwrap_or_else(|| {
        if tm_is_tr {
            "Görev çubuğu ayarları".to_string()
        } else {
            "Taskbar settings".to_string()
        }
    });
    (tm_label, set_label)
}

/// Computes the screen rect of the unified 3-item Windows 11 Fluent menu anchored to
/// the native taskbar menu's position and clamped strictly inside the monitor.
pub fn compute_unified_menu_rect(
    menu_rect: MenuRect,
    monitor_rect: MenuRect,
    dpi_scale: f32,
) -> MenuRect {
    let scale = dpi_scale.clamp(0.75, 4.0);
    let width = menu_rect.width().max((224.0 * scale).round() as i32);
    let pad_y = (6.0 * scale).round() as i32;
    let row_h = (36.0 * scale).round() as i32;
    let sep_h = (9.0 * scale).round() as i32;
    let height = pad_y * 2 + row_h * 3 + sep_h;
    let margin = 4;

    let mut top = menu_rect.bottom - height;
    if top < monitor_rect.top + margin {
        top = menu_rect.top;
    }
    let max_top = (monitor_rect.bottom - height - margin).max(monitor_rect.top + margin);
    top = top.clamp(monitor_rect.top + margin, max_top);

    let max_left = (monitor_rect.right - width - margin).max(monitor_rect.left + margin);
    let left = menu_rect.left.clamp(monitor_rect.left + margin, max_left);

    MenuRect {
        left,
        top,
        right: left + width,
        bottom: top + height,
    }
}

/// Returns the 3 row rects (`Görev Yöneticisi`, `babbs`, `Görev çubuğu ayarları`)
/// and the horizontal divider Y coordinate between Row 1 and Row 2.
pub fn unified_menu_row_rects(w: i32, h: i32, dpi_scale: f32) -> ([MenuRect; 3], i32) {
    let scale = dpi_scale.clamp(0.75, 4.0);
    let inset = (4.0 * scale).round() as i32;
    let pad_y = (6.0 * scale).round() as i32;
    let row_h = (36.0 * scale).round() as i32;
    let sep_h = (9.0 * scale).round() as i32;
    let right = (w - inset).max(inset + 1);

    let r0 = MenuRect {
        left: inset,
        top: pad_y,
        right,
        bottom: pad_y + row_h,
    };
    let r1 = MenuRect {
        left: inset,
        top: pad_y + row_h,
        right,
        bottom: pad_y + row_h * 2,
    };
    let sep_y = pad_y + row_h * 2 + sep_h / 2;
    let r2_top = pad_y + row_h * 2 + sep_h;
    let r2_bottom = (r2_top + row_h).min((h - pad_y).max(r2_top + 1));
    let r2 = MenuRect {
        left: inset,
        top: r2_top,
        right,
        bottom: r2_bottom,
    };
    ([r0, r1, r2], sep_y)
}

#[cfg(not(windows))]
pub fn run_taskbar_menu_helper() {}

#[cfg(not(windows))]
pub fn is_taskbar_menu_helper_running() -> bool {
    false
}

#[cfg(not(windows))]
pub fn stop_taskbar_menu_helper() {}

#[cfg(not(windows))]
pub fn start_taskbar_menu_helper_for_exe(_exe: &Path) {}

#[cfg(not(windows))]
pub fn signal_existing_babbs_to_show() -> bool {
    false
}

#[cfg(not(windows))]
pub fn create_activate_event() -> Option<isize> {
    None
}

#[cfg(not(windows))]
pub fn poll_activate_event(_handle: isize) -> bool {
    false
}

#[cfg(not(windows))]
pub fn close_activate_event(_handle: isize) {}

// ============================================================================
// Windows implementation
// ============================================================================
#[cfg(windows)]
mod win {
    use super::{
        compute_unified_menu_rect, extract_localized_menu_labels, is_candidate_popup_class,
        is_excluded_non_menu_class, is_taskbar_context_menu_items, normalize_match_text,
        unified_menu_row_rects, MenuRect,
    };
    use std::cell::RefCell;
    use std::collections::{HashMap, HashSet};
    use std::ffi::{c_void, OsStr};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::path::Path;
    use std::process::Command;
    use std::time::{Duration, Instant};

    use windows_sys::core::GUID;
    use windows_sys::Win32::Foundation::{
        CloseHandle, GetLastError, SysFreeString, SysStringLen, BOOL, ERROR_ALREADY_EXISTS,
        HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WAIT_OBJECT_0, WPARAM,
    };
    use windows_sys::Win32::Graphics::Gdi::{
        BeginPaint, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, CreateFontW, CreatePen,
        CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint, FillRect, GetMonitorInfoW,
        InvalidateRect, MonitorFromRect, RoundRect, SelectObject, SetBkMode, SetTextColor,
        CLEARTYPE_QUALITY, CLIP_DEFAULT_PRECIS, DEFAULT_CHARSET, DEFAULT_PITCH, DT_CENTER,
        DT_LEFT, DT_SINGLELINE, DT_VCENTER, FF_DONTCARE, FW_NORMAL, MONITORINFO,
        MONITOR_DEFAULTTONEAREST, OUT_DEFAULT_PRECIS, PAINTSTRUCT, PS_SOLID, SRCCOPY, TRANSPARENT,
    };
    use windows_sys::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED,
    };
    use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
    use windows_sys::Win32::System::Threading::{
        CreateEventW, CreateMutexW, OpenEventW, OpenProcess, QueryFullProcessImageNameW, SetEvent,
        WaitForSingleObject, EVENT_MODIFY_STATE, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, TrackMouseEvent, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
        TME_LEAVE, TRACKMOUSEEVENT, VK_DOWN, VK_ESCAPE, VK_RETURN, VK_UP,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, CallNextHookEx, CreateWindowExW, DefWindowProcW, DispatchMessageW,
        DrawIconEx, EnumWindows, FindWindowW, GetAncestor, GetClassNameW, GetClientRect,
        GetMessageW, GetWindowRect, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible,
        KillTimer, LoadCursorW, LoadImageW, PostMessageW, PostQuitMessage, RegisterClassW,
        SetForegroundWindow, SetLayeredWindowAttributes, SetTimer, SetWindowPos,
        SetWindowsHookExW, ShowWindow, TranslateMessage, UnhookWindowsHookEx, WindowFromPoint,
        DI_NORMAL, EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_SHOW, EVENT_SYSTEM_MENUPOPUPSTART,
        GA_ROOT, HHOOK, HWND_TOPMOST, IDC_ARROW, IMAGE_ICON, LR_SHARED, LWA_ALPHA, MSG,
        MSLLHOOKSTRUCT, OBJID_CLIENT, OBJID_WINDOW, SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW,
        SW_HIDE, SW_RESTORE, WA_INACTIVE, WH_MOUSE_LL, WINEVENT_OUTOFCONTEXT,
        WINEVENT_SKIPOWNPROCESS, WM_ACTIVATE, WM_APP, WM_CLOSE, WM_DESTROY, WM_ERASEBKGND,
        WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_PAINT, WM_RBUTTONDOWN,
        WM_RBUTTONUP, WM_TIMER, WNDCLASSW, WS_EX_LAYERED, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_OVERLAPPED, WS_POPUP,
    };
    const WM_MOUSELEAVE: u32 = 0x02A3;
    use winreg::enums::HKEY_CURRENT_USER;
    use winreg::RegKey;

    const ACTIVATE_EVENT_NAME: &str = "babbs_Activate_Event_V1";
    const HELPER_MUTEX_NAME: &str = "babbs_TaskbarMenuHelper_Mutex_V1";
    const CTRL_CLASS_NAME: &str = "babbs_TaskbarMenuHelper_CtrlCls";
    const CTRL_TITLE_NAME: &str = "babbs_TaskbarMenuHelper_CtrlWnd";
    const POPUP_CLASS_NAME: &str = "babbs_TaskbarMenuHelper_PopupCls";

    const WM_APP_INSPECT_POPUP: u32 = WM_APP + 1;
    const WM_APP_HIDE_POPUP: u32 = WM_APP + 3;
    const WM_APP_TASKBAR_RCLICK: u32 = WM_APP + 4;

    const TIMER_RETRY_PROBE: usize = 2;
    const TIMER_POST_RCLICK: usize = 3;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const UIA_BUTTON_CONTROL_TYPE_ID: i32 = 50000;
    const UIA_LIST_ITEM_CONTROL_TYPE_ID: i32 = 50007;
    const UIA_MENU_ITEM_CONTROL_TYPE_ID: i32 = 50011;
    const UIA_TEXT_CONTROL_TYPE_ID: i32 = 50020;
    const TREE_SCOPE_DESCENDANTS: i32 = 4;

    const CLSID_CUI_AUTOMATION: GUID = GUID::from_u128(0xff48dba4_60ef_4201_aa87_54103eef594e);
    const IID_IUI_AUTOMATION: GUID = GUID::from_u128(0x30cbe57d_d9d0_452a_ab13_7ac5ac4825ee);

    fn to_wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(Some(0)).collect()
    }

    fn rgb(r: u8, g: u8, b: u8) -> u32 {
        (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
    }

    // Minimal RAII wrapper for raw COM interface pointers (vtable slot 2 = Release).
    struct ComPtr(*mut c_void);

    impl ComPtr {
        fn as_ptr(&self) -> *mut c_void {
            self.0
        }

        unsafe fn vtable_slot<T: Copy>(&self, index: usize) -> T {
            let vtbl_ptr = *(self.0 as *const *const *const c_void);
            let fn_ptr = *vtbl_ptr.add(index);
            std::mem::transmute_copy(&fn_ptr)
        }
    }

    impl Drop for ComPtr {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe {
                    type ReleaseFn = unsafe extern "system" fn(*mut c_void) -> u32;
                    let release: ReleaseFn = self.vtable_slot(2);
                    let _ = release(self.0);
                }
                self.0 = std::ptr::null_mut();
            }
        }
    }

    struct HelperState {
        ctrl_hwnd: HWND,
        popup_hwnd: HWND,
        uia: Option<ComPtr>,
        pending_popup: HWND,
        retry_count: u8,
        rclick_pt: Option<(i32, i32)>,
        rclick_taskbar_rc: Option<MenuRect>,
        rclick_ticks: u8,
        menu_visible: bool,
        hovered_row: Option<usize>,
        pressed_row: Option<usize>,
        tracking_mouse: bool,
        light_theme: bool,
        dpi_scale: f32,
        label_taskmgr: String,
        label_settings: String,
        last_replaced_at: Option<Instant>,
        pid_shell_cache: HashMap<u32, bool>,
        hook_menu: HWINEVENTHOOK,
        hook_obj: HWINEVENTHOOK,
        hook_mouse: HHOOK,
    }

    impl Default for HelperState {
        fn default() -> Self {
            Self {
                ctrl_hwnd: std::ptr::null_mut(),
                popup_hwnd: std::ptr::null_mut(),
                uia: None,
                pending_popup: std::ptr::null_mut(),
                retry_count: 0,
                rclick_pt: None,
                rclick_taskbar_rc: None,
                rclick_ticks: 0,
                menu_visible: false,
                hovered_row: None,
                pressed_row: None,
                tracking_mouse: false,
                light_theme: false,
                dpi_scale: 1.0,
                label_taskmgr: "Görev Yöneticisi".to_string(),
                label_settings: "Görev çubuğu ayarları".to_string(),
                last_replaced_at: None,
                pid_shell_cache: HashMap::new(),
                hook_menu: std::ptr::null_mut(),
                hook_obj: std::ptr::null_mut(),
                hook_mouse: std::ptr::null_mut(),
            }
        }
    }

    thread_local! {
        static HELPER_STATE: RefCell<HelperState> = RefCell::new(HelperState::default());
    }

    // ------------------------------------------------------------------------
    // Single-instance activation event
    // ------------------------------------------------------------------------
    pub fn create_activate_event() -> Option<isize> {
        let name = to_wide(ACTIVATE_EVENT_NAME);
        unsafe {
            let h = CreateEventW(std::ptr::null(), 0, 0, name.as_ptr());
            if h.is_null() {
                None
            } else {
                Some(h as isize)
            }
        }
    }

    pub fn poll_activate_event(handle: isize) -> bool {
        if handle == 0 {
            return false;
        }
        unsafe { WaitForSingleObject(handle as HANDLE, 0) == WAIT_OBJECT_0 }
    }

    pub fn close_activate_event(handle: isize) {
        if handle != 0 {
            unsafe {
                let _ = CloseHandle(handle as HANDLE);
            }
        }
    }

    pub fn signal_existing_babbs_to_show() -> bool {
        let mut signaled = false;
        let ev_name = to_wide(ACTIVATE_EVENT_NAME);
        unsafe {
            let h = OpenEventW(EVENT_MODIFY_STATE, 0, ev_name.as_ptr());
            if !h.is_null() {
                let _ = SetEvent(h);
                let _ = CloseHandle(h);
                signaled = true;
            }
            let title = to_wide("babbs");
            let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if !hwnd.is_null() {
                if IsIconic(hwnd) != 0 {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                let _ = SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW,
                );
                let _ = BringWindowToTop(hwnd);
                let _ = SetForegroundWindow(hwnd);
                signaled = true;
            }
        }
        signaled
    }

    // ------------------------------------------------------------------------
    // Helper lifecycle controls
    // ------------------------------------------------------------------------
    pub fn is_taskbar_menu_helper_running() -> bool {
        let title = to_wide(CTRL_TITLE_NAME);
        unsafe { !FindWindowW(std::ptr::null(), title.as_ptr()).is_null() }
    }

    pub fn stop_taskbar_menu_helper() {
        let title = to_wide(CTRL_TITLE_NAME);
        unsafe {
            let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if !hwnd.is_null() {
                let _ = PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
        }
    }

    pub fn start_taskbar_menu_helper_for_exe(exe: &Path) {
        if !exe.exists() {
            return;
        }
        let _ = Command::new(exe)
            .arg("--taskbar-menu-helper")
            .creation_flags(CREATE_NO_WINDOW)
            .spawn();
    }

    // ------------------------------------------------------------------------
    // DPI, Theme, DWM, Process & Taskbar geometry helpers
    // ------------------------------------------------------------------------
    fn enable_per_monitor_dpi_awareness() {
        type FnSetDpiCtx = unsafe extern "system" fn(isize) -> BOOL;
        let user32 = to_wide("user32.dll");
        unsafe {
            let m = LoadLibraryW(user32.as_ptr());
            if m.is_null() {
                return;
            }
            if let Some(p) = GetProcAddress(m, b"SetProcessDpiAwarenessContext\0".as_ptr()) {
                let f: FnSetDpiCtx = std::mem::transmute(p);
                // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 = -4
                let _ = f(-4isize);
            }
        }
    }

    fn get_dpi_scale_for_hwnd(hwnd: HWND) -> f32 {
        type FnGetDpiForWindow = unsafe extern "system" fn(HWND) -> u32;
        static GET_DPI: std::sync::OnceLock<Option<FnGetDpiForWindow>> = std::sync::OnceLock::new();
        let func = *GET_DPI.get_or_init(|| {
            let user32 = to_wide("user32.dll");
            unsafe {
                let m = LoadLibraryW(user32.as_ptr());
                if m.is_null() {
                    return None;
                }
                let p = GetProcAddress(m, b"GetDpiForWindow\0".as_ptr())?;
                Some(std::mem::transmute(p))
            }
        });
        if let Some(f) = func {
            let dpi = unsafe { f(hwnd) };
            if (72..=480).contains(&dpi) {
                return dpi as f32 / 96.0;
            }
        }
        1.0
    }

    fn is_system_light_theme() -> bool {
        let hkcu = RegKey::predef(HKEY_CURRENT_USER);
        if let Ok(key) =
            hkcu.open_subkey(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize")
        {
            if let Ok(val) = key.get_value::<u32, _>("SystemUsesLightTheme") {
                return val != 0;
            }
        }
        false
    }

    fn apply_dwm_popup_style(hwnd: HWND, light: bool) {
        type FnDwmSetWindowAttribute =
            unsafe extern "system" fn(HWND, u32, *const c_void, u32) -> i32;
        static DWM_SET: std::sync::OnceLock<Option<FnDwmSetWindowAttribute>> =
            std::sync::OnceLock::new();
        let Some(dwm_set) = *DWM_SET.get_or_init(|| {
            let w = to_wide("dwmapi.dll");
            unsafe {
                let m = LoadLibraryW(w.as_ptr());
                if m.is_null() {
                    return None;
                }
                let p = GetProcAddress(m, b"DwmSetWindowAttribute\0".as_ptr())?;
                Some(std::mem::transmute(p))
            }
        }) else {
            return;
        };
        unsafe {
            // DWMWA_WINDOW_CORNER_PREFERENCE = 33 -> DWMWCP_ROUND (2)
            let round: u32 = 2;
            let _ = dwm_set(hwnd, 33, &round as *const u32 as *const c_void, 4);
            // DWMWA_BORDER_COLOR = 34
            let border = if light {
                rgb(0xD8, 0xD8, 0xD8)
            } else {
                rgb(0x45, 0x41, 0x45)
            };
            let _ = dwm_set(hwnd, 34, &border as *const u32 as *const c_void, 4);
            // DWMWA_USE_IMMERSIVE_DARK_MODE = 20
            let dark: u32 = if light { 0 } else { 1 };
            let _ = dwm_set(hwnd, 20, &dark as *const u32 as *const c_void, 4);
        }
    }

    fn get_extended_frame_rect(hwnd: HWND) -> Option<MenuRect> {
        type FnDwmGetWindowAttribute =
            unsafe extern "system" fn(HWND, u32, *mut c_void, u32) -> i32;
        static DWM_GET: std::sync::OnceLock<Option<FnDwmGetWindowAttribute>> =
            std::sync::OnceLock::new();
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if let Some(dwm_get) = *DWM_GET.get_or_init(|| {
            let w = to_wide("dwmapi.dll");
            unsafe {
                let m = LoadLibraryW(w.as_ptr());
                if m.is_null() {
                    return None;
                }
                let p = GetProcAddress(m, b"DwmGetWindowAttribute\0".as_ptr())?;
                Some(std::mem::transmute(p))
            }
        }) {
            // DWMWA_EXTENDED_FRAME_BOUNDS = 9
            let hr = unsafe {
                dwm_get(
                    hwnd,
                    9,
                    &mut rc as *mut RECT as *mut c_void,
                    std::mem::size_of::<RECT>() as u32,
                )
            };
            if hr == 0 && rc.right > rc.left && rc.bottom > rc.top {
                return Some(MenuRect {
                    left: rc.left,
                    top: rc.top,
                    right: rc.right,
                    bottom: rc.bottom,
                });
            }
        }
        if unsafe { GetWindowRect(hwnd, &mut rc) } != 0 && rc.right > rc.left && rc.bottom > rc.top {
            Some(MenuRect {
                left: rc.left,
                top: rc.top,
                right: rc.right,
                bottom: rc.bottom,
            })
        } else {
            None
        }
    }

    fn get_monitor_rect_for_rect(mr: MenuRect) -> MenuRect {
        let rc = RECT {
            left: mr.left,
            top: mr.top,
            right: mr.right,
            bottom: mr.bottom,
        };
        unsafe {
            let hmon = MonitorFromRect(&rc, MONITOR_DEFAULTTONEAREST);
            if !hmon.is_null() {
                let mut info: MONITORINFO = std::mem::zeroed();
                info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
                if GetMonitorInfoW(hmon, &mut info) != 0 {
                    return MenuRect {
                        left: info.rcMonitor.left,
                        top: info.rcMonitor.top,
                        right: info.rcMonitor.right,
                        bottom: info.rcMonitor.bottom,
                    };
                }
            }
        }
        MenuRect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        }
    }

    fn get_window_class_name(hwnd: HWND) -> String {
        let mut buf = [0u16; 128];
        let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if len > 0 {
            String::from_utf16_lossy(&buf[..len as usize])
        } else {
            String::new()
        }
    }

    fn is_window_cloaked(hwnd: HWND) -> bool {
        type FnDwmGetWindowAttribute =
            unsafe extern "system" fn(HWND, u32, *mut c_void, u32) -> i32;
        static DWM_GET: std::sync::OnceLock<Option<FnDwmGetWindowAttribute>> =
            std::sync::OnceLock::new();
        let Some(dwm_get) = *DWM_GET.get_or_init(|| {
            let w = to_wide("dwmapi.dll");
            unsafe {
                let m = LoadLibraryW(w.as_ptr());
                if m.is_null() {
                    return None;
                }
                let p = GetProcAddress(m, b"DwmGetWindowAttribute\0".as_ptr())?;
                Some(std::mem::transmute(p))
            }
        }) else {
            return false;
        };
        let mut cloaked: u32 = 0;
        // DWMWA_CLOAKED = 14
        let hr = unsafe {
            dwm_get(
                hwnd,
                14,
                &mut cloaked as *mut u32 as *mut c_void,
                std::mem::size_of::<u32>() as u32,
            )
        };
        hr == 0 && cloaked != 0
    }

    fn is_shell_window(hwnd: HWND, cache: &mut HashMap<u32, bool>) -> bool {
        let mut pid = 0u32;
        unsafe {
            GetWindowThreadProcessId(hwnd, &mut pid);
        }
        if pid == 0 {
            return false;
        }
        if let Some(&cached) = cache.get(&pid) {
            return cached;
        }
        let mut is_shell = false;
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if !h.is_null() {
                let mut buf = [0u16; 512];
                let mut len = buf.len() as u32;
                if QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut len) != 0 && len > 0 {
                    let s = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
                    is_shell = s.ends_with(r"\explorer.exe")
                        || s.ends_with(r"\shellhost.exe")
                        || s.ends_with(r"\startmenuexperiencehost.exe")
                        || s.ends_with(r"\shellexperiencehost.exe");
                }
                let _ = CloseHandle(h);
            }
        }
        if cache.len() > 64 {
            cache.clear();
        }
        cache.insert(pid, is_shell);
        is_shell
    }

    fn find_taskbar_rect_at_point(x: i32, y: i32) -> Option<MenuRect> {
        struct Ctx {
            x: i32,
            y: i32,
            found: Option<MenuRect>,
        }
        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let ctx = &mut *(lparam as *mut Ctx);
            if IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let cls = get_window_class_name(hwnd);
            if cls != "Shell_TrayWnd" && cls != "Shell_SecondaryTrayWnd" {
                return 1;
            }
            let mut tr = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetWindowRect(hwnd, &mut tr) != 0
                && ctx.x >= tr.left
                && ctx.x <= tr.right
                && ctx.y >= tr.top
                && ctx.y <= tr.bottom
            {
                ctx.found = Some(MenuRect {
                    left: tr.left,
                    top: tr.top,
                    right: tr.right,
                    bottom: tr.bottom,
                });
                return 0;
            }
            1
        }
        let mut ctx = Ctx { x, y, found: None };
        unsafe {
            let _ = EnumWindows(Some(enum_cb), (&mut ctx as *mut Ctx) as LPARAM);
        }
        ctx.found
    }

    fn is_near_any_taskbar(target: HWND) -> bool {
        let Some(menu_rc) = get_extended_frame_rect(target) else {
            return false;
        };
        struct Ctx {
            menu_rc: MenuRect,
            found: bool,
        }
        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let ctx = &mut *(lparam as *mut Ctx);
            if IsWindowVisible(hwnd) == 0 {
                return 1;
            }
            let cls = get_window_class_name(hwnd);
            if cls != "Shell_TrayWnd" && cls != "Shell_SecondaryTrayWnd" {
                return 1;
            }
            let mut tr = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            if GetWindowRect(hwnd, &mut tr) != 0 {
                let pad = 96;
                let m = ctx.menu_rc;
                if m.right >= tr.left - pad
                    && m.left <= tr.right + pad
                    && m.bottom >= tr.top - pad
                    && m.top <= tr.bottom + pad
                {
                    ctx.found = true;
                    return 0;
                }
            }
            1
        }
        let mut ctx = Ctx {
            menu_rc,
            found: false,
        };
        unsafe {
            let _ = EnumWindows(Some(enum_cb), (&mut ctx as *mut Ctx) as LPARAM);
        }
        ctx.found
    }

    /// Probes 6 screen points directly above/below the right-clicked taskbar position via
    /// `WindowFromPoint`, catching any popup window regardless of its window class name.
    fn probe_popups_near_rclick(rx: i32, tb_rc: MenuRect, own_popup: HWND) -> Vec<HWND> {
        let mon_rc = get_monitor_rect_for_rect(tb_rc);
        let mon_mid_y = (mon_rc.top + mon_rc.bottom) / 2;
        let tb_mid_y = (tb_rc.top + tb_rc.bottom) / 2;
        let ys = if tb_mid_y >= mon_mid_y {
            [tb_rc.top - 32, tb_rc.top - 64]
        } else {
            [tb_rc.bottom + 32, tb_rc.bottom + 64]
        };
        let xs = [rx, rx - 60, rx + 60];

        let mut seen = HashSet::new();
        let mut out = Vec::new();
        unsafe {
            for y in ys {
                for x in xs {
                    let pt = POINT { x, y };
                    let h = WindowFromPoint(pt);
                    if h.is_null() {
                        continue;
                    }
                    let anc = GetAncestor(h, GA_ROOT);
                    let root = if anc.is_null() { h } else { anc };
                    if root.is_null()
                        || root == own_popup
                        || IsWindowVisible(root) == 0
                        || is_window_cloaked(root)
                    {
                        continue;
                    }
                    let cls = get_window_class_name(root);
                    if is_excluded_non_menu_class(&cls) {
                        continue;
                    }
                    if seen.insert(root as usize) {
                        out.push(root);
                    }
                }
            }
        }
        out
    }

    /// Enumerates all visible, uncloaked top-level shell windows near any taskbar with menu-like size.
    fn enumerate_taskbar_popup_candidates(
        own_popup: HWND,
        cache: &mut HashMap<u32, bool>,
    ) -> Vec<HWND> {
        struct Ctx<'a> {
            own_popup: HWND,
            cache: &'a mut HashMap<u32, bool>,
            out: Vec<HWND>,
        }
        unsafe extern "system" fn enum_cb(hwnd: HWND, lparam: LPARAM) -> BOOL {
            let ctx = &mut *(lparam as *mut Ctx<'_>);
            if hwnd == ctx.own_popup || IsWindowVisible(hwnd) == 0 || is_window_cloaked(hwnd) {
                return 1;
            }
            let cls = get_window_class_name(hwnd);
            if is_excluded_non_menu_class(&cls) {
                return 1;
            }
            if !is_shell_window(hwnd, ctx.cache) {
                return 1;
            }
            if let Some(rc) = get_extended_frame_rect(hwnd) {
                let w = rc.width();
                let h = rc.height();
                if (80..=640).contains(&w) && (24..=640).contains(&h) && is_near_any_taskbar(hwnd) {
                    ctx.out.push(hwnd);
                }
            }
            1
        }
        let mut ctx = Ctx {
            own_popup,
            cache,
            out: Vec::new(),
        };
        unsafe {
            let _ = EnumWindows(Some(enum_cb), (&mut ctx as *mut Ctx<'_>) as LPARAM);
        }
        ctx.out
    }

    // ------------------------------------------------------------------------
    // UI Automation COM inspection (verified Windows SDK vtable slots)
    // ------------------------------------------------------------------------
    fn create_uia_instance() -> Option<ComPtr> {
        let mut raw: *mut c_void = std::ptr::null_mut();
        let hr = unsafe {
            CoCreateInstance(
                &CLSID_CUI_AUTOMATION,
                std::ptr::null_mut(),
                CLSCTX_INPROC_SERVER,
                &IID_IUI_AUTOMATION,
                &mut raw,
            )
        };
        if hr >= 0 && !raw.is_null() {
            Some(ComPtr(raw))
        } else {
            None
        }
    }

    unsafe fn take_bstr_string(bstr: *mut u16) -> String {
        if bstr.is_null() {
            return String::new();
        }
        let len = SysStringLen(bstr) as usize;
        let out = if len > 0 {
            let slice = std::slice::from_raw_parts(bstr, len);
            String::from_utf16_lossy(slice)
        } else {
            String::new()
        };
        SysFreeString(bstr);
        out
    }

    struct ProbeResult {
        items: Vec<(String, String)>,
        union_rect: Option<MenuRect>,
    }

    fn read_uia_element_info(el: &ComPtr) -> (i32, String, String, Option<MenuRect>) {
        unsafe {
            // get_CurrentControlType [slot 21]
            type FnGetControlType = unsafe extern "system" fn(*mut c_void, *mut i32) -> i32;
            let get_ct: FnGetControlType = el.vtable_slot(21);
            let mut ct = 0i32;
            let _ = get_ct(el.as_ptr(), &mut ct);

            // get_CurrentName [slot 23]
            type FnGetBstr = unsafe extern "system" fn(*mut c_void, *mut *mut u16) -> i32;
            let get_name: FnGetBstr = el.vtable_slot(23);
            let mut name_bstr: *mut u16 = std::ptr::null_mut();
            let name = if get_name(el.as_ptr(), &mut name_bstr) >= 0 {
                take_bstr_string(name_bstr)
            } else {
                String::new()
            };

            // get_CurrentAutomationId [slot 29]
            let get_aid: FnGetBstr = el.vtable_slot(29);
            let mut aid_bstr: *mut u16 = std::ptr::null_mut();
            let auto_id = if get_aid(el.as_ptr(), &mut aid_bstr) >= 0 {
                take_bstr_string(aid_bstr)
            } else {
                String::new()
            };

            // get_CurrentBoundingRectangle [slot 43]
            type FnGetRect = unsafe extern "system" fn(*mut c_void, *mut RECT) -> i32;
            let get_rect: FnGetRect = el.vtable_slot(43);
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let rect = if get_rect(el.as_ptr(), &mut rc) >= 0
                && rc.right > rc.left
                && rc.bottom > rc.top
            {
                Some(MenuRect {
                    left: rc.left,
                    top: rc.top,
                    right: rc.right,
                    bottom: rc.bottom,
                })
            } else {
                None
            };

            (ct, name, auto_id, rect)
        }
    }

    fn merge_union_rect(acc: &mut Option<MenuRect>, mr: Option<MenuRect>) {
        if let Some(m) = mr {
            *acc = Some(match *acc {
                Some(u) => MenuRect {
                    left: u.left.min(m.left),
                    top: u.top.min(m.top),
                    right: u.right.max(m.right),
                    bottom: u.bottom.max(m.bottom),
                },
                None => m,
            });
        }
    }

    fn probe_popup_menu_items(uia: &ComPtr, hwnd: HWND) -> ProbeResult {
        let mut res = ProbeResult {
            items: Vec::new(),
            union_rect: None,
        };
        let mut fallback_items: Vec<(String, String)> = Vec::new();
        let mut fallback_rect: Option<MenuRect> = None;

        unsafe {
            // IUIAutomation::ElementFromHandle [slot 6]
            type FnElementFromHandle =
                unsafe extern "system" fn(*mut c_void, HWND, *mut *mut c_void) -> i32;
            let elem_from_hwnd: FnElementFromHandle = uia.vtable_slot(6);
            let mut root_raw: *mut c_void = std::ptr::null_mut();
            if elem_from_hwnd(uia.as_ptr(), hwnd, &mut root_raw) >= 0 && !root_raw.is_null() {
                let root = ComPtr(root_raw);

                // IUIAutomation::CreateTrueCondition [slot 21]
                type FnCreateTrueCond =
                    unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> i32;
                let create_true: FnCreateTrueCond = uia.vtable_slot(21);
                let mut cond_raw: *mut c_void = std::ptr::null_mut();
                if create_true(uia.as_ptr(), &mut cond_raw) >= 0 && !cond_raw.is_null() {
                    let cond = ComPtr(cond_raw);

                    // IUIAutomationElement::FindAll [slot 6]
                    type FnFindAll = unsafe extern "system" fn(
                        *mut c_void,
                        i32,
                        *mut c_void,
                        *mut *mut c_void,
                    ) -> i32;
                    let find_all: FnFindAll = root.vtable_slot(6);
                    let mut arr_raw: *mut c_void = std::ptr::null_mut();
                    if find_all(
                        root.as_ptr(),
                        TREE_SCOPE_DESCENDANTS,
                        cond.as_ptr(),
                        &mut arr_raw,
                    ) >= 0
                        && !arr_raw.is_null()
                    {
                        let arr = ComPtr(arr_raw);
                        type FnGetLength = unsafe extern "system" fn(*mut c_void, *mut i32) -> i32;
                        type FnGetElement =
                            unsafe extern "system" fn(*mut c_void, i32, *mut *mut c_void) -> i32;
                        let get_len: FnGetLength = arr.vtable_slot(3);
                        let get_elem: FnGetElement = arr.vtable_slot(4);

                        let mut count = 0i32;
                        if get_len(arr.as_ptr(), &mut count) >= 0 && count > 0 {
                            let count = count.min(64);
                            for i in 0..count {
                                let mut el_raw: *mut c_void = std::ptr::null_mut();
                                if get_elem(arr.as_ptr(), i, &mut el_raw) < 0 || el_raw.is_null() {
                                    continue;
                                }
                                let el = ComPtr(el_raw);
                                let (ct, name, auto_id, rect) = read_uia_element_info(&el);
                                if ct == UIA_MENU_ITEM_CONTROL_TYPE_ID {
                                    merge_union_rect(&mut res.union_rect, rect);
                                    res.items.push((name, auto_id));
                                } else if (ct == UIA_TEXT_CONTROL_TYPE_ID
                                    || ct == UIA_BUTTON_CONTROL_TYPE_ID
                                    || ct == UIA_LIST_ITEM_CONTROL_TYPE_ID)
                                    && !name.trim().is_empty()
                                {
                                    merge_union_rect(&mut fallback_rect, rect);
                                    fallback_items.push((name, auto_id));
                                }
                            }
                        }
                    }
                }
            }

            if res.items.is_empty() && !fallback_items.is_empty() {
                res.items = fallback_items;
                res.union_rect = fallback_rect;
            }

            // Fallback: IUIAutomation::ElementFromPoint [slot 7] for disconnected WinUI 3 XAML trees
            if res.items.is_empty() {
                if let Some(frame_rc) = get_extended_frame_rect(hwnd) {
                    let h = frame_rc.height();
                    let w = frame_rc.width();
                    if w >= 40 && h >= 20 {
                        type FnElementFromPoint =
                            unsafe extern "system" fn(*mut c_void, POINT, *mut *mut c_void) -> i32;
                        let elem_from_pt: FnElementFromPoint = uia.vtable_slot(7);
                        let cx = frame_rc.left + w / 2;
                        let mut seen = HashSet::new();
                        for pct in [20, 40, 60, 80] {
                            let pt = POINT {
                                x: cx,
                                y: frame_rc.top + (h * pct) / 100,
                            };
                            let mut el_raw: *mut c_void = std::ptr::null_mut();
                            if elem_from_pt(uia.as_ptr(), pt, &mut el_raw) >= 0 && !el_raw.is_null()
                            {
                                let el = ComPtr(el_raw);
                                let (_ct, name, auto_id, rect) = read_uia_element_info(&el);
                                let trimmed = name.trim();
                                if !trimmed.is_empty() && seen.insert(normalize_match_text(trimmed))
                                {
                                    merge_union_rect(&mut res.union_rect, rect);
                                    res.items.push((name, auto_id));
                                }
                            }
                        }
                    }
                }
            }
        }
        res
    }

    // ------------------------------------------------------------------------
    // Native menu dismissal & unified 3-item Fluent menu presentation
    // ------------------------------------------------------------------------
    fn dismiss_native_popup(target: HWND) {
        unsafe {
            let inputs = [
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_ESCAPE,
                            wScan: 0,
                            dwFlags: 0,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
                INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: VK_ESCAPE,
                            wScan: 0,
                            dwFlags: KEYEVENTF_KEYUP,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                },
            ];
            let _ = SendInput(
                inputs.len() as u32,
                inputs.as_ptr(),
                std::mem::size_of::<INPUT>() as i32,
            );
            if !target.is_null() && IsWindow(target) != 0 {
                let _ = PostMessageW(target, WM_CLOSE, 0, 0);
            }
        }
    }

    fn hide_unified_menu(st: &mut HelperState) {
        st.menu_visible = false;
        st.pending_popup = std::ptr::null_mut();
        st.retry_count = 0;
        st.hovered_row = None;
        st.pressed_row = None;
        st.tracking_mouse = false;
        unsafe {
            if !st.ctrl_hwnd.is_null() {
                let _ = KillTimer(st.ctrl_hwnd, TIMER_RETRY_PROBE);
                let _ = KillTimer(st.ctrl_hwnd, TIMER_POST_RCLICK);
            }
            if !st.popup_hwnd.is_null() && IsWindowVisible(st.popup_hwnd) != 0 {
                let _ = ShowWindow(st.popup_hwnd, SW_HIDE);
            }
        }
    }

    fn show_unified_menu(
        st: &mut HelperState,
        target: HWND,
        items: &[(String, String)],
        union_rect: Option<MenuRect>,
    ) {
        if let Some(prev) = st.last_replaced_at {
            if prev.elapsed() < Duration::from_millis(350) {
                return;
            }
        }
        let dpi_scale = get_dpi_scale_for_hwnd(target);
        let menu_rc = if let Some(u) = union_rect {
            let pad = (4.0 * dpi_scale).round() as i32;
            MenuRect {
                left: u.left - pad,
                top: u.top - pad,
                right: u.right + pad,
                bottom: u.bottom + pad,
            }
        } else if let Some(rc) = get_extended_frame_rect(target) {
            rc
        } else {
            return;
        };

        let (tm_label, set_label) = extract_localized_menu_labels(items);
        let mon_rc = get_monitor_rect_for_rect(menu_rc);
        let pop_rc = compute_unified_menu_rect(menu_rc, mon_rc, dpi_scale);
        let light = is_system_light_theme();

        dismiss_native_popup(target);

        st.label_taskmgr = tm_label;
        st.label_settings = set_label;
        st.light_theme = light;
        st.dpi_scale = dpi_scale;
        st.hovered_row = None;
        st.pressed_row = None;
        st.menu_visible = true;
        st.pending_popup = std::ptr::null_mut();
        st.retry_count = 0;
        st.rclick_ticks = 0;
        st.last_replaced_at = Some(Instant::now());

        unsafe {
            let _ = KillTimer(st.ctrl_hwnd, TIMER_RETRY_PROBE);
            let _ = KillTimer(st.ctrl_hwnd, TIMER_POST_RCLICK);
            let _ = SetLayeredWindowAttributes(st.popup_hwnd, 0, 244, LWA_ALPHA);
            apply_dwm_popup_style(st.popup_hwnd, light);
            let _ = SetWindowPos(
                st.popup_hwnd,
                HWND_TOPMOST,
                pop_rc.left,
                pop_rc.top,
                pop_rc.width(),
                pop_rc.height(),
                SWP_SHOWWINDOW,
            );
            let _ = BringWindowToTop(st.popup_hwnd);
            let _ = SetForegroundWindow(st.popup_hwnd);
            let _ = InvalidateRect(st.popup_hwnd, std::ptr::null(), 0);
        }
    }

    fn activate_menu_row(row: usize) {
        HELPER_STATE.with(|cell| {
            if let Ok(mut st) = cell.try_borrow_mut() {
                hide_unified_menu(&mut st);
            }
        });
        match row {
            0 => {
                let _ = Command::new("taskmgr.exe").spawn();
            }
            1 => {
                if !signal_existing_babbs_to_show() {
                    if let Ok(exe) = std::env::current_exe() {
                        let _ = Command::new(exe).spawn();
                    }
                }
            }
            2 => {
                let _ = Command::new("explorer.exe")
                    .arg("ms-settings:taskbar")
                    .spawn();
            }
            _ => {}
        }
    }

    fn schedule_retry(st: &mut HelperState, target: HWND, is_retry: bool) {
        if !is_retry {
            st.pending_popup = target;
            st.retry_count = 1;
            unsafe {
                let _ = SetTimer(st.ctrl_hwnd, TIMER_RETRY_PROBE, 30, None);
            }
        } else if st.pending_popup == target && st.retry_count < 6 {
            st.retry_count += 1;
            unsafe {
                let _ = SetTimer(st.ctrl_hwnd, TIMER_RETRY_PROBE, 30, None);
            }
        } else if st.pending_popup == target {
            st.pending_popup = std::ptr::null_mut();
            st.retry_count = 0;
            unsafe {
                let _ = KillTimer(st.ctrl_hwnd, TIMER_RETRY_PROBE);
            }
        }
    }

    fn inspect_candidate_popup(target: HWND, is_retry: bool) {
        if target.is_null()
            || unsafe { IsWindow(target) } == 0
            || unsafe { IsWindowVisible(target) } == 0
            || is_window_cloaked(target)
        {
            return;
        }
        HELPER_STATE.with(|cell| {
            let Ok(mut st) = cell.try_borrow_mut() else {
                return;
            };
            if target == st.popup_hwnd || st.menu_visible {
                return;
            }
            if !is_shell_window(target, &mut st.pid_shell_cache) {
                return;
            }
            match get_extended_frame_rect(target) {
                Some(rc) if rc.width() >= 40 && rc.height() >= 20 => {}
                _ => {
                    schedule_retry(&mut st, target, is_retry);
                    return;
                }
            }
            if !is_near_any_taskbar(target) {
                return;
            }
            if st.uia.is_none() {
                st.uia = create_uia_instance();
            }
            let Some(ref uia) = st.uia else {
                return;
            };
            let probe = probe_popup_menu_items(uia, target);
            if probe.items.is_empty() {
                schedule_retry(&mut st, target, is_retry);
                return;
            }
            unsafe {
                let _ = KillTimer(st.ctrl_hwnd, TIMER_RETRY_PROBE);
            }
            if is_taskbar_context_menu_items(&probe.items) {
                show_unified_menu(&mut st, target, &probe.items, probe.union_rect);
            }
        });
    }

    unsafe extern "system" fn win_event_proc(
        _hook: HWINEVENTHOOK,
        event: u32,
        hwnd: HWND,
        id_object: i32,
        _id_child: i32,
        _thread: u32,
        _time: u32,
    ) {
        if hwnd.is_null() || (id_object != OBJID_WINDOW && id_object != OBJID_CLIENT) {
            return;
        }
        let root = {
            let anc = GetAncestor(hwnd, GA_ROOT);
            if anc.is_null() {
                hwnd
            } else {
                anc
            }
        };
        HELPER_STATE.with(|cell| {
            let Ok(st) = cell.try_borrow() else {
                return;
            };
            if st.ctrl_hwnd.is_null() || root == st.popup_hwnd || st.menu_visible {
                return;
            }
            if event == EVENT_OBJECT_SHOW
                || event == EVENT_SYSTEM_MENUPOPUPSTART
                || event == EVENT_OBJECT_LOCATIONCHANGE
            {
                let cls = get_window_class_name(root);
                if is_candidate_popup_class(&cls) {
                    let _ = PostMessageW(st.ctrl_hwnd, WM_APP_INSPECT_POPUP, root as usize, 0);
                }
            }
        });
    }

    unsafe extern "system" fn low_level_mouse_proc(
        ncode: i32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        if ncode >= 0 && lparam != 0 {
            let msg = wparam as u32;
            let info = &*(lparam as *const MSLLHOOKSTRUCT);
            HELPER_STATE.with(|cell| {
                if let Ok(st) = cell.try_borrow() {
                    if st.ctrl_hwnd.is_null() {
                        return;
                    }
                    if (msg == WM_LBUTTONDOWN || msg == WM_RBUTTONDOWN) && st.menu_visible {
                        let mut rc = RECT {
                            left: 0,
                            top: 0,
                            right: 0,
                            bottom: 0,
                        };
                        if GetWindowRect(st.popup_hwnd, &mut rc) != 0
                            && (info.pt.x < rc.left
                                || info.pt.x >= rc.right
                                || info.pt.y < rc.top
                                || info.pt.y >= rc.bottom)
                        {
                            let _ = PostMessageW(st.ctrl_hwnd, WM_APP_HIDE_POPUP, 0, 0);
                        }
                    } else if msg == WM_RBUTTONUP {
                        let _ = PostMessageW(
                            st.ctrl_hwnd,
                            WM_APP_TASKBAR_RCLICK,
                            info.pt.x as usize,
                            info.pt.y as isize,
                        );
                    }
                }
            });
        }
        CallNextHookEx(std::ptr::null_mut(), ncode, wparam, lparam)
    }

    // ------------------------------------------------------------------------
    // Hidden Control Window Proc
    // ------------------------------------------------------------------------
    unsafe extern "system" fn ctrl_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_APP_INSPECT_POPUP => {
                let target = wparam as HWND;
                inspect_candidate_popup(target, false);
                0
            }
            WM_APP_HIDE_POPUP => {
                HELPER_STATE.with(|cell| {
                    if let Ok(mut st) = cell.try_borrow_mut() {
                        hide_unified_menu(&mut st);
                    }
                });
                0
            }
            WM_APP_TASKBAR_RCLICK => {
                let x = wparam as i32;
                let y = lparam as i32;
                if let Some(tb_rc) = find_taskbar_rect_at_point(x, y) {
                    HELPER_STATE.with(|cell| {
                        if let Ok(mut st) = cell.try_borrow_mut() {
                            st.rclick_pt = Some((x, y));
                            st.rclick_taskbar_rc = Some(tb_rc);
                            st.rclick_ticks = 0;
                            let _ = SetTimer(st.ctrl_hwnd, TIMER_POST_RCLICK, 30, None);
                        }
                    });
                }
                0
            }
            WM_TIMER => {
                match wparam {
                    TIMER_RETRY_PROBE => {
                        let pending = HELPER_STATE.with(|cell| {
                            cell.try_borrow()
                                .map(|st| st.pending_popup)
                                .unwrap_or(std::ptr::null_mut())
                        });
                        if !pending.is_null() {
                            inspect_candidate_popup(pending, true);
                        }
                    }
                    TIMER_POST_RCLICK => {
                        let (done, candidates) = HELPER_STATE.with(|cell| {
                            let Ok(mut st) = cell.try_borrow_mut() else {
                                return (true, Vec::new());
                            };
                            if st.menu_visible || st.rclick_ticks >= 10 {
                                st.rclick_ticks = 0;
                                let _ = KillTimer(st.ctrl_hwnd, TIMER_POST_RCLICK);
                                return (true, Vec::new());
                            }
                            st.rclick_ticks += 1;
                            let own = st.popup_hwnd;
                            let mut seen = HashSet::new();
                            let mut combined = Vec::new();
                            if let (Some((rx, _ry)), Some(tb_rc)) =
                                (st.rclick_pt, st.rclick_taskbar_rc)
                            {
                                for h in probe_popups_near_rclick(rx, tb_rc, own) {
                                    if seen.insert(h as usize) {
                                        combined.push(h);
                                    }
                                }
                            }
                            for h in enumerate_taskbar_popup_candidates(own, &mut st.pid_shell_cache)
                            {
                                if seen.insert(h as usize) {
                                    combined.push(h);
                                }
                            }
                            (false, combined)
                        });
                        if !done {
                            for cand in candidates {
                                inspect_candidate_popup(cand, false);
                                let shown = HELPER_STATE.with(|cell| {
                                    cell.try_borrow().map(|st| st.menu_visible).unwrap_or(false)
                                });
                                if shown {
                                    break;
                                }
                            }
                        }
                    }
                    _ => {}
                }
                0
            }
            WM_DESTROY => {
                HELPER_STATE.with(|cell| {
                    let Ok(mut st) = cell.try_borrow_mut() else {
                        return;
                    };
                    hide_unified_menu(&mut st);
                    let _ = KillTimer(hwnd, TIMER_POST_RCLICK);
                    if !st.hook_menu.is_null() {
                        let _ = UnhookWinEvent(st.hook_menu);
                        st.hook_menu = std::ptr::null_mut();
                    }
                    if !st.hook_obj.is_null() {
                        let _ = UnhookWinEvent(st.hook_obj);
                        st.hook_obj = std::ptr::null_mut();
                    }
                    if !st.hook_mouse.is_null() {
                        let _ = UnhookWindowsHookEx(st.hook_mouse);
                        st.hook_mouse = std::ptr::null_mut();
                    }
                    st.uia = None;
                });
                PostQuitMessage(0);
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    // ------------------------------------------------------------------------
    // Unified 3-Item Windows 11 Fluent Menu Window Proc
    // ------------------------------------------------------------------------
    unsafe fn create_ui_font(name: &str, height: i32) -> *mut c_void {
        let wide = to_wide(name);
        CreateFontW(
            height,
            0,
            0,
            0,
            FW_NORMAL as i32,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            OUT_DEFAULT_PRECIS as u32,
            CLIP_DEFAULT_PRECIS as u32,
            CLEARTYPE_QUALITY as u32,
            (DEFAULT_PITCH | FF_DONTCARE) as u32,
            wide.as_ptr(),
        )
    }

    unsafe fn paint_unified_menu(hwnd: HWND) {
        let mut ps: PAINTSTRUCT = std::mem::zeroed();
        let hdc = BeginPaint(hwnd, &mut ps);
        if hdc.is_null() {
            return;
        }
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        let _ = GetClientRect(hwnd, &mut rc);
        let w = (rc.right - rc.left).max(1);
        let h = (rc.bottom - rc.top).max(1);

        let (light, hovered, pressed, scale, label_tm, label_set) = HELPER_STATE.with(|cell| {
            cell.try_borrow()
                .map(|st| {
                    (
                        st.light_theme,
                        st.hovered_row,
                        st.pressed_row,
                        st.dpi_scale,
                        st.label_taskmgr.clone(),
                        st.label_settings.clone(),
                    )
                })
                .unwrap_or((
                    false,
                    None,
                    None,
                    1.0,
                    "Görev Yöneticisi".to_string(),
                    "Görev çubuğu ayarları".to_string(),
                ))
        });

        // Double-buffered GDI drawing matching Windows 11 Fluent acrylic menu
        let mem_dc = CreateCompatibleDC(hdc);
        let mem_bmp = CreateCompatibleBitmap(hdc, w, h);
        let old_bmp = SelectObject(mem_dc, mem_bmp);

        let bg_col = if light {
            rgb(0xF9, 0xF9, 0xF9)
        } else {
            rgb(0x26, 0x23, 0x26)
        };
        let bg_brush = CreateSolidBrush(bg_col);
        FillRect(mem_dc, &rc, bg_brush);
        DeleteObject(bg_brush);

        let (rows, sep_y) = unified_menu_row_rects(w, h, scale);
        let text_col = if light {
            rgb(0x1A, 0x1A, 0x1A)
        } else {
            rgb(0xFF, 0xFF, 0xFF)
        };

        let text_font = create_ui_font("Segoe UI Variable Text", -((14.0 * scale).round() as i32));
        let mut glyph_font = create_ui_font("Segoe Fluent Icons", -((16.0 * scale).round() as i32));
        if glyph_font.is_null() {
            glyph_font = create_ui_font("Segoe MDL2 Assets", -((16.0 * scale).round() as i32));
        }

        SetBkMode(mem_dc, TRANSPARENT as i32);
        SetTextColor(mem_dc, text_col);

        let icon_px = (16.0 * scale).round() as i32;
        let icon_x = (14.0 * scale).round() as i32;
        let text_left = icon_x + icon_px + (12.0 * scale).round() as i32;
        let text_right = w - (14.0 * scale).round() as i32;
        let hinst = GetModuleHandleW(std::ptr::null());

        for (i, row_rc) in rows.iter().enumerate() {
            if hovered == Some(i) {
                let is_pressed = pressed == Some(i);
                let pill_col = if light {
                    if is_pressed {
                        rgb(0xE4, 0xE4, 0xE4)
                    } else {
                        rgb(0xEF, 0xEF, 0xEF)
                    }
                } else if is_pressed {
                    rgb(0x31, 0x2E, 0x31)
                } else {
                    rgb(0x3A, 0x37, 0x3A)
                };
                let rad = (8.0 * scale).round() as i32;
                let pill_brush = CreateSolidBrush(pill_col);
                let pill_pen = CreatePen(PS_SOLID, 1, pill_col);
                let old_brush = SelectObject(mem_dc, pill_brush);
                let old_pen = SelectObject(mem_dc, pill_pen);
                RoundRect(
                    mem_dc,
                    row_rc.left,
                    row_rc.top,
                    row_rc.right,
                    row_rc.bottom,
                    rad,
                    rad,
                );
                SelectObject(mem_dc, old_brush);
                SelectObject(mem_dc, old_pen);
                DeleteObject(pill_brush);
                DeleteObject(pill_pen);
            }

            match i {
                0 => {
                    // Task Manager glyph (\uE9D9)
                    let old_f = if !glyph_font.is_null() {
                        SelectObject(mem_dc, glyph_font)
                    } else {
                        std::ptr::null_mut()
                    };
                    let mut grc = RECT {
                        left: icon_x,
                        top: row_rc.top,
                        right: icon_x + icon_px,
                        bottom: row_rc.bottom,
                    };
                    let glyph = to_wide("\u{E9D9}");
                    DrawTextW(
                        mem_dc,
                        glyph.as_ptr(),
                        -1,
                        &mut grc,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                    if !old_f.is_null() {
                        SelectObject(mem_dc, old_f);
                    }
                }
                1 => {
                    // Embedded babbs icon (LR_SHARED — must NOT call DestroyIcon)
                    let hicon = LoadImageW(
                        hinst,
                        1usize as *const u16,
                        IMAGE_ICON,
                        icon_px,
                        icon_px,
                        LR_SHARED,
                    );
                    if !hicon.is_null() {
                        let icon_y = row_rc.top + (row_rc.height() - icon_px) / 2;
                        let _ = DrawIconEx(
                            mem_dc,
                            icon_x,
                            icon_y,
                            hicon,
                            icon_px,
                            icon_px,
                            0,
                            std::ptr::null_mut(),
                            DI_NORMAL,
                        );
                    }
                }
                2 => {
                    // Taskbar settings gear glyph (\uE713)
                    let old_f = if !glyph_font.is_null() {
                        SelectObject(mem_dc, glyph_font)
                    } else {
                        std::ptr::null_mut()
                    };
                    let mut grc = RECT {
                        left: icon_x,
                        top: row_rc.top,
                        right: icon_x + icon_px,
                        bottom: row_rc.bottom,
                    };
                    let glyph = to_wide("\u{E713}");
                    DrawTextW(
                        mem_dc,
                        glyph.as_ptr(),
                        -1,
                        &mut grc,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                    if !old_f.is_null() {
                        SelectObject(mem_dc, old_f);
                    }
                }
                _ => {}
            }

            let old_f = if !text_font.is_null() {
                SelectObject(mem_dc, text_font)
            } else {
                std::ptr::null_mut()
            };
            let label = match i {
                0 => label_tm.as_str(),
                1 => "babbs",
                _ => label_set.as_str(),
            };
            let label_w = to_wide(label);
            let mut trc = RECT {
                left: text_left,
                top: row_rc.top,
                right: text_right,
                bottom: row_rc.bottom,
            };
            DrawTextW(
                mem_dc,
                label_w.as_ptr(),
                -1,
                &mut trc,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE,
            );
            if !old_f.is_null() {
                SelectObject(mem_dc, old_f);
            }
        }

        // Subtle 1px divider between babbs and Taskbar settings
        let sep_col = if light {
            rgb(0xE4, 0xE4, 0xE4)
        } else {
            rgb(0x3F, 0x3B, 0x3F)
        };
        let sep_rc = RECT {
            left: rows[0].left,
            top: sep_y,
            right: rows[0].right,
            bottom: sep_y + 1,
        };
        let sep_brush = CreateSolidBrush(sep_col);
        FillRect(mem_dc, &sep_rc, sep_brush);
        DeleteObject(sep_brush);

        if !text_font.is_null() {
            DeleteObject(text_font);
        }
        if !glyph_font.is_null() {
            DeleteObject(glyph_font);
        }

        let _ = BitBlt(hdc, 0, 0, w, h, mem_dc, 0, 0, SRCCOPY);
        SelectObject(mem_dc, old_bmp);
        DeleteObject(mem_bmp);
        DeleteDC(mem_dc);
        let _ = EndPaint(hwnd, &ps);
    }

    unsafe fn hit_test_row(hwnd: HWND, lparam: LPARAM) -> Option<usize> {
        let x = (lparam & 0xFFFF) as i16 as i32;
        let y = ((lparam >> 16) & 0xFFFF) as i16 as i32;
        let mut rc = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetClientRect(hwnd, &mut rc) == 0 {
            return None;
        }
        let scale = HELPER_STATE.with(|cell| {
            cell.try_borrow().map(|st| st.dpi_scale).unwrap_or(1.0)
        });
        let (rows, _) = unified_menu_row_rects(rc.right - rc.left, rc.bottom - rc.top, scale);
        rows.iter().position(|r| r.contains(x, y))
    }

    unsafe extern "system" fn popup_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_ERASEBKGND => 1,
            WM_PAINT => {
                paint_unified_menu(hwnd);
                0
            }
            WM_MOUSEMOVE => {
                let hit = hit_test_row(hwnd, lparam);
                let mut need_invalidate = false;
                let mut need_track = false;
                HELPER_STATE.with(|cell| {
                    if let Ok(mut st) = cell.try_borrow_mut() {
                        if st.hovered_row != hit {
                            st.hovered_row = hit;
                            need_invalidate = true;
                        }
                        if !st.tracking_mouse {
                            st.tracking_mouse = true;
                            need_track = true;
                        }
                    }
                });
                if need_track {
                    let mut tme = TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                        dwFlags: TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = TrackMouseEvent(&mut tme);
                }
                if need_invalidate {
                    let _ = InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                0
            }
            WM_MOUSELEAVE => {
                HELPER_STATE.with(|cell| {
                    if let Ok(mut st) = cell.try_borrow_mut() {
                        st.hovered_row = None;
                        st.pressed_row = None;
                        st.tracking_mouse = false;
                    }
                });
                let _ = InvalidateRect(hwnd, std::ptr::null(), 0);
                0
            }
            WM_LBUTTONDOWN => {
                let hit = hit_test_row(hwnd, lparam);
                HELPER_STATE.with(|cell| {
                    if let Ok(mut st) = cell.try_borrow_mut() {
                        st.hovered_row = hit;
                        st.pressed_row = hit;
                    }
                });
                let _ = InvalidateRect(hwnd, std::ptr::null(), 0);
                0
            }
            WM_LBUTTONUP => {
                if let Some(row) = hit_test_row(hwnd, lparam) {
                    activate_menu_row(row);
                } else {
                    HELPER_STATE.with(|cell| {
                        if let Ok(mut st) = cell.try_borrow_mut() {
                            st.pressed_row = None;
                        }
                    });
                    let _ = InvalidateRect(hwnd, std::ptr::null(), 0);
                }
                0
            }
            WM_ACTIVATE => {
                if (wparam & 0xFFFF) as u32 == WA_INACTIVE {
                    HELPER_STATE.with(|cell| {
                        if let Ok(mut st) = cell.try_borrow_mut() {
                            if st.menu_visible {
                                hide_unified_menu(&mut st);
                            }
                        }
                    });
                }
                0
            }
            WM_KEYDOWN => {
                match wparam as u16 {
                    VK_ESCAPE => {
                        HELPER_STATE.with(|cell| {
                            if let Ok(mut st) = cell.try_borrow_mut() {
                                hide_unified_menu(&mut st);
                            }
                        });
                    }
                    VK_DOWN => {
                        HELPER_STATE.with(|cell| {
                            if let Ok(mut st) = cell.try_borrow_mut() {
                                st.hovered_row = Some(match st.hovered_row {
                                    Some(i) => (i + 1) % 3,
                                    None => 0,
                                });
                            }
                        });
                        let _ = InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                    VK_UP => {
                        HELPER_STATE.with(|cell| {
                            if let Ok(mut st) = cell.try_borrow_mut() {
                                st.hovered_row = Some(match st.hovered_row {
                                    Some(0) | None => 2,
                                    Some(i) => i - 1,
                                });
                            }
                        });
                        let _ = InvalidateRect(hwnd, std::ptr::null(), 0);
                    }
                    VK_RETURN => {
                        let row = HELPER_STATE.with(|cell| {
                            cell.try_borrow()
                                .ok()
                                .and_then(|st| st.hovered_row)
                                .unwrap_or(1)
                        });
                        activate_menu_row(row);
                    }
                    _ => {}
                }
                0
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub fn run_taskbar_menu_helper() {
        enable_per_monitor_dpi_awareness();

        // Single-instance guard for helper
        let mutex_name = to_wide(HELPER_MUTEX_NAME);
        let h_mutex = unsafe { CreateMutexW(std::ptr::null(), 1, mutex_name.as_ptr()) };
        if h_mutex.is_null() {
            return;
        }
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            unsafe {
                let _ = CloseHandle(h_mutex);
            }
            return;
        }

        unsafe {
            let _ = CoInitializeEx(std::ptr::null(), COINIT_APARTMENTTHREADED as u32);

            let hinst = GetModuleHandleW(std::ptr::null());
            let ctrl_cls = to_wide(CTRL_CLASS_NAME);
            let ctrl_title = to_wide(CTRL_TITLE_NAME);
            let pop_cls = to_wide(POPUP_CLASS_NAME);

            let wc_ctrl = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(ctrl_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: std::ptr::null_mut(),
                hCursor: std::ptr::null_mut(),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: ctrl_cls.as_ptr(),
            };
            let _ = RegisterClassW(&wc_ctrl);

            let wc_pop = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(popup_wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: hinst,
                hIcon: std::ptr::null_mut(),
                hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                hbrBackground: std::ptr::null_mut(),
                lpszMenuName: std::ptr::null(),
                lpszClassName: pop_cls.as_ptr(),
            };
            let _ = RegisterClassW(&wc_pop);

            let ctrl_hwnd = CreateWindowExW(
                0,
                ctrl_cls.as_ptr(),
                ctrl_title.as_ptr(),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinst,
                std::ptr::null(),
            );
            let popup_hwnd = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_LAYERED,
                pop_cls.as_ptr(),
                to_wide("babbs Menu").as_ptr(),
                WS_POPUP,
                0,
                0,
                224,
                129,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                hinst,
                std::ptr::null(),
            );

            if ctrl_hwnd.is_null() || popup_hwnd.is_null() {
                CoUninitialize();
                let _ = CloseHandle(h_mutex);
                return;
            }

            let hook_menu = SetWinEventHook(
                EVENT_SYSTEM_MENUPOPUPSTART,
                EVENT_SYSTEM_MENUPOPUPSTART,
                std::ptr::null_mut(),
                Some(win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
            let hook_obj = SetWinEventHook(
                EVENT_OBJECT_SHOW,
                EVENT_OBJECT_LOCATIONCHANGE,
                std::ptr::null_mut(),
                Some(win_event_proc),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
            let hook_mouse = SetWindowsHookExW(
                WH_MOUSE_LL,
                Some(low_level_mouse_proc),
                std::ptr::null_mut(),
                0,
            );

            HELPER_STATE.with(|cell| {
                if let Ok(mut st) = cell.try_borrow_mut() {
                    st.ctrl_hwnd = ctrl_hwnd;
                    st.popup_hwnd = popup_hwnd;
                    st.hook_menu = hook_menu;
                    st.hook_obj = hook_obj;
                    st.hook_mouse = hook_mouse;
                }
            });

            let mut msg = MSG {
                hwnd: std::ptr::null_mut(),
                message: 0,
                wParam: 0,
                lParam: 0,
                time: 0,
                pt: POINT { x: 0, y: 0 },
            };
            while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
                let _ = TranslateMessage(&msg);
                let _ = DispatchMessageW(&msg);
            }

            CoUninitialize();
            let _ = CloseHandle(h_mutex);
        }
    }
}

#[cfg(windows)]
pub use win::{
    close_activate_event, create_activate_event, is_taskbar_menu_helper_running,
    poll_activate_event, run_taskbar_menu_helper, signal_existing_babbs_to_show,
    start_taskbar_menu_helper_for_exe, stop_taskbar_menu_helper,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_taskbar_menus_accurately() {
        // Turkish Win11
        assert!(is_taskbar_context_menu_items(&[
            ("Görev Yöneticisi".into(), "TaskManager".into()),
            ("Görev çubuğu ayarları".into(), "TaskbarSettings".into()),
        ]));
        // English Win11
        assert!(is_taskbar_context_menu_items(&[
            ("Task Manager".into(), "".into()),
            ("Taskbar settings".into(), "".into()),
        ]));
        // Win10 classic (extra items alongside Task Manager & Taskbar settings)
        assert!(is_taskbar_context_menu_items(&[
            ("Araç çubukları".into(), "".into()),
            ("Görev Yöneticisi".into(), "".into()),
            ("Görev çubuğu ayarları".into(), "".into()),
        ]));
        // Reject WinX menu (contains Task Manager + Device Manager + Disk Management)
        assert!(!is_taskbar_context_menu_items(&[
            ("Aygıt Yöneticisi".into(), "".into()),
            ("Disk Yönetimi".into(), "".into()),
            ("Görev Yöneticisi".into(), "".into()),
            ("Görev çubuğu ayarları".into(), "".into()),
        ]));
        // Reject app Jump List (e.g. Chrome)
        assert!(!is_taskbar_context_menu_items(&[
            ("New window".into(), "".into()),
            ("New incognito window".into(), "".into()),
            ("Pin to taskbar".into(), "".into()),
        ]));
        // Reject empty
        assert!(!is_taskbar_context_menu_items(&[]));
        // Single-item Windows 11 24H2/26H2 taskbar menu (Turkish uppercase dotted I & normal)
        assert!(is_taskbar_context_menu_items(&[(
            "GÖREV YÖNETİCİSİ".into(),
            "".into()
        )]));
        assert!(is_taskbar_context_menu_items(&[(
            "Görev Yöneticisi".into(),
            "".into()
        )]));
        // Reject WinX even if only Task Manager + Device Manager present
        assert!(!is_taskbar_context_menu_items(&[
            ("Device Manager".into(), "".into()),
            ("Task Manager".into(), "".into()),
        ]));
    }

    #[test]
    fn identifies_candidate_popup_classes() {
        assert!(is_candidate_popup_class("Xaml_WindowedPopupClass"));
        assert!(is_candidate_popup_class(
            "Microsoft.UI.Content.PopupWindowSiteBridge"
        ));
        assert!(is_candidate_popup_class("PopupHost"));
        assert!(is_candidate_popup_class("#32768"));
        assert!(!is_candidate_popup_class("Shell_TrayWnd"));
        assert!(!is_candidate_popup_class("Shell_SecondaryTrayWnd"));
        assert!(!is_candidate_popup_class("CabinetWClass"));
        assert!(!is_candidate_popup_class("Progman"));
    }

    #[test]
    fn extracts_localized_labels_with_fallbacks() {
        let (tm, st) = extract_localized_menu_labels(&[
            ("Task Manager".into(), "".into()),
            ("Taskbar settings".into(), "".into()),
        ]);
        assert_eq!(tm, "Task Manager");
        assert_eq!(st, "Taskbar settings");

        let (tm_en, st_en) = extract_localized_menu_labels(&[("Task Manager".into(), "".into())]);
        assert_eq!(tm_en, "Task Manager");
        assert_eq!(st_en, "Taskbar settings");

        let (tm_tr, st_tr) = extract_localized_menu_labels(&[]);
        assert_eq!(tm_tr, "Görev Yöneticisi");
        assert_eq!(st_tr, "Görev çubuğu ayarları");
    }

    #[test]
    fn computes_unified_menu_rect_and_rows() {
        let mon = MenuRect {
            left: 0,
            top: 0,
            right: 1920,
            bottom: 1080,
        };
        let native_bottom = MenuRect {
            left: 1650,
            top: 940,
            right: 1860,
            bottom: 1028,
        };
        let r = compute_unified_menu_rect(native_bottom, mon, 1.0);
        assert_eq!(r.left, 1650);
        assert_eq!(r.width(), 224);
        assert_eq!(r.height(), 129); // 6*2 + 36*3 + 9
        assert_eq!(r.bottom, 1028);
        assert_eq!(r.top, 899);

        // Top taskbar: anchors to top edge
        let native_top = MenuRect {
            left: 500,
            top: 12,
            right: 740,
            bottom: 100,
        };
        let rt = compute_unified_menu_rect(native_top, mon, 1.0);
        assert_eq!(rt.top, 12);
        assert_eq!(rt.width(), 240);

        // Row rects & divider Y
        let (rows, sep_y) = unified_menu_row_rects(r.width(), r.height(), 1.0);
        assert_eq!(rows[0].top, 6);
        assert_eq!(rows[0].bottom, 42);
        assert_eq!(rows[1].top, 42);
        assert_eq!(rows[1].bottom, 78);
        assert!(sep_y >= rows[1].bottom && sep_y < rows[2].top);
        assert_eq!(rows[2].top, 87);
        assert_eq!(rows[2].bottom, 123);
    }
}
