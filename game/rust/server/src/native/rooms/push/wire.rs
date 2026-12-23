//! VAPID signs the provider origin. Each delivery uses a fresh P-256
//! agreement key and salt, independent of the long-lived signing identity.
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use p256::{PublicKey, SecretKey, elliptic_curve::sec1::ToEncodedPoint};
use ring::{
    aead::{self, Aad, LessSafeKey, Nonce, UnboundKey},
    agreement, hkdf,
    rand::SystemRandom,
    signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use url::Url;

pub struct Identity {
    pub public: String,
    key: EcdsaKeyPair,
}

impl Identity {
    pub fn load(stored: &str) -> Option<Self> {
        let private: [u8; 32] = B64.decode(stored).ok()?.try_into().ok()?;
        let point = SecretKey::from_slice(&private)
            .ok()?
            .public_key()
            .to_encoded_point(false);
        let key = EcdsaKeyPair::from_private_key_and_public_key(
            &ECDSA_P256_SHA256_FIXED_SIGNING,
            &private,
            point.as_bytes(),
            &SystemRandom::new(),
        )
        .ok()?;
        Some(Self {
            public: B64.encode(point),
            key,
        })
    }
    pub fn authorization(&self, subject: &str, endpoint: &Url, now: i64) -> Option<String> {
        let header = B64.encode(br#"{"typ":"JWT","alg":"ES256"}"#);
        let claims = json!({"aud":endpoint.origin().ascii_serialization(),"sub":subject,"exp":now/1000+12*3600});
        let token = format!("{header}.{}", B64.encode(claims.to_string()));
        let signature = self.key.sign(&SystemRandom::new(), token.as_bytes()).ok()?;
        Some(format!(
            "vapid t={token}.{}, k={}",
            B64.encode(signature),
            self.public
        ))
    }
}

pub struct Device {
    pub endpoint: Url,
    receiver: [u8; 65],
    auth: [u8; 16],
}

fn endpoint(input: &str) -> Option<Url> {
    if input.len() > 2048 {
        return None;
    }
    let url = Url::parse(input).ok()?;
    if url.as_str() != input
        || url.scheme() != "https"
        || url.port().is_some()
        || !url.username().is_empty()
        || url.password().is_some()
        || url.fragment().is_some()
        || url.path().len() < 2
    {
        return None;
    }
    let valid = match url.host_str()? {
        "web.push.apple.com" => true,
        "updates.push.services.mozilla.com" => url.path().starts_with("/wpush/"),
        "fcm.googleapis.com" => ["/fcm/send/", "/wp/"].iter().any(|prefix| {
            url.path()
                .strip_prefix(prefix)
                .is_some_and(|token| !token.is_empty())
        }),
        _ => false,
    };
    valid.then_some(url)
}

impl Device {
    pub fn parse(input: &Value) -> Option<Self> {
        let endpoint = endpoint(input["endpoint"].as_str()?)?;
        if input["keys"]["auth"].as_str()?.len() != 22
            || input["keys"]["p256dh"].as_str()?.len() != 87
        {
            return None;
        }
        let auth = B64
            .decode(input["keys"]["auth"].as_str()?)
            .ok()?
            .try_into()
            .ok()?;
        let receiver: [u8; 65] = B64
            .decode(input["keys"]["p256dh"].as_str()?)
            .ok()?
            .try_into()
            .ok()?;
        if receiver[0] != 4 {
            return None;
        }
        PublicKey::from_sec1_bytes(&receiver).ok()?;
        Some(Self {
            endpoint,
            receiver,
            auth,
        })
    }

    pub fn fingerprint(&self) -> String {
        let fields = json!([
            self.endpoint.as_str(),
            B64.encode(self.receiver),
            B64.encode(self.auth)
        ]);
        format!("{:x}", Sha256::digest(fields.to_string()))
    }
    pub fn subscription(&self) -> Value {
        json!({"endpoint":self.endpoint.as_str(),"keys":{"p256dh":B64.encode(self.receiver),"auth":B64.encode(self.auth)}})
    }

    pub fn encrypt(&self, mut payload: Vec<u8>) -> Option<Vec<u8>> {
        // RFC 8291 uses a single final record in the RFC 8188 envelope.
        if payload.len() > 3993 {
            return None;
        }
        let secret =
            agreement::EphemeralPrivateKey::generate(&agreement::ECDH_P256, &SystemRandom::new())
                .ok()?;
        let sender = secret.compute_public_key().ok()?;
        let mut salt = [0; 16];
        getrandom::fill(&mut salt).ok()?;
        let remote = agreement::UnparsedPublicKey::new(&agreement::ECDH_P256, self.receiver);
        let (aead, nonce) = agreement::agree_ephemeral(secret, &remote, |shared| {
            keys(shared, &self.auth, &salt, &self.receiver, sender.as_ref())
        })
        .ok()??;
        payload.push(2);
        aead.seal_in_place_append_tag(nonce, Aad::empty(), &mut payload)
            .ok()?;
        let mut data = Vec::with_capacity(86 + payload.len());
        data.extend_from_slice(&salt);
        data.extend_from_slice(&4096u32.to_be_bytes());
        data.push(65);
        data.extend_from_slice(sender.as_ref());
        data.extend_from_slice(&payload);
        Some(data)
    }
}

struct Size(usize);
impl hkdf::KeyType for Size {
    fn len(&self) -> usize {
        self.0
    }
}

fn derive<const N: usize>(key: &hkdf::Prk, info: &[&[u8]]) -> Option<[u8; N]> {
    let mut out = [0; N];
    key.expand(info, Size(N)).ok()?.fill(&mut out).ok()?;
    Some(out)
}

fn keys(
    shared: &[u8],
    auth: &[u8],
    salt: &[u8],
    receiver: &[u8],
    sender: &[u8],
) -> Option<(LessSafeKey, Nonce)> {
    let auth_key = hkdf::Salt::new(hkdf::HKDF_SHA256, auth).extract(shared);
    let ikm = derive::<32>(&auth_key, &[b"WebPush: info\0", receiver, sender])?;
    let prk = hkdf::Salt::new(hkdf::HKDF_SHA256, salt).extract(&ikm);
    let key = derive::<16>(&prk, &[b"Content-Encoding: aes128gcm\0"])?;
    let nonce = derive::<12>(&prk, &[b"Content-Encoding: nonce\0"])?;
    Some((
        LessSafeKey::new(UnboundKey::new(&aead::AES_128_GCM, &key).ok()?),
        Nonce::assume_unique_for_key(nonce),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::{ECDSA_P256_SHA256_FIXED, UnparsedPublicKey};

    fn fixture() -> Value {
        json!({"endpoint":"https://web.push.apple.com/test",
            "keys":{"p256dh":Identity::load(&B64.encode([1;32])).unwrap().public, "auth":B64.encode([3;16])}})
    }

    #[test]
    fn only_canonical_provider_subscriptions_with_curve_points_are_valid() {
        let mut input = fixture();
        assert_eq!(
            Device::parse(&input).unwrap().fingerprint(),
            "90d37512e1bde26e8ade5c5d1951397aed775b20bc437f4c9e0293652d4c83e0"
        );
        input["owner"] = "someone-else".into();
        for bad in [
            "https://127.0.0.1:4310/",
            "https://web.push.apple.com:8443/device",
            "http://web.push.apple.com/test",
            "https://web.push.apple.com@localhost/test",
            "https://web.push.apple.com:443/test",
            "https://web.push.apple.com.attacker.example/test",
            "https://fcm.googleapis.com/wp/",
            "https://fcm.googleapis.com/send/1",
            "https://fcm.googleapis.com/wp/../elsewhere",
            "https://updates.push.services.mozilla.com/x",
        ] {
            input["endpoint"] = bad.into();
            assert!(Device::parse(&input).is_none(), "{bad}");
        }
        for valid in [
            "https://web.push.apple.com/device-token",
            "https://fcm.googleapis.com/wp/a",
            "https://fcm.googleapis.com/fcm/send/abc:def",
            "https://updates.push.services.mozilla.com/wpush/v2/test",
        ] {
            input["endpoint"] = valid.into();
            let device = Device::parse(&input).unwrap();
            assert_eq!(device.endpoint.as_str(), valid);
            assert_eq!(B64.encode(device.receiver), input["keys"]["p256dh"]);
            assert_eq!(B64.encode(device.auth), input["keys"]["auth"]);
        }
        input["keys"]["auth"] = "abc".into();
        assert!(Device::parse(&input).is_none());
        let mut input = fixture();
        let mut invalid_point = [0; 65];
        invalid_point[0] = 4;
        input["keys"]["p256dh"] = B64.encode(invalid_point).into();
        assert!(Device::parse(&input).is_none());
    }

    #[test]
    fn web_push_encryption_matches_existing_http_ece() {
        // Generated offline with http_ece.encrypt("join") using receiver
        // [1;32], sender [2;32], authentication [3;16], salt [4;16].
        let device = Device::parse(&fixture()).unwrap();
        let expected=B64.decode("BAQEBAQEBAQEBAQEBAQEBAAAEABBBFUPRxAD89-Xw99QaseX9nIfsaH7e49vg9IkSYplyI4kE2CT1wEuUJpzcVy9CwCjzA_0tcAbP_oZarH7MnA2uOZ50V9PWVWq4xSHoFmQs9I-2bfswCY").unwrap();
        let shared = B64
            .decode("60WaazDXDrTA3c006pbtWej40YQ8It2JWrYDqhPZqB0")
            .unwrap();
        let (cipher, nonce) = keys(
            &shared,
            &device.auth,
            &expected[..16],
            &device.receiver,
            &expected[21..86],
        )
        .unwrap();
        let mut record = b"join\x02".to_vec();
        cipher
            .seal_in_place_append_tag(nonce, Aad::empty(), &mut record)
            .unwrap();
        assert_eq!(record, &expected[86..]);
        let encrypted = device.encrypt(b"join".to_vec()).unwrap();
        assert_eq!(&encrypted[16..21], &expected[16..21]);
        assert_eq!(encrypted.len(), expected.len());
        assert_ne!(encrypted, device.encrypt(b"join".to_vec()).unwrap());
    }

    #[test]
    fn signed_claims_are_scoped_to_origin_and_expire() {
        let id = Identity::load(&B64.encode([1; 32])).unwrap();
        let device = Device::parse(&fixture()).unwrap();
        let auth = id
            .authorization("https://game.example", &device.endpoint, 2_000)
            .unwrap();
        let (jwt, key) = auth
            .strip_prefix("vapid t=")
            .unwrap()
            .split_once(", k=")
            .unwrap();
        let (data, signature) = jwt.rsplit_once('.').unwrap();
        let claims = B64.decode(data.split_once('.').unwrap().1).unwrap();
        assert_eq!(
            serde_json::from_slice::<Value>(&claims).unwrap(),
            json!({"exp":43202,"sub":"https://game.example","aud":"https://web.push.apple.com"})
        );
        UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, B64.decode(key).unwrap())
            .verify(data.as_bytes(), &B64.decode(signature).unwrap())
            .unwrap();
    }
}
