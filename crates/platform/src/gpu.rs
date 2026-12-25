//! The graphics card, as the driver of NVIDIA tells it. Its library comes with the driver; without it there is nothing to say.
use std::ffi::{c_char, c_void};
use windows::core::*;
use windows::Win32::System::LibraryLoader::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Gpu {
    pub name: String,
    /// 0–1.
    pub load: f32,
    pub mem_used: u64,
    pub mem_total: u64,
    /// Degrees Celsius.
    pub heat: Option<u32>,
    pub watts: Option<f32>,
    /// 0–1. Most cards stop their fans when there is little to do.
    pub fan: Option<f32>,
}

type Device = *mut c_void;
#[repr(C)]
#[derive(Default)]
struct Use {
    gpu: u32,
    memory: u32,
}
#[repr(C)]
#[derive(Default)]
struct Room {
    total: u64,
    free: u64,
    used: u64,
}
type Number = unsafe extern "C" fn(Device, *mut u32) -> i32;

pub struct Card {
    device: Device,
    name: String,
    load: unsafe extern "C" fn(Device, *mut Use) -> i32,
    room: unsafe extern "C" fn(Device, *mut Room) -> i32,
    heat: Option<unsafe extern "C" fn(Device, i32, *mut u32) -> i32>,
    watts: Option<Number>,
    fan: Option<Number>,
}

impl Card {
    /// The first card. The library stays loaded for as long as the program runs.
    pub fn open() -> Option<Card> {
        unsafe {
            let lib = LoadLibraryExW(w!("nvml.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok()?;
            // Every type below is the one nvml.h gives the function of that name.
            macro_rules! find {
                ($name:literal) => {
                    GetProcAddress(lib, s!($name)).map(|f| std::mem::transmute(f))
                };
            }
            let init: unsafe extern "C" fn() -> i32 = find!("nvmlInit_v2")?;
            let first: unsafe extern "C" fn(u32, *mut Device) -> i32 = find!("nvmlDeviceGetHandleByIndex_v2")?;
            let called: unsafe extern "C" fn(Device, *mut c_char, u32) -> i32 = find!("nvmlDeviceGetName")?;
            let mut device: Device = std::ptr::null_mut();
            if init() != 0 || first(0, &mut device) != 0 {
                return None;
            }
            let mut b = [0u8; 96];
            let name = if called(device, b.as_mut_ptr() as _, b.len() as u32) == 0 { short(&b) } else { String::new() };
            Some(Card {
                device,
                name,
                load: find!("nvmlDeviceGetUtilizationRates")?,
                room: find!("nvmlDeviceGetMemoryInfo")?,
                heat: find!("nvmlDeviceGetTemperature"),
                watts: find!("nvmlDeviceGetPowerUsage"),
                fan: find!("nvmlDeviceGetFanSpeed"),
            })
        }
    }
    /// `None` when the driver has gone, for example while it is being updated.
    pub fn read(&self) -> Option<Gpu> {
        let (mut load, mut room, mut heat) = (Use::default(), Room::default(), 0);
        let number = |f: Option<Number>| {
            let mut n = 0;
            f.filter(|f| unsafe { f(self.device, &mut n) } == 0).map(|_| n)
        };
        unsafe {
            if (self.load)(self.device, &mut load) != 0 || (self.room)(self.device, &mut room) != 0 {
                return None;
            }
        }
        Some(Gpu {
            name: self.name.clone(),
            load: load.gpu.min(100) as f32 / 100.0,
            mem_used: room.used,
            mem_total: room.total,
            // 0 is the sensor on the chip.
            heat: self.heat.filter(|f| unsafe { f(self.device, 0, &mut heat) } == 0).map(|_| heat),
            watts: number(self.watts).map(|n| n as f32 / 1000.0),
            fan: number(self.fan).map(|n| n.min(100) as f32 / 100.0),
        })
    }
}

/// `NVIDIA GeForce RTX 5080` is long for a small panel.
fn short(b: &[u8]) -> String {
    let end = b.iter().position(|c| *c == 0).unwrap_or(b.len());
    String::from_utf8_lossy(&b[..end]).trim_start_matches("NVIDIA ").trim_start_matches("GeForce ").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn names_and_missing_cards() {
        assert_eq!(short(b"NVIDIA GeForce RTX 5080\0\0"), "RTX 5080");
        assert_eq!(short(b"Quadro"), "Quadro");
        // Whether there is one or not, asking does no harm.
        if let Some(g) = Card::open().and_then(|c| c.read()) {
            assert!(g.load <= 1.0 && g.mem_used <= g.mem_total);
        }
    }
}
