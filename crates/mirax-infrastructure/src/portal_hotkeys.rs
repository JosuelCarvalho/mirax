//! Atalhos globais no Linux/Wayland via `org.freedesktop.portal.GlobalShortcuts`
//! (xdg-desktop-portal).
//!
//! O portal é a única via sem privilégios: o compositor é quem vê o teclado
//! e avisa o programa (sinal `Activated`). Não há plano B por leitura global
//! de teclado (evdev exigiria privilégios); se o portal não existir, o
//! backend não é criado ([`PortalHotkeys::connect`] devolve o motivo) e a
//! interface orienta a atrelar `mirax toggle` etc. no compositor.
//!
//! Fluxo: `CreateSession` → `BindShortcuts` (com `preferred_trigger` como
//! sugestão; o compositor pode pedir confirmação ou usar outra tecla) →
//! sinais `Activated`. Cada chamada do portal responde por um objeto
//! `Request` e o sinal `Response`; assinamos o sinal **antes** de chamar,
//! pois o caminho do objeto é previsível (token + nome único) e a resposta
//! pode chegar antes do retorno do método.
//!
//! Threads: uma de trabalho (cria a sessão e refaz o `BindShortcuts` quando
//! a configuração muda — pode demorar se o compositor perguntar ao usuário)
//! e uma de escuta de `Activated`. O laço do overlay nunca bloqueia.

use std::collections::HashMap;
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};

use mirax_application::{GlobalHotkeys, HotkeyReport};
use mirax_domain::{Key, Shortcut, ShortcutAction, Shortcuts};
use zbus::blocking::{Connection, Proxy};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

const DEST: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const IFACE: &str = "org.freedesktop.portal.GlobalShortcuts";
const REQUEST_IFACE: &str = "org.freedesktop.portal.Request";

type Results = HashMap<String, OwnedValue>;

#[derive(Default)]
struct Shared {
    report: Mutex<Option<HotkeyReport>>,
    triggered: Mutex<Vec<ShortcutAction>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub struct PortalHotkeys {
    shared: Arc<Shared>,
    commands: Mutex<Sender<Shortcuts>>,
}

impl PortalHotkeys {
    /// Conecta ao portal. `Err(motivo)` se ele não existir ou não
    /// oferecer `GlobalShortcuts` (texto pronto para o usuário).
    pub fn connect() -> Result<Self, String> {
        let conn = Connection::session().map_err(|e| {
            format!("não foi possível falar com o barramento D-Bus da sessão ({e})")
        })?;
        probe(&conn)?;

        let shared = Arc::new(Shared::default());
        let (tx, rx) = mpsc::channel();
        let worker_shared = shared.clone();
        std::thread::Builder::new()
            .name("mirax-portal-hotkeys".into())
            .spawn(move || worker(conn, worker_shared, rx))
            .map_err(|e| format!("não foi possível iniciar a thread dos atalhos ({e})"))?;
        Ok(Self {
            shared,
            commands: Mutex::new(tx),
        })
    }
}

impl GlobalHotkeys for PortalHotkeys {
    fn report(&self) -> HotkeyReport {
        lock(&self.shared.report)
            .clone()
            .unwrap_or_else(HotkeyReport::active)
    }

    fn apply(&self, shortcuts: &Shortcuts) {
        let _ = lock(&self.commands).send(*shortcuts);
    }

    fn drain_triggered(&self) -> Vec<ShortcutAction> {
        std::mem::take(&mut *lock(&self.shared.triggered))
    }
}

/// O portal responde por `GlobalShortcuts`? (Versão do COSMIC/Pop!_OS 24.04,
/// por exemplo, não: o xdg-desktop-portal-cosmic não a implementa.)
fn probe(conn: &Connection) -> Result<(), String> {
    let desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_else(|_| "este ambiente".into());
    let props = Proxy::new(conn, DEST, PATH, "org.freedesktop.DBus.Properties")
        .map_err(|e| format!("portal de desktop inacessível ({e})"))?;
    match props.call::<_, _, OwnedValue>("Get", &(IFACE, "version")) {
        Ok(_) => Ok(()),
        Err(zbus::Error::MethodError(name, detail, _))
            if name.as_str().ends_with("ServiceUnknown")
                || name.as_str().ends_with("NameHasNoOwner") =>
        {
            Err(format!(
                "o xdg-desktop-portal não está em execução ({})",
                detail.unwrap_or_default()
            ))
        }
        // `Get` numa interface que o portal não tem: "No such interface".
        Err(zbus::Error::MethodError(..)) => Err(format!(
            "o portal de atalhos globais (org.freedesktop.portal.GlobalShortcuts) \
             não existe em {desktop}: o compositor não o implementa"
        )),
        Err(e) => Err(format!("portal de desktop inacessível ({e})")),
    }
}

/// Texto do `preferred_trigger` (formato do portal, ex.: `CTRL+ALT+F9`;
/// a tecla Super é `LOGO`).
fn portal_trigger(s: &Shortcut) -> String {
    let mut parts = Vec::new();
    for (on, name) in [
        (s.ctrl, "CTRL"),
        (s.alt, "ALT"),
        (s.shift, "SHIFT"),
        (s.logo, "LOGO"),
    ] {
        if on {
            parts.push(name.to_owned());
        }
    }
    parts.push(match s.key {
        Key::Space => "space".to_owned(),
        k => k.to_string().to_lowercase(),
    });
    parts.join("+")
}

fn worker(conn: Connection, shared: Arc<Shared>, commands: Receiver<Shortcuts>) {
    let mut session: Option<OwnedObjectPath> = None;
    while let Ok(mut wanted) = commands.recv() {
        // Só importa a configuração mais recente.
        while let Ok(newer) = commands.try_recv() {
            wanted = newer;
        }
        let outcome = (|| {
            if session.is_none() {
                let created = create_session(&conn)?;
                spawn_listener(&conn, shared.clone())?;
                session = Some(created);
            }
            let handle = session.as_ref().expect("sessão criada acima");
            bind(&conn, handle, &wanted)
        })();
        *lock(&shared.report) = Some(match outcome {
            Ok(rejected) => HotkeyReport {
                rejected,
                ..HotkeyReport::active()
            },
            Err(reason) => HotkeyReport::unavailable(reason),
        });
    }
}

fn token(prefix: &str) -> String {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    format!(
        "mirax_{prefix}_{}_{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    )
}

/// Chama um método do portal que responde por `Request`; devolve os
/// resultados do sinal `Response` (código 0 = sucesso).
fn request(
    conn: &Connection,
    call: impl FnOnce(&Proxy<'_>, &str) -> zbus::Result<OwnedObjectPath>,
) -> Result<Results, String> {
    let token = token("req");
    let sender = conn
        .unique_name()
        .map(|n| n.as_str().trim_start_matches(':').replace('.', "_"))
        .ok_or("conexão D-Bus sem nome único")?;
    let request_path = format!("{PATH}/request/{sender}/{token}");
    let request_proxy = Proxy::new(conn, DEST, request_path, REQUEST_IFACE)
        .map_err(|e| format!("falha no portal ({e})"))?;
    let mut responses = request_proxy
        .receive_signal("Response")
        .map_err(|e| format!("falha no portal ({e})"))?;

    let portal =
        Proxy::new(conn, DEST, PATH, IFACE).map_err(|e| format!("falha no portal ({e})"))?;
    call(&portal, &token).map_err(|e| format!("falha no portal ({e})"))?;

    let message = responses.next().ok_or("o portal não respondeu")?;
    let (code, results): (u32, Results) = message
        .body()
        .deserialize()
        .map_err(|e| format!("resposta inesperada do portal ({e})"))?;
    match code {
        0 => Ok(results),
        1 => Err("o pedido de atalhos foi cancelado ou recusado no compositor".into()),
        _ => Err("o compositor recusou registrar os atalhos".into()),
    }
}

fn create_session(conn: &Connection) -> Result<OwnedObjectPath, String> {
    let results = request(conn, |portal, token| {
        let mut options: HashMap<&str, Value<'_>> = HashMap::new();
        options.insert("handle_token", Value::from(token));
        options.insert("session_handle_token", Value::from(token_session()));
        portal.call("CreateSession", &(options,))
    })?;
    let handle = results
        .get("session_handle")
        .and_then(|v| <&str>::try_from(v).ok().map(str::to_owned))
        .ok_or("o portal não devolveu a sessão")?;
    OwnedObjectPath::try_from(handle).map_err(|e| format!("sessão inválida ({e})"))
}

fn token_session() -> String {
    token("session")
}

/// Registra todos os atalhos configurados. Devolve as ações que o portal
/// não confirmou.
fn bind(
    conn: &Connection,
    session: &OwnedObjectPath,
    wanted: &Shortcuts,
) -> Result<Vec<ShortcutAction>, String> {
    let bindings = wanted.bindings();
    let results = request(conn, |portal, token| {
        let list: Vec<(String, HashMap<&str, Value<'_>>)> = bindings
            .iter()
            .map(|(action, shortcut)| {
                let mut props: HashMap<&str, Value<'_>> = HashMap::new();
                props.insert("description", Value::from(action.label()));
                props.insert("preferred_trigger", Value::from(portal_trigger(shortcut)));
                (action.id().to_owned(), props)
            })
            .collect();
        let mut options: HashMap<&str, Value<'_>> = HashMap::new();
        options.insert("handle_token", Value::from(token));
        let session: ObjectPath<'_> = session.as_ref();
        portal.call("BindShortcuts", &(session, list, "", options))
    })?;

    // Se o portal informar quais atalhos ficaram ativos, o que faltar foi recusado.
    let confirmed: Option<Vec<(String, Results)>> = results
        .get("shortcuts")
        .and_then(|v| Vec::<(String, Results)>::try_from(v.try_clone().ok()?).ok());
    Ok(match confirmed {
        Some(confirmed) => bindings
            .iter()
            .map(|(a, _)| *a)
            .filter(|a| !confirmed.iter().any(|(id, _)| id == a.id()))
            .collect(),
        None => Vec::new(),
    })
}

fn spawn_listener(conn: &Connection, shared: Arc<Shared>) -> Result<(), String> {
    let portal =
        Proxy::new(conn, DEST, PATH, IFACE).map_err(|e| format!("falha no portal ({e})"))?;
    // Assina antes do primeiro BindShortcuts: nenhum disparo se perde.
    let activated = portal
        .receive_signal("Activated")
        .map_err(|e| format!("falha ao ouvir os atalhos ({e})"))?;
    std::thread::Builder::new()
        .name("mirax-portal-activated".into())
        .spawn(move || {
            // `portal` precisa viver tanto quanto o iterador.
            let _portal = portal;
            for message in activated {
                let parsed: Result<(OwnedObjectPath, String, u64, Results), _> =
                    message.body().deserialize();
                if let Ok((_, id, _, _)) = parsed {
                    if let Some(action) = ShortcutAction::from_id(&id) {
                        lock(&shared.triggered).push(action);
                    }
                }
            }
        })
        .map(|_| ())
        .map_err(|e| format!("não foi possível iniciar a escuta dos atalhos ({e})"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trigger(s: &str) -> String {
        portal_trigger(&s.parse().unwrap())
    }

    #[test]
    fn formats_portal_triggers() {
        assert_eq!(trigger("Ctrl+Alt+F9"), "CTRL+ALT+f9");
        assert_eq!(trigger("Super+Shift+F10"), "SHIFT+LOGO+f10");
        assert_eq!(trigger("Ctrl+space"), "CTRL+space");
        assert_eq!(trigger("Alt+K"), "ALT+k");
    }

    #[test]
    fn tokens_are_unique() {
        assert_ne!(token("a"), token("a"));
    }
}
