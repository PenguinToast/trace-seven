use super::{Device, KEY, Room, now};
use crate::native::rooms::directory::join_key;
use serde_json::{Value, json};
use std::{io, time::Duration};
use tokio::{task::JoinHandle, time::sleep};
use tokio_postgres::{Client, Error, types::Json};

const FALLBACK: &str = "An opponent joined your room. Tap to return.";

// Same locale order and message as ui/i18n/lobby.ts.
pub(super) fn translated(locale: &str) -> Option<&'static str> {
    Some(match locale {
        "ca" => "Un rival ha entrat a la teva sala. Toca aquí per tornar-hi.",
        "de" => "Ein Gegner ist deinem Raum beigetreten. Tippe hier, um zurückzukehren.",
        "es" => "Un rival ha entrado en tu sala. Toca aquí para volver.",
        "fr" => "Un adversaire a rejoint votre salon. Touchez ici pour y revenir.",
        "it" => "Un avversario è entrato nella tua stanza. Tocca qui per tornare.",
        "ja" => "ルームに対戦相手が参加しました。タップしてルームに戻ります。",
        "ko" => "상대가 방에 참가했습니다. 탭하여 방으로 돌아가세요.",
        "pl" => "Do twojego pokoju dołączył przeciwnik. Dotknij, aby wrócić.",
        "pt" => "Um oponente entrou na sua sala. Toque para voltar.",
        "ru" => "В вашу комнату вошёл соперник. Нажмите, чтобы вернуться.",
        "zh-Hans" => "有对手加入了你的房间。点按即可返回。",
        "zh-Hant" => "有對手加入了你的房間。點一下即可返回。",
        _ => return None,
    })
}

pub(super) fn start(subject: String) -> io::Result<JoinHandle<()>> {
    let http = crate::native::outbound::https(Duration::from_secs(10))?;
    Ok(tokio::spawn(async move {
        loop {
            if let Ok(db) = trace7_database::native::connect().await {
                let mut cleanup = tokio::time::interval(Duration::from_secs(300));
                loop {
                    tokio::select! {
                        _=cleanup.tick()=>{
                            if db.execute("DELETE FROM join_push_deliveries WHERE expires<=now()",&[]).await.is_err(){break;}
                        }
                        _=sleep(Duration::from_secs(1))=>{
                            while let Ok(true)=deliver(&db,&http,&subject).await{}
                            if db.is_closed(){break;}
                        }
                    }
                }
            }
            sleep(Duration::from_secs(5)).await;
        }
    }))
}

async fn deliver(db: &Client, http: &reqwest::Client, subject: &str) -> Result<bool, Error> {
    deliver_with(db, |device, payload| post(http, subject, device, payload)).await
}

async fn post(
    http: &reqwest::Client,
    subject: &str,
    device: Device,
    payload: Value,
) -> Option<u16> {
    let encrypted = device.encrypt(payload.to_string().into_bytes())?;
    let auth = KEY.get()?.authorization(subject, &device.endpoint, now())?;
    let response = http
        .post(device.endpoint)
        .header("Authorization", auth)
        .header("TTL", "600")
        .header("Urgency", "high")
        .header("Content-Encoding", "aes128gcm")
        .header("Content-Type", "application/octet-stream")
        .body(encrypted)
        .send()
        .await
        .ok()?;
    Some(response.status().as_u16())
}

pub(super) async fn deliver_with<F: Future<Output = Option<u16>>>(
    db: &Client,
    send: impl FnOnce(Device, Value) -> F,
) -> Result<bool, Error> {
    // Commit the claim before transport. A timeout or crash is ambiguous:
    // never retry unless the provider explicitly rejects the first delivery.
    let Some(job)=db.query_opt(
        "WITH ready AS (
           SELECT q.id FROM join_push_deliveries q JOIN join_push_devices d ON d.fingerprint=q.device
           JOIN sessions s ON s.token=d.session JOIN native_rooms r ON r.id=q.room
           WHERE q.due<=now() AND q.expires>now() AND s.expires>now() AND d.expires>now()
           ORDER BY q.due LIMIT 1 FOR UPDATE OF q SKIP LOCKED
         ), claimed AS (
           UPDATE join_push_deliveries q SET due=NULL,attempts=attempts+1
           FROM ready WHERE q.id=ready.id RETURNING q.*
         )
         SELECT c.id::text,c.device,c.sender,c.attempts,d.subscription,d.session,d.locale,s.owner,r.data
         FROM claimed c JOIN join_push_devices d ON d.fingerprint=c.device
         JOIN sessions s ON s.token=d.session JOIN native_rooms r ON r.id=c.room",&[]
    ).await? else{return Ok(false);};
    let owner: &str = job.try_get(7)?;
    let sender: &str = job.try_get(2)?;
    let Json(room): Json<Room> = job.try_get(8)?;
    if owner == sender || room.side(owner).is_none() || room.side(sender).is_none() {
        return Ok(true);
    }
    let Some(device) = Device::parse(&job.try_get::<_, Value>(4)?) else {
        return Ok(true);
    };
    let fingerprint: &str = job.try_get(1)?;
    if device.fingerprint() != fingerprint {
        return Ok(true);
    }
    let payload = json!({"token":join_key(&room.id,owner),"body":translated(job.try_get(6)?).unwrap_or(FALLBACK)});
    if let Some(status) = send(device, payload).await {
        match status {
            404 | 410 => {
                db.execute(
                    "DELETE FROM join_push_devices WHERE fingerprint=$1 AND session=$2",
                    &[&fingerprint, &job.try_get::<_, &str>(5)?],
                )
                .await?;
            }
            429 | 500..=599 if job.try_get::<_, i32>(3)? < 3 => {
                db.execute("UPDATE join_push_deliveries SET due=now()+attempts*interval '30 seconds' WHERE id=$1::text::uuid",
                    &[&job.try_get::<_,&str>(0)?]).await?;
            }
            _ => {}
        }
    }
    Ok(true)
}
