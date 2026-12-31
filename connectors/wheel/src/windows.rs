//! « Raw Input » : Windows envoie les messages des volants à une fenêtre
//! invisible, quel que soit le programme au premier plan.

use crate::{bit, hat, Button, Held, Keys, KEYBOARD, KEYS};
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::{offset_of, size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::Ordering;
use std::sync::mpsc::Sender;
use windows_sys::core::w;
use windows_sys::Win32::Devices::HumanInterfaceDevice::{
    HidP_GetSpecificValueCaps, HidP_GetUsageValue, HidP_GetUsages, HidP_Input,
    HidP_MaxUsageListLength, HIDP_STATUS_SUCCESS, HIDP_VALUE_CAPS, HID_USAGE_GENERIC_GAMEPAD,
    HID_USAGE_GENERIC_HATSWITCH, HID_USAGE_GENERIC_JOYSTICK,
    HID_USAGE_GENERIC_MULTI_AXIS_CONTROLLER, HID_USAGE_PAGE_BUTTON, HID_USAGE_PAGE_GENERIC,
    PHIDP_PREPARSED_DATA,
};
use windows_sys::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    RegisterHotKey, UnregisterHotKey, MOD_NOREPEAT, VK_F13,
};
use windows_sys::Win32::UI::Input::{
    GetRawInputData, GetRawInputDeviceInfoW, RegisterRawInputDevices, HRAWINPUT, RAWHID,
    RAWINPUTDEVICE, RAWINPUTHEADER, RIDEV_DEVNOTIFY, RIDEV_INPUTSINK, RIDI_DEVICEINFO,
    RIDI_PREPARSEDDATA, RID_DEVICE_INFO, RID_INPUT, RIM_TYPEHID,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW, SetTimer,
    GIDC_REMOVAL, HWND_MESSAGE, MSG, WM_HOTKEY, WM_INPUT, WM_INPUT_DEVICE_CHANGE, WM_TIMER,
    WNDCLASSW,
};

/// Une réponse « erreur » des fonctions Raw Input.
const FAILED: u32 = u32::MAX;
/// Rythme auquel on regarde si les touches à écouter ont changé, en ms.
const KEYS_EVERY: u32 = 200;

struct Device {
    id: String,
    /// Description des messages du volant, à garder alignée pour Windows.
    layout: Vec<u64>,
    /// Bornes de la croix, s'il en a une.
    hat: Option<(i32, i32)>,
    held: Held,
}

struct Reader {
    send: Sender<Button>,
    /// `None` : ce matériel ne se laisse pas lire.
    devices: HashMap<isize, Option<Device>>,
    keys: Keys,
    /// Touches que Windows nous réserve en ce moment.
    reserved: u16,
}

thread_local! {
    static READER: RefCell<Option<Reader>> = const { RefCell::new(None) };
}

/// Écoute jusqu'à la fermeture de l'app.
pub fn listen(send: Sender<Button>, keys: Keys) {
    READER.set(Some(Reader {
        send,
        devices: HashMap::new(),
        keys,
        reserved: 0,
    }));
    if !open() {
        return;
    }
    // SAFETY: `message` est rempli par Windows avant d'être lu.
    unsafe {
        let mut message: MSG = zeroed();
        while GetMessageW(&mut message, null_mut(), 0, 0) > 0 {
            DispatchMessageW(&message);
        }
    }
}

/// Crée la fenêtre invisible et l'abonne aux volants.
fn open() -> bool {
    // SAFETY: la classe et la fenêtre vivent aussi longtemps que ce thread, qui
    // reçoit seul leurs messages.
    unsafe {
        let name = w!("StintLabVolant");
        let instance = GetModuleHandleW(null());
        let class = WNDCLASSW {
            lpfnWndProc: Some(receive),
            hInstance: instance,
            lpszClassName: name,
            ..zeroed()
        };
        RegisterClassW(&class);
        let window = CreateWindowExW(
            0,
            name,
            null(),
            0,
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            null_mut(),
            instance,
            null(),
        );
        if window.is_null() {
            return false;
        }
        SetTimer(window, 1, KEYS_EVERY, None);
        let wanted = [
            HID_USAGE_GENERIC_JOYSTICK,
            HID_USAGE_GENERIC_GAMEPAD,
            HID_USAGE_GENERIC_MULTI_AXIS_CONTROLLER,
        ]
        .map(|usage| RAWINPUTDEVICE {
            usUsagePage: HID_USAGE_PAGE_GENERIC,
            usUsage: usage,
            dwFlags: RIDEV_INPUTSINK | RIDEV_DEVNOTIFY,
            hwndTarget: window,
        });
        let size = size_of::<RAWINPUTDEVICE>() as u32;
        RegisterRawInputDevices(wanted.as_ptr(), wanted.len() as u32, size) != 0
    }
}

unsafe extern "system" fn receive(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    READER.with_borrow_mut(|reader| {
        let Some(reader) = reader else {
            return;
        };
        match message {
            WM_INPUT => reader.input(lparam as HRAWINPUT),
            WM_INPUT_DEVICE_CHANGE if wparam as u32 == GIDC_REMOVAL => {
                reader.devices.remove(&lparam);
            }
            WM_HOTKEY => {
                // Échoue seulement pendant la fermeture de l'app.
                let _ = reader.send.send(Button {
                    device: KEYBOARD.into(),
                    number: wparam as u16,
                });
            }
            WM_TIMER => reader.reserve(window),
            _ => {}
        }
    });
    // SAFETY: les arguments reçus de Windows, inchangés.
    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

impl Reader {
    /// Réserve les touches à écouter et rend les autres. Une touche déjà prise
    /// par un autre programme sera redemandée au prochain passage.
    fn reserve(&mut self, window: HWND) {
        let wanted = self.keys.load(Ordering::Relaxed);
        for key in KEYS {
            let (id, code) = (i32::from(key), u32::from(VK_F13 + key - KEYS.start()));
            match (wanted & bit(key) != 0, self.reserved & bit(key) != 0) {
                // SAFETY: `window` appartient à ce thread.
                (true, false) if unsafe { RegisterHotKey(window, id, MOD_NOREPEAT, code) } != 0 => {
                    self.reserved |= bit(key);
                }
                (false, true) => {
                    // SAFETY: réservée plus haut, avec le même numéro.
                    unsafe { UnregisterHotKey(window, id) };
                    self.reserved &= !bit(key);
                }
                _ => {}
            }
        }
    }

    fn input(&mut self, handle: HRAWINPUT) {
        let Some(raw) = data(handle) else {
            return;
        };
        let bytes = as_bytes(&raw);
        if bytes.len() < size_of::<RAWINPUTHEADER>() + offset_of!(RAWHID, bRawData) {
            return;
        }
        // SAFETY: `raw` est aligné et assez long pour l'en-tête.
        let header = unsafe { &*raw.as_ptr().cast::<RAWINPUTHEADER>() };
        if header.dwType != RIM_TYPEHID {
            return;
        }
        let key = header.hDevice as isize;
        let device = self
            .devices
            .entry(key)
            .or_insert_with(|| Device::open(header.hDevice));
        let Some(device) = device else {
            return;
        };
        let hid = &bytes[size_of::<RAWINPUTHEADER>()..];
        let number =
            |at: usize| u32::from_ne_bytes([hid[at], hid[at + 1], hid[at + 2], hid[at + 3]]);
        let size = number(offset_of!(RAWHID, dwSizeHid)) as usize;
        let count = number(offset_of!(RAWHID, dwCount)) as usize;
        if size == 0 {
            return;
        }
        let reports = hid[offset_of!(RAWHID, bRawData)..].chunks_exact(size);
        for report in reports.take(count) {
            for number in device.read(&mut report.to_vec()) {
                let device = device.id.clone();
                // Échoue seulement pendant la fermeture de l'app.
                let _ = self.send.send(Button { device, number });
            }
        }
    }
}

impl Device {
    fn open(handle: HANDLE) -> Option<Self> {
        let layout = info(handle, RIDI_PREPARSEDDATA)?;
        let mut about = RID_DEVICE_INFO {
            cbSize: size_of::<RID_DEVICE_INFO>() as u32,
            ..Default::default()
        };
        let mut size = about.cbSize;
        // SAFETY: `about` a la taille annoncée, et Windows remplit la partie
        // `hid` pour un volant.
        let hid = unsafe {
            let to = (&raw mut about).cast::<c_void>();
            match GetRawInputDeviceInfoW(handle, RIDI_DEVICEINFO, to, &mut size) {
                0 | FAILED => return None,
                _ => about.Anonymous.hid,
            }
        };
        let mut device = Device {
            id: format!("{:04x}:{:04x}", hid.dwVendorId, hid.dwProductId),
            layout,
            hat: None,
            held: Held::default(),
        };
        device.hat = device.hat_bounds();
        Some(device)
    }

    fn layout(&self) -> PHIDP_PREPARSED_DATA {
        self.layout.as_ptr() as PHIDP_PREPARSED_DATA
    }

    fn hat_bounds(&self) -> Option<(i32, i32)> {
        let mut caps = [HIDP_VALUE_CAPS::default(); 8];
        let mut count = caps.len() as u16;
        // SAFETY: `count` est la taille de `caps`, et `layout` vient de Windows.
        let found = unsafe {
            HidP_GetSpecificValueCaps(
                HidP_Input,
                HID_USAGE_PAGE_GENERIC,
                0,
                HID_USAGE_GENERIC_HATSWITCH,
                caps.as_mut_ptr(),
                &mut count,
                self.layout(),
            )
        };
        // Avec plusieurs croix, seule la première compte.
        (found == HIDP_STATUS_SUCCESS && count > 0)
            .then_some((caps[0].LogicalMin, caps[0].LogicalMax))
    }

    /// Les boutons qui viennent d'être enfoncés dans ce message.
    fn read(&mut self, report: &mut [u8]) -> Vec<u16> {
        let (layout, length) = (self.layout(), report.len() as u32);
        // SAFETY: les tailles données sont celles des tampons.
        let (pressed, hat_at) = unsafe {
            let most = HidP_MaxUsageListLength(HidP_Input, HID_USAGE_PAGE_BUTTON, layout);
            let mut pressed = vec![0_u16; most as usize];
            let mut count = most;
            let read = HidP_GetUsages(
                HidP_Input,
                HID_USAGE_PAGE_BUTTON,
                0,
                pressed.as_mut_ptr(),
                &mut count,
                layout,
                report.as_mut_ptr(),
                length,
            );
            let read = most > 0 && read == HIDP_STATUS_SUCCESS;
            pressed.truncate(if read { count as usize } else { 0 });

            let mut value = 0;
            let found = HidP_GetUsageValue(
                HidP_Input,
                HID_USAGE_PAGE_GENERIC,
                0,
                HID_USAGE_GENERIC_HATSWITCH,
                &mut value,
                layout,
                report.as_ptr(),
                length,
            );
            (pressed, (found == HIDP_STATUS_SUCCESS).then_some(value))
        };
        let mut now = pressed;
        if let (Some(value), Some((min, max))) = (hat_at, self.hat) {
            now.extend(hat(value as i32, min, max));
        }
        // Le premier octet est le numéro du message, 0 s'il n'y en a qu'un.
        self.held.fresh(report[0], now)
    }
}

/// Le message complet, aligné comme Windows le demande.
fn data(handle: HRAWINPUT) -> Option<Vec<u64>> {
    let header = size_of::<RAWINPUTHEADER>() as u32;
    let mut size = 0;
    // SAFETY: sans tampon, Windows ne rend que la taille ; ensuite, le tampon
    // fait au moins cette taille.
    unsafe {
        if GetRawInputData(handle, RID_INPUT, null_mut(), &mut size, header) != 0 {
            return None;
        }
        let mut raw = vec![0_u64; (size as usize).div_ceil(8)];
        let to = raw.as_mut_ptr().cast();
        match GetRawInputData(handle, RID_INPUT, to, &mut size, header) {
            0 | FAILED => None,
            _ => Some(raw),
        }
    }
}

fn info(device: HANDLE, what: u32) -> Option<Vec<u64>> {
    let mut size = 0;
    // SAFETY: comme pour `data`.
    unsafe {
        if GetRawInputDeviceInfoW(device, what, null_mut(), &mut size) != 0 || size == 0 {
            return None;
        }
        let mut out = vec![0_u64; (size as usize).div_ceil(8)];
        let to = out.as_mut_ptr().cast();
        match GetRawInputDeviceInfoW(device, what, to, &mut size) {
            0 | FAILED => None,
            _ => Some(out),
        }
    }
}

fn as_bytes(words: &[u64]) -> &[u8] {
    // SAFETY: tout octet d'un `u64` est un `u8` valide.
    unsafe { std::slice::from_raw_parts(words.as_ptr().cast(), size_of_val(words)) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn s_abonne_aux_volants() {
        assert!(super::open());
    }
}
