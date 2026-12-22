//! Paired in-memory storage benchmark. Each sample traverses the entire
//! corpus in capture order, with fresh cursors at every game boundary.
use std::{
    env,
    fs::{self, OpenOptions},
    hint::black_box,
    io::Write,
    ops::Range,
    path::PathBuf,
    time::Instant,
};
use trace7_archive::{Branch, MatchHistory, Viewer};
use trace7_record::{Codec, Writer};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const HEADER: usize = 12;
const USAGE: &str = "trace7-storage-bench DIR [samples=9]\nDIR must be private and contain inputs.raw and v3.bin. Output files must not already exist.";

struct Row {
    rev: i32,
    parent: i32,
    frame: Range<usize>,
}

struct Recording {
    data: Vec<u8>,
    rows: Vec<Row>,
}

impl Recording {
    fn parse(data: Vec<u8>) -> Result<Self> {
        let mut rows = Vec::new();
        let mut last = -1;
        let mut at = 0;
        while at < data.len() {
            let header = data[at..]
                .first_chunk::<HEADER>()
                .ok_or("truncated header")?;
            let rev = i32::from_le_bytes(header[..4].try_into()?);
            let parent = i32::from_le_bytes(header[4..8].try_into()?);
            let len = u32::from_le_bytes(header[8..].try_into()?) as usize;
            at += HEADER;
            if len == 0
                || len > data.len() - at
                || rev <= parent
                || if parent == -1 {
                    rev != 0
                } else {
                    parent != last
                }
            {
                return Err(format!("invalid frame at row {}", rows.len()).into());
            }
            rows.push(Row {
                rev,
                parent,
                frame: at..at + len,
            });
            at += len;
            last = rev;
        }
        if rows.is_empty() {
            return Err("empty corpus".into());
        }
        Ok(Self { data, rows })
    }

    fn payload(&self) -> usize {
        self.data.len() - self.rows.len() * HEADER
    }

    fn encode(
        &self,
        codec: Codec,
        scratch: &mut [u8],
        mut emit: impl FnMut(&Row, &[u8]),
    ) -> Result<()> {
        let mut writer = Writer::with_codec(codec);
        let mut prior = &[][..];
        for row in &self.rows {
            let input = &self.data[row.frame.clone()];
            if row.parent == -1 {
                prior = &[];
            }
            let n = writer
                .encode(prior, input, scratch)
                .ok_or_else(|| format!("encode failed at revision {}", row.rev))?;
            emit(row, black_box(&scratch[..n]));
            prior = input;
        }
        Ok(())
    }

    fn verify(&self, input: &Recording) -> Result<()> {
        if self.rows.len() != input.rows.len() {
            return Err("different row counts".into());
        }
        let mut history = MatchHistory::new();
        for (row, raw) in self.rows.iter().zip(&input.rows) {
            if (row.rev, row.parent) != (raw.rev, raw.parent) {
                return Err("different branch links".into());
            }
            if row.parent == -1 {
                history = MatchHistory::new();
            }
            history.push(row.rev, row.parent, &self.data[row.frame.clone()])?;
        }
        Ok(())
    }

    fn read(&self, open: fn() -> Branch, mut emit: impl FnMut(&[u8]) -> Result<()>) -> Result<()> {
        for game in self.rows.chunk_by(|_, b| b.parent != -1) {
            let mut branch = open();
            // Match the unyielded nativeArchive.ts batch size for all codecs.
            for batch in game.chunks(64) {
                let end = batch.last().unwrap().frame.end;
                let last = end == game.last().unwrap().frame.end;
                let input = &self.data[batch[0].frame.start - HEADER..end];
                emit(black_box(branch.batch(input, last)?))?;
            }
        }
        Ok(())
    }
}

// Preserve rows, projected board pool and verified count byte for byte.
// Only the two trailing microsecond counters may differ.
fn stable(reply: &[u8]) -> &[u8] {
    reply
        .rsplitn(3, |&b| b == b',')
        .nth(2)
        .expect("invalid Branch response")
}

const READERS: [fn() -> Branch; 2] = [Branch::recovery, || Branch::playback(Viewer::Corp)];
const FORMATS: [(&str, Option<Codec>); 9] = [
    ("v3.bin", None),
    ("rust-v3.bin", Some(Codec::Json)),
    ("json-fast.bin", Some(Codec::JsonFast)),
    ("packed.bin", Some(Codec::CborRaw)),
    ("packed-fast.bin", Some(Codec::CborFast)),
    ("packed-default.bin", Some(Codec::Cbor)),
    ("native.bin", Some(Codec::PostcardRaw)),
    ("native-fast.bin", Some(Codec::PostcardFast)),
    ("native-default.bin", Some(Codec::Postcard)),
];

fn verify(raw: &Recording, runs: &[Recording]) -> Result<()> {
    for run in runs {
        run.verify(raw)?;
    }
    let mut mixed = Vec::new();
    for i in 0..raw.rows.len() {
        let run = &runs[i % runs.len()];
        let frame = &run.rows[i].frame;
        mixed.extend_from_slice(&run.data[frame.start - HEADER..frame.end]);
    }
    let mixed = Recording::parse(mixed)?;
    mixed.verify(raw)?;
    for open in READERS.into_iter().chain([
        (|| Branch::playback(Viewer::Runner)) as fn() -> Branch,
        || Branch::playback(Viewer::Spectator),
    ]) {
        let mut reference = Vec::new();
        runs[0].read(open, |bytes| {
            reference.push(stable(bytes).to_vec());
            Ok(())
        })?;
        for run in runs[1..].iter().chain([&mixed]) {
            let mut expected = reference.iter();
            run.read(open, |bytes| {
                if expected.next().map(Vec::as_slice) != Some(stable(bytes)) {
                    return Err("branch response differs from TypeScript recording".into());
                }
                Ok(())
            })?;
            if expected.next().is_some() {
                return Err("missing branch response".into());
            }
        }
    }
    Ok(())
}

fn percentiles(times: &mut [f64]) -> String {
    if times.is_empty() {
        return "-".into();
    }
    times.sort_unstable_by(f64::total_cmp);
    let p = |n: usize| times[(times.len() * n).div_ceil(100) - 1];
    format!("{:.2}/{:.2}", p(50), p(95))
}

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let dir = PathBuf::from(args.next().ok_or(USAGE)?);
    if dir.as_os_str() == "--help" {
        println!("{USAGE}");
        return Ok(());
    }
    let samples = args
        .next()
        .map_or(Ok(9), |n| n.to_string_lossy().parse::<usize>())?;
    if samples == 0 || args.next().is_some() {
        return Err(USAGE.into());
    }
    let raw = Recording::parse(fs::read(dir.join("inputs.raw"))?)?;
    let mut scratch = vec![0; 1024 * 1024];
    let mut runs = vec![Recording::parse(fs::read(dir.join("v3.bin"))?)?];
    // The initial writes and verification also warm each code path.
    for &(name, codec) in &FORMATS[1..] {
        let mut bytes = Vec::new();
        raw.encode(codec.unwrap(), &mut scratch, |row, frame| {
            bytes.extend_from_slice(&row.rev.to_le_bytes());
            bytes.extend_from_slice(&row.parent.to_le_bytes());
            bytes.extend_from_slice(&(frame.len() as u32).to_le_bytes());
            bytes.extend_from_slice(frame);
        })?;
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        options.open(dir.join(name))?.write_all(&bytes)?;
        runs.push(Recording::parse(bytes)?);
    }
    verify(&raw, &runs)?;
    let count = raw.rows.len();
    let games = raw.rows.iter().filter(|r| r.parent == -1).count();
    println!(
        "Verified {games} games, {count} positions, {} input bytes, {} framed bytes, including mixed branches",
        raw.payload(),
        raw.data.len()
    );
    let mut times = vec![[Vec::new(), Vec::new(), Vec::new()]; runs.len()];
    for round in 0..samples {
        for offset in 0..runs.len() {
            let i = (round + offset) % runs.len();
            let elapsed = |start: Instant| start.elapsed().as_secs_f64() * 1e6 / count as f64;
            if let Some(codec) = FORMATS[i].1 {
                let start = Instant::now();
                raw.encode(codec, &mut scratch, |_, _| {})?;
                times[i][0].push(elapsed(start));
            }
            for (j, open) in READERS.into_iter().enumerate() {
                let start = Instant::now();
                runs[i].read(open, |_| Ok(()))?;
                times[i][j + 1].push(elapsed(start));
            }
        }
    }
    println!(
        "p50/p95 µs per position, {samples} samples\nfile\tpayload_bytes\tframed_bytes\tencode\trecover\tcorp_playback"
    );
    for (i, run) in runs.iter().enumerate() {
        let [encode, recover, play] = times[i].each_mut().map(|v| percentiles(v));
        println!(
            "{}\t{}\t{}\t{encode}\t{recover}\t{play}",
            FORMATS[i].0,
            run.payload(),
            run.data.len()
        );
    }
    Ok(())
}
