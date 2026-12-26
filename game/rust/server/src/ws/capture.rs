//! Exercise normal socket queues and backpressure without a TCP listener.
use super::*;
use serde_json::{Value, json};

pub(crate) struct Capture {
    sockets: Arc<Sockets>,
    id: u32,
    output: mpsc::UnboundedReceiver<Outbound>,
}

impl Sockets {
    // Native replicas normally run in separate processes. Reserve disjoint
    // ranges when several listeners share the test process's peer registry.
    pub(crate) fn listener(public: bool) -> Self {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(1 << 24);
        let mut sockets = Self::new(public);
        sockets.state.get_mut().unwrap().next = NEXT.fetch_add(4096, Ordering::Relaxed);
        sockets
    }

    pub(crate) fn capture(self: &Arc<Self>, id: u32) -> Capture {
        let (outgoing, output) = mpsc::unbounded_channel();
        let peer = Peer {
            hello: None,
            handoff: Handoff::Legacy,
            restart: None,
            #[cfg(feature = "native-metrics")]
            prior: None,
            #[cfg(feature = "native-metrics")]
            trace: None,
            outgoing,
            abort: None,
            closing: false,
            buffered: Arc::new(Semaphore::new(PER_SOCKET)),
        };
        assert!(self.state.lock().unwrap().peers.insert(id, peer).is_none());
        Capture {
            sockets: self.clone(),
            id,
            output,
        }
    }
}

impl Capture {
    pub(crate) async fn next(&mut self) -> Value {
        let mut frame = self
            .output
            .recv()
            .await
            .expect("socket exited without a close frame");
        if matches!(frame, Outbound::Resumed) {
            frame = self.output.recv().await.expect("missing greeting");
        }
        match frame {
            Outbound::Resumed => panic!("duplicate resume"),
            Outbound::Text(data, ..) => serde_json::from_slice(&data).unwrap(),
            Outbound::Close(frame) => {
                json!({"close":u16::from(frame.code),"reason":frame.reason.to_string()})
            }
        }
    }
}

impl Drop for Capture {
    fn drop(&mut self) {
        self.sockets.state.lock().unwrap().peers.remove(&self.id);
    }
}
