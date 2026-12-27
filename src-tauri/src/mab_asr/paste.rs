//! Native Windows clipboard paste helper (merges captured text into the active textbox,
//! e.g., Telegram, browser, Word, Notepad). Zero Python, zero external dependencies.

#[cfg(target_os = "windows")]
extern "system" {
    fn keybd_event(bVk: u8, bScan: u8, dwFlags: u32, dwExtraInfo: usize);
}

#[cfg(target_os = "windows")]
const VK_CONTROL: u8 = 0x11;
#[cfg(target_os = "windows")]
const VK_V: u8 = 0x56;
#[cfg(target_os = "windows")]
const KEYEVENTF_KEYUP: u32 = 0x0002;

/// Triggers Ctrl+V into whichever window currently has OS keyboard focus.
/// Call this after hiding/closing the popup and waiting ~180ms so the previous app regains focus.
pub fn send_ctrl_v_to_active_window() -> Result<(), String> {
    #[cfg(target_os = "windows")]
    {
        unsafe {
            keybd_event(VK_CONTROL, 0, 0, 0);
            keybd_event(VK_V, 0, 0, 0);
            keybd_event(VK_V, 0, KEYEVENTF_KEYUP, 0);
            keybd_event(VK_CONTROL, 0, KEYEVENTF_KEYUP, 0);
        }
        Ok(())
    }
    #[cfg(not(target_os = "windows"))]
    {
        Err("درج خودکار فقط روی ویندوز فعال است.".to_string())
    }
}
