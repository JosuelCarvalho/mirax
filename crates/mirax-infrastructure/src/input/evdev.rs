//! Leitura passiva de `/dev/input/event*` (evdev), só Linux.
//!
//! Política de privacidade (ver README):
//! - só interessam 5 códigos: botão esquerdo do mouse e W, A, S, D;
//! - todo o resto é descartado na hora, sem guardar nem registrar;
//! - nenhum dispositivo é "agarrado" (`EVIOCGRAB`): o jogo continua
//!   recebendo tudo normalmente; a leitura é apenas uma segunda cópia;
//! - nada é escrito em disco nem enviado a lugar nenhum.
//!
//! Não exige root: depende de o usuário estar no grupo `input`.

use std::fs::{File, OpenOptions};
use std::io::{ErrorKind, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use mirax_application::{InputActivitySource, InputAvailability};
use mirax_domain::InputActivity;

const EV_KEY: u16 = 1;
const BTN_LEFT: u16 = 0x110;
const KEY_W: u16 = 17;
const KEY_A: u16 = 30;
const KEY_S: u16 = 31;
const KEY_D: u16 = 32;

/// `O_NONBLOCK` no Linux (valor igual em x86, ARM e RISC-V).
const O_NONBLOCK: i32 = 0o4000;

/// `struct input_event`: `timeval` (2 × `usize`) + tipo, código e valor.
const EVENT_SIZE: usize = 2 * std::mem::size_of::<usize>() + 8;

/// Intervalo entre buscas por dispositivos novos (hotplug).
const RESCAN_EVERY: Duration = Duration::from_secs(5);

/// Estado das 5 teclas de interesse. É tudo o que é retido.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Keys {
    left: bool,
    w: bool,
    a: bool,
    s: bool,
    d: bool,
}

impl Keys {
    /// Aplica um evento; códigos que não interessam são ignorados.
    fn apply(&mut self, ev_type: u16, code: u16, value: i32) {
        if ev_type != EV_KEY {
            return;
        }
        let down = value != 0; // 1 = pressionou, 2 = repetição, 0 = soltou
        match code {
            BTN_LEFT => self.left = down,
            KEY_W => self.w = down,
            KEY_A => self.a = down,
            KEY_S => self.s = down,
            KEY_D => self.d = down,
            _ => {}
        }
    }

    fn activity(&self) -> InputActivity {
        InputActivity {
            firing: self.left,
            moving: self.w || self.a || self.s || self.d,
        }
    }
}

/// Decodifica `input_event`s brutos, aplicando só os de interesse.
fn feed(keys: &mut Keys, bytes: &[u8]) {
    let ts = EVENT_SIZE - 8;
    for ev in bytes.as_chunks::<EVENT_SIZE>().0 {
        let ev_type = u16::from_ne_bytes([ev[ts], ev[ts + 1]]);
        let code = u16::from_ne_bytes([ev[ts + 2], ev[ts + 3]]);
        let value = i32::from_ne_bytes([ev[ts + 4], ev[ts + 5], ev[ts + 6], ev[ts + 7]]);
        keys.apply(ev_type, code, value);
    }
}

struct Device {
    path: PathBuf,
    file: File,
    keys: Keys,
}

pub struct EvdevActivitySource {
    devices: Vec<Device>,
    denied: bool,
    scanned_at: Option<Instant>,
    buf: Vec<u8>,
}

impl EvdevActivitySource {
    pub fn new() -> Self {
        let mut s = Self {
            devices: Vec::new(),
            denied: false,
            scanned_at: None,
            buf: vec![0; EVENT_SIZE * 64],
        };
        s.rescan();
        s
    }

    fn rescan(&mut self) {
        self.scanned_at = Some(Instant::now());
        let paths = event_paths();
        let mut denied = false;
        for path in paths {
            if self.devices.iter().any(|d| d.path == path) {
                continue;
            }
            match open_nonblocking(&path) {
                Ok(file) => self.devices.push(Device {
                    path,
                    file,
                    keys: Keys::default(),
                }),
                Err(e) if e.kind() == ErrorKind::PermissionDenied => denied = true,
                Err(_) => {}
            }
        }
        self.denied = denied && self.devices.is_empty();
    }
}

impl Default for EvdevActivitySource {
    fn default() -> Self {
        Self::new()
    }
}

impl InputActivitySource for EvdevActivitySource {
    fn availability(&self) -> InputAvailability {
        if !self.devices.is_empty() {
            InputAvailability::Ready {
                devices: self.devices.len(),
            }
        } else if self.denied {
            InputAvailability::PermissionDenied
        } else {
            InputAvailability::NoDevices
        }
    }

    fn poll(&mut self) -> InputActivity {
        if self.scanned_at.is_none_or(|t| t.elapsed() >= RESCAN_EVERY) {
            self.rescan();
        }
        let buf = &mut self.buf;
        // Descarta dispositivos que sumiram (ENODEV) ou deram erro.
        self.devices.retain_mut(|dev| loop {
            match dev.file.read(buf) {
                Ok(0) => return false,
                Ok(n) => feed(&mut dev.keys, &buf[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => return true,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => return false,
            }
        });
        let mut total = Keys::default();
        for d in &self.devices {
            total.left |= d.keys.left;
            total.w |= d.keys.w;
            total.a |= d.keys.a;
            total.s |= d.keys.s;
            total.d |= d.keys.d;
        }
        total.activity()
    }
}

fn open_nonblocking(path: &Path) -> std::io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(O_NONBLOCK)
        .open(path)
}

/// Caminhos `/dev/input/event*` (vazio se o diretório não existe).
fn event_paths() -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir("/dev/input") else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().starts_with("event"))
        .map(|e| e.path())
        .collect()
}

/// Só abre (sem ler) para saber se há permissão.
pub fn probe() -> InputAvailability {
    let paths = event_paths();
    if paths.is_empty() {
        return InputAvailability::NoDevices;
    }
    let mut opened = 0;
    for p in &paths {
        if open_nonblocking(p).is_ok() {
            opened += 1;
        }
    }
    if opened > 0 {
        InputAvailability::Ready { devices: opened }
    } else {
        InputAvailability::PermissionDenied
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(ev_type: u16, code: u16, value: i32) -> Vec<u8> {
        let mut b = vec![0u8; EVENT_SIZE - 8];
        b.extend_from_slice(&ev_type.to_ne_bytes());
        b.extend_from_slice(&code.to_ne_bytes());
        b.extend_from_slice(&value.to_ne_bytes());
        b
    }

    #[test]
    fn left_button_sets_firing() {
        let mut k = Keys::default();
        feed(&mut k, &event(EV_KEY, BTN_LEFT, 1));
        assert!(k.activity().firing);
        feed(&mut k, &event(EV_KEY, BTN_LEFT, 0));
        assert_eq!(k.activity(), InputActivity::IDLE);
    }

    #[test]
    fn wasd_sets_moving_until_all_released() {
        let mut k = Keys::default();
        feed(&mut k, &event(EV_KEY, KEY_W, 1));
        feed(&mut k, &event(EV_KEY, KEY_A, 1));
        assert!(k.activity().moving);
        feed(&mut k, &event(EV_KEY, KEY_W, 0));
        assert!(k.activity().moving);
        feed(&mut k, &event(EV_KEY, KEY_A, 0));
        assert!(!k.activity().moving);
    }

    #[test]
    fn repeat_counts_as_pressed() {
        let mut k = Keys::default();
        feed(&mut k, &event(EV_KEY, KEY_D, 2));
        assert!(k.activity().moving);
    }

    #[test]
    fn other_keys_and_event_types_are_ignored() {
        let mut k = Keys::default();
        feed(&mut k, &event(EV_KEY, 57, 1)); // espaço
        feed(&mut k, &event(EV_KEY, 0x111, 1)); // botão direito
        feed(&mut k, &event(2, BTN_LEFT, 1)); // EV_REL com o mesmo código
        assert_eq!(k, Keys::default());
        assert_eq!(k.activity(), InputActivity::IDLE);
    }

    #[test]
    fn several_events_in_one_buffer_and_partial_tail() {
        let mut buf = event(EV_KEY, BTN_LEFT, 1);
        buf.extend(event(EV_KEY, KEY_S, 1));
        buf.extend([0u8; 5]); // resto incompleto é ignorado
        let mut k = Keys::default();
        feed(&mut k, &buf);
        assert_eq!(
            k.activity(),
            InputActivity {
                firing: true,
                moving: true
            }
        );
    }

    #[test]
    fn source_never_panics_without_devices_or_permission() {
        // Em qualquer máquina: abrir e consultar não pode falhar.
        let mut s = EvdevActivitySource::new();
        let _ = s.availability();
        let _ = s.poll();
        let _ = probe();
    }
}
