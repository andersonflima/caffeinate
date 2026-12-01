//! Windows: lid switch notifications (message-only window registered for
//! `GUID_LIDSWITCH_STATE_CHANGE`), power source and execution state.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Once;
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Power::{
    CallNtPowerInformation, GetSystemPowerStatus, RegisterPowerSettingNotification,
    SystemExecutionState, POWERBROADCAST_SETTING, SYSTEM_POWER_STATUS,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
    TranslateMessage, DEVICE_NOTIFY_WINDOW_HANDLE, HWND_MESSAGE, MSG, PBT_POWERSETTINGCHANGE,
    WM_POWERBROADCAST, WNDCLASSW,
};

const GUID_LIDSWITCH_STATE_CHANGE: GUID = GUID::from_u128(0xba3e0f4d_b817_4094_a2d1_d56379e6a0f3);

const LID_UNKNOWN: u8 = 0;
const LID_OPEN: u8 = 1;
const LID_CLOSED: u8 = 2;

static LID: AtomicU8 = AtomicU8::new(LID_UNKNOWN);
static START: Once = Once::new();

/// Last lid state reported by Windows (Windows sends the current state right
/// after registration). Unknown (desktops) counts as open.
pub fn lid_closed() -> bool {
    LID.load(Ordering::Relaxed) == LID_CLOSED
}

/// Starts the listener thread once.
pub fn start_lid_listener() {
    START.call_once(|| {
        let spawned = std::thread::Builder::new()
            .name("caffeinate-lid".into())
            .spawn(run_listener);
        if let Err(e) = spawned {
            eprintln!("caffeinate: lid listener not started: {e}");
        }
    });
}

unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_POWERBROADCAST && wparam == PBT_POWERSETTINGCHANGE as usize && lparam != 0 {
        // SAFETY: for PBT_POWERSETTINGCHANGE, lparam points to a POWERBROADCAST_SETTING.
        let setting = unsafe { &*(lparam as *const POWERBROADCAST_SETTING) };
        if guid_eq(&setting.PowerSetting, &GUID_LIDSWITCH_STATE_CHANGE) && setting.DataLength >= 1 {
            let state = if setting.Data[0] == 0 {
                LID_CLOSED
            } else {
                LID_OPEN
            };
            LID.store(state, Ordering::Relaxed);
        }
        return 1;
    }
    // SAFETY: forwarding the unmodified message to the default procedure.
    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

fn guid_eq(a: &GUID, b: &GUID) -> bool {
    a.data1 == b.data1 && a.data2 == b.data2 && a.data3 == b.data3 && a.data4 == b.data4
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn run_listener() {
    let class_name = wide("CaffeinateLidListener");
    // SAFETY: standard Win32 message-only window setup; all pointers outlive
    // the calls (class_name lives for the whole thread).
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(window_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: class_name.as_ptr(),
        };
        if RegisterClassW(&class) == 0 {
            eprintln!("caffeinate: RegisterClassW failed");
            return;
        }
        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            class_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            eprintln!("caffeinate: CreateWindowExW failed");
            return;
        }
        if RegisterPowerSettingNotification(
            hwnd,
            &GUID_LIDSWITCH_STATE_CHANGE,
            DEVICE_NOTIFY_WINDOW_HANDLE,
        )
        .is_null()
        {
            eprintln!("caffeinate: RegisterPowerSettingNotification failed");
            return;
        }
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

/// `ACLineStatus`: 0 offline, 1 online, 255 unknown (counted as AC).
pub fn on_ac_power() -> bool {
    let mut status = SYSTEM_POWER_STATUS {
        ACLineStatus: 255,
        BatteryFlag: 0,
        BatteryLifePercent: 0,
        SystemStatusFlag: 0,
        BatteryLifeTime: 0,
        BatteryFullLifeTime: 0,
    };
    // SAFETY: `status` is a valid, writable SYSTEM_POWER_STATUS.
    let ok = unsafe { GetSystemPowerStatus(&mut status) } != 0;
    !ok || status.ACLineStatus != 0
}

/// System execution state flags (`ES_SYSTEM_REQUIRED` = 0x1,
/// `ES_DISPLAY_REQUIRED` = 0x2), as reported by `CallNtPowerInformation`.
pub fn execution_state() -> Option<u32> {
    let mut state: u32 = 0;
    // SAFETY: the output buffer is a valid u32 of the declared size.
    let status = unsafe {
        CallNtPowerInformation(
            SystemExecutionState,
            std::ptr::null(),
            0,
            (&mut state as *mut u32).cast(),
            std::mem::size_of::<u32>() as u32,
        )
    };
    (status == 0).then_some(state)
}
