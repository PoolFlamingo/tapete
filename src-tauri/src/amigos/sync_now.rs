//! **El bucle de `sync`** (plan D1): al momento cuando llega un aviso por `/events` (`directo.rs`),
//! cada 60 s con la app abierta, cada 10 s con un chat abierto si `/events` no está conectado,
//! nada en segundo plano en el móvil, y con espera creciente si el servidor falla.
//!
//! Cada vuelta: `hello` si cambió el apodo, la versión o la clave; reintenta lo que se quedó sin
//! mandar; pide `sync`, descifra y guarda los mensajes, los confirma (`ack`: el servidor los
//! borra), apunta los acuses de entrega y deja el estado para la pantalla (`amigos://estado`).
//! Los mensajes nuevos van en `amigos://mensajes` (las claves de los amigos que escribieron).

use std::sync::atomic::Ordering;
use std::time::Duration;

use base64::Engine;
use iroh::SecretKey;
use tauri::{AppHandle, Emitter, Manager};

use super::client::{Hello, ServerFriend, Sync};
use super::encryption::{self, Content, Letter};
use super::{now_ms, FriendView, FriendsState, NoticeView, RequestView};
use super::{ACTIVE, CODE, CURSOR, HELLO};
use crate::error::{AppError, AppResult, ErrorCode};
use crate::state::AppState;
use crate::store::{amigos as almacen, settings};

const NORMAL: Duration = Duration::from_secs(60);
const WITH_CHAT: Duration = Duration::from_secs(10);
const MAX_BACKOFF: Duration = Duration::from_secs(600);

pub fn is_active(st: &AppState) -> bool {
    settings::get(&st.db, ACTIVE).ok().flatten().as_deref() == Some("1")
}

fn nickname(app: &AppHandle) -> String {
    let a = crate::pasar::device_name(app);
    if a.trim().is_empty() {
        "Tapete".to_string()
    } else {
        a.chars().take(32).collect()
    }
}

/// Un ajuste de amigos; vacío es como no tenerlo (así se borran al salir o al cambiar de clave).
fn read(st: &AppState, key: &str) -> AppResult<Option<String>> {
    Ok(settings::get(&st.db, key)?.filter(|v| !v.is_empty()))
}

/// `hello` si cambió algo de lo que se publica (o nunca se hizo).
async fn introduce_self(app: &AppHandle, st: &AppState, key: &SecretKey) -> AppResult<()> {
    let (encryption_hex, signature_hex) = encryption::signed_key(key);
    let nickname = nickname(app);
    let version = app.package_info().version.to_string();
    let fingerprint = format!(
        "{nickname}\n{version}\n{encryption_hex}\n{}",
        super::client::base()
    );
    if settings::get(&st.db, HELLO)?.as_deref() == Some(fingerprint.as_str())
        && read(st, CODE)?.is_some()
    {
        return Ok(());
    }
    let r = st
        .amigos
        .client()?
        .hello(
            key,
            &Hello {
                nickname: &nickname,
                platform: super::client::platform(),
                version: &version,
                encryption_key: &encryption_hex,
                encryption_key_signature: &signature_hex,
            },
        )
        .await?;
    settings::set(&st.db, CODE, &r.friend_code)?;
    settings::set(&st.db, HELLO, &fingerprint)?;
    Ok(())
}

/// Manda (o vuelve a mandar) un mensaje ya guardado. `true` si el servidor lo tiene.
pub(crate) async fn send_stored(
    st: &AppState,
    key: &SecretKey,
    friend: &ServerFriend,
    card: &Letter,
    client_id: &str,
) -> AppResult<bool> {
    let Some(to) = encryption::friend_key(
        &friend.key,
        &friend.encryption_key,
        &friend.encryption_key_signature,
    ) else {
        almacen::poner_estado(&st.db, client_id, "fallido")?;
        return Err(AppError::new(ErrorCode::Server).with("code", "bad_encryption_key"));
    };
    let data = encryption::close(key, &to, card)?;
    match st
        .amigos
        .client()?
        .send_message(key, &friend.key, &data, client_id)
        .await
    {
        Ok(r) => {
            almacen::enviado(&st.db, client_id, &r.id)?;
            Ok(true)
        }
        // Sin red: se queda pendiente y lo reintenta la siguiente vuelta.
        Err(e) if e.code == ErrorCode::Network => Ok(false),
        // El servidor dijo que no (no sois amigos, bandeja llena…): no se reintenta solo.
        Err(e) => {
            almacen::poner_estado(&st.db, client_id, "fallido")?;
            Err(e)
        }
    }
}

fn letter_of(m: &almacen::Mensaje) -> Letter {
    Letter {
        content: if m.tipo == "invitacion" {
            Content::Invitation {
                code: m.texto.clone(),
            }
        } else {
            Content::Text {
                text: m.texto.clone(),
            }
        },
        sent_at: m.enviado,
    }
}

/// Lo que se hace con una respuesta de `sync`: devuelve los amigos con mensajes nuevos y los
/// ids que hay que confirmar.
pub(crate) fn process(
    st: &AppState,
    key: &SecretKey,
    s: &Sync,
) -> AppResult<(Vec<String>, Vec<String>)> {
    let mut new_ones: Vec<String> = Vec::new();
    let mut to_acknowledge = Vec::new();
    for m in &s.messages {
        to_acknowledge.push(m.id.clone());
        let Some(friend) = s.friends.iter().find(|f| f.key == m.from) else {
            continue;
        };
        let Some(from) = encryption::friend_key(
            &friend.key,
            &friend.encryption_key,
            &friend.encryption_key_signature,
        ) else {
            tracing::warn!("amigos: mensaje de alguien con la clave de cifrado sin firmar bien");
            continue;
        };
        let Ok(data) = base64::engine::general_purpose::STANDARD.decode(&m.ciphertext) else {
            continue;
        };
        let Some(card) = encryption::open(key, &from, &data) else {
            tracing::warn!("amigos: un mensaje no se pudo abrir (alterado o de otra clave)");
            continue;
        };
        if almacen::guardar_recibido(&st.db, &m.from, &card, &m.id, now_ms())?
            && !new_ones.contains(&m.from)
        {
            new_ones.push(m.from.clone());
        }
    }
    for e in &s.deliveries {
        if let Some(c) = &e.client_id {
            almacen::poner_estado(&st.db, c, "entregado")?;
        }
    }
    Ok((new_ones, to_acknowledge))
}

/// El estado para la pantalla a partir de la última respuesta.
pub(crate) fn view(st: &AppState, key: &SecretKey, s: &Sync) -> AppResult<FriendsState> {
    let unread = almacen::no_leidos(&st.db)?;
    let personal = almacen::personal(&st.db)?;
    let me = signature_hex(key);
    let (my_encryption, _) = encryption::signed_key(key);
    let mut friends = Vec::new();
    for f in &s.friends {
        let valid = encryption::friend_key(&f.key, &f.encryption_key, &f.encryption_key_signature)
            .is_some();
        let trust = if valid {
            almacen::anotar_clave(&st.db, &f.key, &f.encryption_key)?
        } else {
            almacen::Confianza::default()
        };
        friends.push(FriendView {
            key: f.key.clone(),
            nickname: f.nickname.clone(),
            alias: personal.get(&f.key).and_then(|p| p.alias.clone()),
            note: personal.get(&f.key).and_then(|p| p.nota.clone()),
            online: f.online,
            seen: f.last_seen.clone(),
            key_valid: valid,
            verified: trust.verificado,
            key_changed: trust.cambio,
            safety_number: encryption::safety_number_of(
                (&me, &my_encryption),
                (&f.key, &f.encryption_key),
            ),
            unread: unread.get(&f.key).copied().unwrap_or(0),
        });
    }
    let request = |r: &super::client::ServerRequest| RequestView {
        id: r.id.clone(),
        key: r.key.clone(),
        nickname: r.nickname.clone(),
        created: r.created_at.clone(),
    };
    Ok(FriendsState {
        active: true,
        code: Some(s.me.friend_code.clone()).filter(|c| !c.is_empty()),
        key: me,
        friends,
        incoming: s.requests.incoming.iter().map(request).collect(),
        outgoing: s.requests.outgoing.iter().map(request).collect(),
        blocked: s.blocked.clone(),
        notices: s
            .notices
            .iter()
            .map(|a| NoticeView {
                id: a.id.clone(),
                level: a.level.clone(),
                texts: a.text.clone(),
            })
            .collect(),
        error: None,
        synced_at: Some(now_ms()),
    })
}

pub(crate) fn signature_hex(key: &SecretKey) -> String {
    super::signature::hex(key.public().as_bytes())
}

/// Lo que ve la pantalla sin haber sincronizado todavía (o tras salir).
pub fn initial_state(st: &AppState) -> FriendsState {
    FriendsState {
        active: is_active(st),
        code: read(st, CODE).ok().flatten(),
        key: signature_hex(&st.red.key()),
        ..FriendsState::default()
    }
}

pub(crate) fn publish(app: &AppHandle, e: FriendsState) {
    if let Some(st) = app.try_state::<AppState>() {
        if let Ok(mut g) = st.amigos.state.lock() {
            *g = e.clone();
        }
    }
    let _ = app.emit("amigos://estado", e);
}

/// Una vuelta entera. Devuelve los amigos que escribieron algo nuevo.
pub async fn sync_now(app: &AppHandle) -> AppResult<Vec<String>> {
    let st = app.state::<AppState>();
    if !is_active(&st) {
        return Ok(Vec::new());
    }
    let _turn_guard = st.amigos.turn.lock().await;
    let key = st.red.key();
    introduce_self(app, &st, &key).await?;

    // Lo que se quedó sin mandar por falta de red.
    let pending = almacen::pendientes(&st.db)?;
    if !pending.is_empty() {
        let friends = st
            .amigos
            .friends
            .lock()
            .map(|a| a.clone())
            .unwrap_or_default();
        for (m, client_id) in pending {
            if let Some(a) = friends.get(&m.amigo) {
                let _ = send_stored(&st, &key, a, &letter_of(&m), &client_id).await;
            }
        }
    }

    let mut new_ones: Vec<String> = Vec::new();
    let mut cursor = read(&st, CURSOR)?;
    let mut last: Option<Sync> = None;
    // Con más de 100 pendientes, el servidor dice `moreMessages`: se piden más tras confirmar.
    for _ in 0..10 {
        let s = st.amigos.client()?.sync(&key, cursor.as_deref()).await?;
        if let Ok(mut a) = st.amigos.friends.lock() {
            *a = s
                .friends
                .iter()
                .map(|f| (f.key.clone(), f.clone()))
                .collect();
        }
        let (n, to_acknowledge) = process(&st, &key, &s)?;
        for k in n {
            if !new_ones.contains(&k) {
                new_ones.push(k);
            }
        }
        if !to_acknowledge.is_empty() {
            st.amigos
                .client()?
                .to_acknowledge(&key, &to_acknowledge)
                .await?;
        }
        settings::set(&st.db, CURSOR, &s.cursor)?;
        cursor = Some(s.cursor.clone());
        let more = s.more_messages;
        last = Some(s);
        if !more {
            break;
        }
    }
    if let Some(s) = last {
        publish(app, view(&st, &key, &s)?);
    }
    if !new_ones.is_empty() {
        let _ = app.emit("amigos://mensajes", &new_ones);
        super::notifications::new_messages(app, &new_ones);
    }
    Ok(new_ones)
}

/// La identidad de la app ha cambiado (`red_identidad_importar`): para el servidor es otra
/// persona, con su código, sus amigos y su cursor. Se olvida lo de la clave anterior (las
/// conversaciones guardadas se quedan) y se presenta de nuevo en la siguiente vuelta.
pub async fn key_replaced(app: &AppHandle) -> AppResult<()> {
    let st = app.state::<AppState>();
    // Tras la vuelta que esté en marcha, que aún escribe el cursor de la clave anterior.
    let _turn_guard = st.amigos.turn.lock().await;
    for k in [CODE, CURSOR, HELLO] {
        settings::set(&st.db, k, "")?;
    }
    if let Ok(mut a) = st.amigos.friends.lock() {
        a.clear();
    }
    publish(app, initial_state(&st));
    // `/events` va firmada con la clave: se abre otra vez con la nueva.
    st.amigos.cut_off.notify_waiters();
    st.amigos.now_please();
    Ok(())
}

/// Arranca el bucle (y la escucha en directo) si la persona aceptó usar el servidor y no está ya
/// en marcha.
pub fn start(app: AppHandle) {
    super::live::start(app.clone());
    let st = app.state::<AppState>();
    if !is_active(&st) || st.amigos.running.swap(true, Ordering::SeqCst) {
        return;
    }
    // Con la app cerrada, WorkManager (D4b). Programarlo otra vez no lo duplica.
    if let Err(e) = crate::android::avisos_amigos(&app, Some(&st.paths.data)) {
        tracing::info!(codigo = ?e.code, "amigos: no se programaron los avisos en segundo plano");
    }
    tauri::async_runtime::spawn(async move {
        let mut failures: u32 = 0;
        let mut wait = Duration::ZERO;
        loop {
            {
                let st = app.state::<AppState>();
                tokio::select! {
                    _ = tokio::time::sleep(wait) => {}
                    _ = st.amigos.wake.notified() => {}
                }
                if !is_active(&st) {
                    st.amigos.running.store(false, Ordering::SeqCst);
                    return;
                }
                if st.amigos.in_background.load(Ordering::SeqCst) {
                    wait = NORMAL;
                    continue;
                }
            }
            let r = sync_now(&app).await;
            let st = app.state::<AppState>();
            match r {
                Ok(_) => {
                    failures = 0;
                    // Con `/events` conectado, lo nuevo llega al momento: no hace falta correr.
                    wait = if st.amigos.chat_open.load(Ordering::SeqCst)
                        && !st.amigos.live_connected.load(Ordering::SeqCst)
                    {
                        WITH_CHAT
                    } else {
                        NORMAL
                    };
                }
                Err(e) => {
                    failures = failures.saturating_add(1);
                    // 60 s, 120 s, 240 s, 480 s y después 10 min.
                    wait = NORMAL
                        .saturating_mul(1 << failures.min(5).saturating_sub(1))
                        .min(MAX_BACKOFF);
                    tracing::info!(codigo = ?e.code, ?wait, "amigos: sync falló");
                    let mut current = st.amigos.state();
                    current.active = true;
                    current.error = Some(e);
                    publish(&app, current);
                }
            }
        }
    });
}
