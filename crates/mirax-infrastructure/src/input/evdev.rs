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
const EV_SYN: u16 = 0;
/// O kernel avisa assim que o buffer do cliente estourou e eventos (talvez
/// um "soltou") foram descartados.
const SYN_DROPPED: u16 = 3;
/// Bytes do bitmap de `EVIOCGKEY` (`KEY_MAX` = 0x2ff → 768 bits).
const KEY_BITMAP_BYTES: usize = 96;

/// `O_NONBLOCK` no Linux (valor igual em x86, ARM e RISC-V).
const O_NONBLOCK: i32 = 0o4000;

/// `struct input_event`: `timeval` (2 × `usize`) + tipo, código e valor.
const EVENT_SIZE: usize = 2 * std::mem::size_of::<usize>() + 8;

/// Intervalo entre buscas por dispositivos novos (hotplug) e entre
/// sincronizações do estado das teclas com o kernel. A segunda limita a 5 s
/// qualquer "tecla presa" causada por um evento de soltar que se perdeu.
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

/// Estado real das teclas de interesse, a partir do bitmap de `EVIOCGKEY`.
fn keys_from_bitmap(bitmap: &[u8]) -> Keys {
    let held = |code: u16| {
        bitmap
            .get(usize::from(code) / 8)
            .is_some_and(|b| b & (1 << (code % 8)) != 0)
    };
    Keys {
        left: held(BTN_LEFT),
        w: held(KEY_W),
        a: held(KEY_A),
        s: held(KEY_S),
        d: held(KEY_D),
    }
}

/// Pergunta ao kernel quais teclas estão realmente pressionadas agora.
/// `None` se o dispositivo não suporta (ex.: erro de `ioctl`).
fn read_key_state(file: &File) -> Option<Keys> {
    use std::os::fd::AsRawFd;

    unsafe extern "C" {
        fn ioctl(fd: i32, request: std::ffi::c_ulong, ...) -> i32;
    }
    // _IOC(_IOC_READ, 'E', 0x18, len)
    let request = (2 << 30) | ((KEY_BITMAP_BYTES as std::ffi::c_ulong) << 16) | (0x45 << 8) | 0x18;
    let mut bitmap = [0u8; KEY_BITMAP_BYTES];
    // SAFETY: `bitmap` tem exatamente os `KEY_BITMAP_BYTES` que o pedido
    // declara; o descritor é válido enquanto `file` existir.
    let rc = unsafe { ioctl(file.as_raw_fd(), request, bitmap.as_mut_ptr()) };
    (rc >= 0).then(|| keys_from_bitmap(&bitmap))
}

/// Decodifica `input_event`s brutos, aplicando só os de interesse. Devolve
/// `true` se viu `SYN_DROPPED` (eventos perdidos: o estado precisa ser
/// ressincronizado com o kernel).
fn feed(keys: &mut Keys, bytes: &[u8]) -> bool {
    let mut dropped = false;
    let ts = EVENT_SIZE - 8;
    for ev in bytes.as_chunks::<EVENT_SIZE>().0 {
        let ev_type = u16::from_ne_bytes([ev[ts], ev[ts + 1]]);
        let code = u16::from_ne_bytes([ev[ts + 2], ev[ts + 3]]);
        let value = i32::from_ne_bytes([ev[ts + 4], ev[ts + 5], ev[ts + 6], ev[ts + 7]]);
        if ev_type == EV_SYN && code == SYN_DROPPED {
            dropped = true;
        }
        keys.apply(ev_type, code, value);
    }
    dropped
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
                Ok(file) => {
                    // Começa do estado real: uma tecla já segurada ao abrir
                    // (ou ao religar) não gera evento nenhum.
                    let keys = read_key_state(&file).unwrap_or_default();
                    self.devices.push(Device { path, file, keys });
                }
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
        let periodic = self.scanned_at.is_none_or(|t| t.elapsed() >= RESCAN_EVERY);
        if periodic {
            self.rescan();
        }
        let buf = &mut self.buf;
        // Descarta dispositivos que sumiram (ENODEV) ou deram erro.
        self.devices.retain_mut(|dev| {
            let mut dropped = false;
            loop {
                match dev.file.read(buf) {
                    Ok(0) => return false,
                    Ok(n) => dropped |= feed(&mut dev.keys, &buf[..n]),
                    Err(e) if e.kind() == ErrorKind::WouldBlock => break,
                    Err(e) if e.kind() == ErrorKind::Interrupted => {}
                    Err(_) => return false,
                }
            }
            // Evento perdido (buffer estourado) ou checagem periódica: o
            // kernel sabe o que está pressionado de verdade, então um
            // "soltou" perdido nunca deixa a mira presa.
            if dropped || periodic {
                if let Some(real) = read_key_state(&dev.file) {
                    dev.keys = real;
                }
            }
            true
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
    fn dropped_events_are_reported_so_the_state_can_be_resynced() {
        let mut k = Keys::default();
        let mut buf = event(EV_KEY, BTN_LEFT, 1);
        assert!(!feed(&mut k, &buf));
        buf.extend(event(EV_SYN, SYN_DROPPED, 0));
        assert!(feed(&mut k, &buf));
    }

    #[test]
    fn lost_release_is_corrected_by_the_kernel_bitmap() {
        // Apertou (visto), soltou (perdido no estouro do buffer): o estado
        // local diz "atirando", o bitmap real não tem nenhuma tecla.
        let mut k = Keys::default();
        feed(&mut k, &event(EV_KEY, BTN_LEFT, 1));
        feed(&mut k, &event(EV_KEY, KEY_W, 1));
        assert!(k.activity().firing && k.activity().moving);
        k = keys_from_bitmap(&[0u8; KEY_BITMAP_BYTES]);
        assert_eq!(k.activity(), InputActivity::IDLE);
    }

    #[test]
    fn bitmap_maps_only_the_five_keys_of_interest() {
        let mut bm = [0u8; KEY_BITMAP_BYTES];
        let set = |bm: &mut [u8; KEY_BITMAP_BYTES], c: u16| bm[usize::from(c) / 8] |= 1 << (c % 8);
        set(&mut bm, BTN_LEFT);
        set(&mut bm, KEY_S);
        set(&mut bm, 57); // espaço: ignorado
        let k = keys_from_bitmap(&bm);
        assert_eq!(
            k,
            Keys {
                left: true,
                s: true,
                ..Keys::default()
            }
        );
        assert_eq!(keys_from_bitmap(&[]), Keys::default());
    }

    #[test]
    fn kernel_key_state_is_readable_when_a_device_is_accessible() {
        // Em máquinas sem permissão/dispositivo o teste não tem o que checar.
        let Some(file) = event_paths().iter().find_map(|p| open_nonblocking(p).ok()) else {
            return;
        };
        assert!(read_key_state(&file).is_some(), "EVIOCGKEY falhou");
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
