//! Optional local extension. Only the seat observation crosses this boundary.
//! The installed library is immutable for the lifetime of the game process.
use super::UNAVAILABLE;
use std::io;
use trace7_ai::{Context, Memory};
use trace7_live::manual::observation::Observation;

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Choice {
    index: usize,
    history: String,
}

#[cfg(target_os = "linux")]
mod linux {
    use super::*;
    use std::{
        ffi::{CString, c_void},
        os::unix::ffi::OsStrExt,
        path::PathBuf,
        ptr::NonNull,
        sync::OnceLock,
    };

    type Open = unsafe extern "C" fn(*const u8, usize) -> *mut c_void;
    type Decide = unsafe extern "C" fn(*const c_void, *const u8, usize, *mut u8, usize) -> usize;
    type Close = unsafe extern "C" fn(*mut c_void);

    struct Api {
        open: Open,
        decide: Decide,
        close: Close,
    }

    pub(super) fn path() -> PathBuf {
        if !crate::native::hosted()
            && let Some(p) = std::env::var_os("TRACE7_NEURAL_LIBRARY")
        {
            return PathBuf::from(p);
        }
        PathBuf::from("/usr/local/lib/trace7/opponent.so")
    }

    fn load() -> Option<Api> {
        let path = path();
        if !path.is_absolute() {
            return None;
        }
        let name = CString::new(path.as_os_str().as_bytes()).ok()?;
        // SAFETY: hosted builds only load the pinned library installed read-only
        // by the image builder. The three versioned C exports form one ABI.
        // Never unload the library while the process can hold function pointers.
        unsafe {
            let lib = libc::dlopen(name.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
            if lib.is_null() {
                return None;
            }
            let open = libc::dlsym(lib, c"trace7_open_v1".as_ptr());
            let decide = libc::dlsym(lib, c"trace7_choose_v1".as_ptr());
            let close = libc::dlsym(lib, c"trace7_close_v1".as_ptr());
            if open.is_null() || decide.is_null() || close.is_null() {
                libc::dlclose(lib);
                return None;
            }
            Some(Api {
                open: std::mem::transmute::<*mut c_void, Open>(open),
                decide: std::mem::transmute::<*mut c_void, Decide>(decide),
                close: std::mem::transmute::<*mut c_void, Close>(close),
            })
        }
    }

    pub(in crate::native) struct Worker {
        api: &'static Api,
        handle: NonNull<c_void>,
    }

    // SAFETY: v1 requires immutable, concurrently readable handles. The
    // owning Arc prevents close from racing a decision on any thread.
    unsafe impl Send for Worker {}
    unsafe impl Sync for Worker {}

    impl Worker {
        pub(in crate::native::neural) fn start(bytes: &[u8]) -> io::Result<Self> {
            static API: OnceLock<Option<Api>> = OnceLock::new();
            let api = API
                .get_or_init(load)
                .as_ref()
                .ok_or(io::ErrorKind::Unsupported)?;
            // SAFETY: the slice lasts through open. The library must copy any
            // retained data, returning one owned handle or null on rejection.
            let raw = unsafe { (api.open)(bytes.as_ptr(), bytes.len()) };
            let handle = NonNull::new(raw).ok_or(io::ErrorKind::InvalidData)?;
            Ok(Self { api, handle })
        }

        pub(super) fn exchange(&self, data: &[u8]) -> io::Result<Vec<u8>> {
            let mut out = vec![0u8; 512 * 1024];
            // SAFETY: the handle is alive, buffers are disjoint and valid for
            // this call. The trusted library may write at most out.len() bytes.
            let n = unsafe {
                (self.api.decide)(
                    self.handle.as_ptr(),
                    data.as_ptr(),
                    data.len(),
                    out.as_mut_ptr(),
                    out.len(),
                )
            };
            if n == 0 || n > out.len() {
                return Err(io::ErrorKind::InvalidData.into());
            }
            out.truncate(n);
            Ok(out)
        }
    }
    impl Drop for Worker {
        fn drop(&mut self) {
            // SAFETY: the last owner releases the handle with its creating API.
            unsafe { (self.api.close)(self.handle.as_ptr()) }
        }
    }
}
#[cfg(target_os = "linux")]
pub(in crate::native) use linux::Worker;

#[cfg(not(target_os = "linux"))]
pub(in crate::native) struct Worker;

pub(super) fn configured() -> bool {
    #[cfg(target_os = "linux")]
    {
        linux::path().is_file()
    }
    #[cfg(not(target_os = "linux"))]
    {
        false
    }
}

impl Worker {
    // A library can open its weights yet reject every new observation. Exercise
    // both seats through the live wire before advertising this worker. Neither
    // the deal nor its policy history is shared with any match.
    pub(super) fn check_opening(&self) -> Result<(), String> {
        use crate::native::rooms::deck::preset;
        use trace7_command::Side::{Corp, Runner};
        use trace7_live::manual::{ManualMatch, Pair, Side};

        let corp = preset("starter-corp", Corp).map_err(|_| UNAVAILABLE)?;
        let runner = preset("starter-runner", Runner).map_err(|_| UNAVAILABLE)?;
        let pair = Pair::new(corp.registration, runner.registration)?;
        let mut game = ManualMatch::from_pair("neural-probe", pair)?;
        let g = game.trusted_game();
        let players = [&g.corp, &g.runner];
        let identities = players.map(|p| Some(p.identity.id.name()));
        // The starter opening has all registered copies in hand or deck.
        let [corp, runner] = players.map(|p| {
            let mut list = trace7_ai::List::new();
            for piece in p.deck.iter().chain(&p.hand) {
                *list.entry(piece.id).or_default() += 1;
            }
            list
        });
        for (side, own, opponent) in [(Side::Corp, &corp, &runner), (Side::Runner, &runner, &corp)]
        {
            let view = game.observation(side)?;
            let ctx = Context {
                practice: true,
                own: Some(own),
                opponent: Some(opponent),
                ..Default::default()
            };
            let (index, _) = self.decide(&view, &Memory::default(), ctx, identities)?;
            game.apply(side, game.revision(), index)?;
        }
        Ok(())
    }

    #[cfg(not(target_os = "linux"))]
    pub(super) fn start(_: &[u8]) -> io::Result<Self> {
        Err(io::ErrorKind::Unsupported.into())
    }
    #[cfg(not(target_os = "linux"))]
    fn exchange(&self, _: &[u8]) -> io::Result<Vec<u8>> {
        Err(io::ErrorKind::Unsupported.into())
    }

    pub(in crate::native) fn decide(
        &self,
        view: &Observation,
        saved: &Memory,
        ctx: Context<'_>,
        identities: [Option<&str>; 2],
    ) -> Result<(usize, Memory), String> {
        #[derive(serde::Serialize)]
        struct Request<'a> {
            view: &'a Observation,
            history: &'a str,
            own: &'a trace7_ai::List,
            opponent: &'a trace7_ai::List,
            identities: [&'a str; 2],
            roll: Option<f64>,
        }
        if !ctx.practice || view.mission.is_some() || view.heist.is_some() {
            return Err(UNAVAILABLE.into());
        }
        let [Some(corp), Some(runner)] = identities else {
            return Err(UNAVAILABLE.into());
        };
        let next = saved
            .external_decision(view, |menu, history| {
                let frame = serde_json::to_vec(&Request {
                    view: menu,
                    history,
                    own: ctx.own.ok_or(UNAVAILABLE)?,
                    opponent: ctx.opponent.ok_or(UNAVAILABLE)?,
                    identities: [corp, runner],
                    roll: ctx.roll,
                })
                .map_err(|_| UNAVAILABLE)?;
                if frame.len() > 8 * 1024 * 1024 {
                    return Err(UNAVAILABLE.into());
                }
                let bytes = self.exchange(&frame).map_err(|_| UNAVAILABLE)?;
                let reply: Choice = serde_json::from_slice(&bytes).map_err(|_| UNAVAILABLE)?;
                Ok((reply.index, reply.history))
            })
            .map_err(|_| UNAVAILABLE)?;
        Ok((next.index, next.memory))
    }
}
