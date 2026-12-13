//! Writes HIP's environment-selected trace from the same measured records as the chunk API.

use crate::profiler_ext::{self, ApiRecord, GpuRecord};
use std::collections::HashSet;
use std::ffi::{CStr, OsString, c_char};
use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const CPU_PID: u64 = 1024;

static OUTPUT: OnceLock<Option<Mutex<Output>>> = OnceLock::new();

pub(super) fn activate() {
    OUTPUT.get_or_init(|| {
        let raw = std::env::var_os("GPU_CLR_PROFILE_OUTPUT")?;
        if raw.is_empty() {
            return None;
        }
        let mut name = raw.into_vec();
        let dot = name.iter().rposition(|b| *b == b'.').unwrap_or(name.len());
        name.splice(dot..dot, format!("_{}", std::process::id()).bytes());
        let path = PathBuf::from(OsString::from_vec(name));
        if let Err(status) = profiler_ext::enable(true) {
            eprintln!("[zlocm] HIP profiling could not start ({status}) for {}", path.display());
            return None;
        }
        Some(Mutex::new(Output { path, writer: None, base: profiler_ext::now(), failed: false }))
    });
}

pub(super) fn append(rows: &[ApiRecord]) {
    output(|writer| writer.rows(rows));
}

pub(super) fn finish() {
    output(|writer| {
        if !writer.perfetto {
            writer.file.write_all(b"\n],\"displayTimeUnit\":\"ns\"}\n")?;
        }
        writer.file.flush()
    });
}

fn output(operation: impl FnOnce(&mut Writer) -> io::Result<()>) {
    let Some(mutex) = OUTPUT.get().and_then(Option::as_ref) else { return };
    let mut output = mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if output.failed {
        return;
    }
    let result = if let Some(writer) = output.writer.as_mut() {
        operation(writer)
    } else {
        Writer::new(&output.path, output.base).and_then(|mut writer| {
            let result = operation(&mut writer);
            output.writer = Some(writer);
            result
        })
    };
    if let Err(error) = result {
        output.failed = true;
        eprintln!("[zlocm] HIP profiling could not write {}: {error}", output.path.display());
    }
}

struct Output {
    path: PathBuf,
    writer: Option<Writer>,
    base: u64,
    failed: bool,
}

#[derive(Clone, Copy)]
struct Event<'a> {
    pid: u64,
    tid: u64,
    start: u64,
    end: u64,
    category: &'static str,
    name: &'a str,
    correlation: u32,
    bytes: u64,
}

struct Writer {
    file: BufWriter<File>,
    base: u64,
    perfetto: bool,
    needs_comma: bool,
    lanes: HashSet<(u64, u64)>,
}

impl Writer {
    fn new(path: &Path, base: u64) -> io::Result<Self> {
        let perfetto = path.as_os_str().as_bytes().ends_with(b".pftrace");
        let mut file = BufWriter::new(File::create(path)?);
        if !perfetto {
            file.write_all(b"{\"traceEvents\":[")?;
        }
        Ok(Self { file, base, perfetto, needs_comma: false, lanes: HashSet::new() })
    }

    fn rows(&mut self, rows: &[ApiRecord]) -> io::Result<()> {
        for row in rows {
            if row.api_name == 0 || row.end_ns < row.start_ns {
                continue;
            }
            // SAFETY: the chunk's API names and GPU payloads stay alive for this call.
            let name = unsafe { CStr::from_ptr(row.api_name as *const c_char) }.to_string_lossy();
            self.event(Event {
                pid: CPU_PID,
                tid: row.thread_id,
                start: row.start_ns,
                end: row.end_ns,
                category: "HIP",
                name: &name,
                correlation: row.chunk_id,
                bytes: row.size,
            })?;
            let mut gpu = Some(&row.gpu);
            for _ in 0..row.gpu.gpu_op_count {
                let Some(activity) = gpu else { break };
                if activity.begin_ns != 0 && activity.end_ns >= activity.begin_ns {
                    self.gpu(row.chunk_id, activity)?;
                }
                // SAFETY: next is either zero or points to another activity owned by this chunk.
                gpu = unsafe { (activity.next as *const GpuRecord).as_ref() };
            }
        }
        Ok(())
    }

    fn gpu(&mut self, correlation: u32, record: &GpuRecord) -> io::Result<()> {
        let op = record.flags & 7;
        let name = match op {
            0 if record.detail != 0 => {
                // SAFETY: a nonzero kernel name address points into the owning chunk.
                unsafe { CStr::from_ptr(record.detail as *const c_char) }.to_string_lossy()
            }
            0 => "Dispatch".into(),
            1 => copy_name((record.flags >> 4) & 15).into(),
            _ => "Barrier".into(),
        };
        self.event(Event {
            pid: (record.flags >> 16) & 0xffff,
            tid: 1 + ((record.flags >> 32) & 0xffff),
            start: record.begin_ns,
            end: record.end_ns,
            category: "GPU",
            name: &name,
            correlation,
            bytes: if op == 1 { record.detail } else { 0 },
        })
    }

    fn event(&mut self, event: Event<'_>) -> io::Result<()> {
        let lane = (event.pid, event.tid);
        if self.lanes.insert(lane) {
            self.track(event)?;
        }
        if self.perfetto {
            return self.slice(event);
        }
        self.separator()?;
        self.file.write_all(b"{\"name\":")?;
        json_string(&mut self.file, event.name)?;
        let ts = event.start.saturating_sub(self.base);
        let dur = event.end - event.start;
        write!(
            self.file,
            r#","cat":"{}","ph":"X","pid":{},"tid":{},"ts":{}.{:03},"dur":{}.{:03},"args":{{"correlation":{}"#,
            event.category,
            event.pid,
            event.tid,
            ts / 1000,
            ts % 1000,
            dur / 1000,
            dur % 1000,
            event.correlation,
        )?;
        if event.bytes != 0 {
            write!(self.file, r#","bytes":{}"#, event.bytes)?;
        }
        self.file.write_all(b"}}")
    }

    fn separator(&mut self) -> io::Result<()> {
        if self.needs_comma {
            self.file.write_all(b",\n")
        } else {
            self.needs_comma = true;
            Ok(())
        }
    }

    fn track(&mut self, event: Event<'_>) -> io::Result<()> {
        let cpu = event.pid == CPU_PID;
        let name = if cpu {
            format!("HIP thread {}", event.tid)
        } else {
            format!("GPU {} stream {}", event.pid, event.tid - 1)
        };
        if !self.perfetto {
            self.separator()?;
            write!(
                self.file,
                r#"{{"name":"thread_name","ph":"M","pid":{},"tid":{},"args":{{"name":"{}"}}}}"#,
                event.pid, event.tid, name
            )?;
            return Ok(());
        }
        let mut descriptor = Proto::default();
        descriptor.number(1, event.track());
        descriptor.bytes(2, name.as_bytes());
        let mut packet = Proto::default();
        packet.bytes(60, &descriptor.0); // TrackDescriptor.
        self.packet(packet)
    }

    fn slice(&mut self, event: Event<'_>) -> io::Result<()> {
        let mut start = Proto::default();
        start.number(9, 1); // TYPE_SLICE_BEGIN.
        start.number(11, event.track());
        start.bytes(22, event.category.as_bytes());
        start.bytes(23, event.name.as_bytes());
        for (key, value) in [(b"correlation".as_slice(), event.correlation.into()), (b"bytes".as_slice(), event.bytes)]
        {
            if value != 0 || key == b"correlation" {
                let mut annotation = Proto::default();
                annotation.bytes(10, key); // DebugAnnotation.name.
                annotation.number(3, value); // DebugAnnotation.uint_value.
                start.bytes(4, &annotation.0);
            }
        }
        self.slice_packet(event.start, start)?;
        let mut end = Proto::default();
        end.number(9, 2); // TYPE_SLICE_END.
        end.number(11, event.track());
        self.slice_packet(event.end, end)
    }

    fn slice_packet(&mut self, time: u64, event: Proto) -> io::Result<()> {
        let mut packet = Proto::default();
        packet.number(8, time.saturating_sub(self.base)); // TracePacket.timestamp.
        packet.number(10, 1); // TracePacket.trusted_packet_sequence_id.
        packet.bytes(11, &event.0); // TracePacket.track_event.
        self.packet(packet)
    }

    fn packet(&mut self, packet: Proto) -> io::Result<()> {
        let mut trace = Proto::default();
        trace.bytes(1, &packet.0); // Trace.packet.
        self.file.write_all(&trace.0)
    }
}

impl Event<'_> {
    fn track(self) -> u64 {
        if self.pid == CPU_PID { (1 << 63) | self.tid } else { (self.pid << 32) | self.tid }
    }
}

#[derive(Default)]
struct Proto(Vec<u8>);

impl Proto {
    fn varint(&mut self, mut value: u64) {
        while value >= 128 {
            self.0.push(value as u8 | 128);
            value >>= 7;
        }
        self.0.push(value as u8);
    }

    fn number(&mut self, field: u64, value: u64) {
        self.varint(field << 3);
        self.varint(value);
    }

    fn bytes(&mut self, field: u64, bytes: &[u8]) {
        self.varint((field << 3) | 2);
        self.varint(bytes.len() as u64);
        self.0.extend_from_slice(bytes);
    }
}

fn json_string(out: &mut impl Write, value: &str) -> io::Result<()> {
    out.write_all(b"\"")?;
    for c in value.chars() {
        match c {
            '"' => out.write_all(br#"\""#)?,
            '\\' => out.write_all(br"\\")?,
            '\0'..='\u{1f}' => write!(out, "\\u{:04x}", c as u32)?,
            c => write!(out, "{c}")?,
        }
    }
    out.write_all(b"\"")
}

fn copy_name(direction: u64) -> &'static str {
    match direction {
        1 => "H2D",
        2 => "H2D_Rect",
        3 => "H2D_Image",
        4 => "D2H",
        5 => "D2H_Rect",
        6 => "D2H_Image",
        7 => "D2D",
        8 => "D2D_Rect",
        9 => "D2D_Image",
        10 => "BufferToImage",
        11 => "ImageToBuffer",
        12 => "Fill",
        13 => "Batch_Copy",
        _ => "Copy",
    }
}
