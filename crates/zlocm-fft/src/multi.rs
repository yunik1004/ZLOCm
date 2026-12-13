//! rocFFT's optimized multi-device plan (`rocfft_plan_t::BuildOptMultiDevicePlan`,
//! projects/rocfft/library/src/plan.cpp:2629-2925 of ROCm 7.2.4), run on each brick's device: a complex transform
//! out of place whose input and output fields each leave at least one dimension whole is a sequence of items, each
//! on one device, ordered by their antecedents. The dimensions whole in every input brick are transformed there
//! (`C2CField`), the data is transposed between devices so that a split dimension becomes whole (`GlobalTranspose`:
//! each intersection of an input and an output brick is packed on the input's device, copied to the output's and
//! unpacked there, `GlobalTransposeP2P`), and so on until the output field's whole dimensions are transformed in
//! the user's output bricks. Each one-dimensional transform of a brick is a cuFFT plan of that dimension batched
//! over the brick's longest other dimension (dimensions nested in memory merged first), enqueued once per index of
//! the rest. Temporary buffers are leased and returned as rocFFT's `TempBufferLease` does and allocated when the
//! plan is made, with a stream, an event and a cuFFT work area per device; an execution waits for the program's
//! stream, runs each item on its device's stream after its antecedents (events across devices), joins the
//! program's stream to every device's, and returns once the transform is done, as rocFFT's `Execute` waits for
//! its items (unless the program's stream is being captured). The same items and execution run the gather and
//! scatter of fields around one transform on the plan's device (`Graph::fields`), for plans with fields that rocFFT
//! does not build its multi-device plan of.

use crate::cufft;
use crate::device::{self, Scope};
use crate::transform::{Brick, KSide, launch_copy, real_bytes};
use std::collections::BTreeMap;
use std::ffi::c_int;
use std::sync::Arc;
use zlocm_cuda::{CUevent, CUstream, driver};
use zlocm_fft_sys::rocfft_status_e::*;

type Status = crate::transform::Status;

/// A buffer an item reads or writes: the user's input or output brick of an index, or a temporary buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Buf {
    In(usize),
    Out(usize),
    Temp(usize),
}

/// An element of a buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Loc {
    pub buf: Buf,
    pub offset: usize,
}

/// What an item does.
#[derive(Clone, Debug)]
pub enum Op {
    /// Copies `length` elements (fastest first, four dimensions) between two layouts on the item's device
    /// (rocFFT's `transpose_brick`); real values when `real`, else complex ones.
    Copy { src: Loc, src_stride: [usize; 4], dst: Loc, dst_stride: [usize; 4], length: [usize; 4], real: bool },
    /// Copies `elems` contiguous elements (real values when `real`) to another device (rocFFT's
    /// `CommPointToPoint`).
    Send { src: Loc, dst: Loc, elems: usize, real: bool },
    /// The transform of a plan whose fields are gathered and scattered around it (`Graph::fields`), run by the
    /// execution's caller on the item's device.
    Transform,
    /// Transforms dimension `dim` of a brick of `length` and `stride` (rocFFT's `C2CBrickOneDimension`), from `src`
    /// into `dst` of the same layout; `store` takes the plan's scale on the way out.
    Fft { length: Vec<usize>, stride: Vec<usize>, dim: usize, src: Loc, dst: Loc, store: bool },
}

/// An item of the plan: an operation on a device after its antecedents.
#[derive(Clone, Debug)]
pub struct Item {
    pub device: c_int,
    pub op: Op,
    pub after: Vec<usize>,
}

/// rocFFT's temporary buffers: per device, each leased by one item at a time and as large as its largest lease.
#[derive(Default, Debug)]
pub struct Pool {
    /// Device and bytes of each buffer.
    pub bufs: Vec<(c_int, usize)>,
    free: Vec<usize>,
}

impl Pool {
    /// A buffer of `bytes` on `device`: a free one of the device's, grown if needed, else a new one.
    fn lease(&mut self, device: c_int, bytes: usize) -> usize {
        if let Some(k) = self.free.iter().position(|&b| self.bufs[b].0 == device) {
            let b = self.free.remove(k);
            self.bufs[b].1 = self.bufs[b].1.max(bytes);
            return b;
        }
        self.bufs.push((device, bytes));
        self.bufs.len() - 1
    }

    fn release(&mut self, bufs: &[usize]) {
        self.free.extend_from_slice(bufs);
    }
}

/// The plan's items, built from the fields as rocFFT builds them.
#[derive(Debug, Default)]
pub struct Graph {
    pub items: Vec<Item>,
    pub pool: Pool,
}

/// Elements of `length`.
fn count(length: &[usize]) -> usize {
    length.iter().product()
}

/// Strides of `length` packed, fastest first (`contiguous_strides`).
fn contiguous(length: &[usize]) -> Vec<usize> {
    let mut s = Vec::with_capacity(length.len());
    let mut d = 1;
    for l in length {
        s.push(d);
        d *= l;
    }
    s
}

/// Whether dimension `dim` is split up across the field's bricks (`DimensionSplitInField`).
fn split(length: usize, dim: usize, bricks: &[Brick]) -> bool {
    bricks.iter().any(|b| b.length()[dim] != length)
}

/// rocFFT's `MakeFieldDimContiguous`: the bricks of `field` (same devices) covering `length` with `dim` whole, split
/// along the last other dimension at least as long as there are bricks.
fn make_dim_contiguous(field: &[Brick], length: &[usize], dim: usize) -> Result<Vec<Brick>, Status> {
    let n = field.len();
    let split = (0..length.len()).rfind(|&d| d != dim && length[d] >= n).ok_or(rocfft_status_failure)?;
    Ok(field
        .iter()
        .enumerate()
        .map(|(i, b)| {
            let mut lower = vec![0; length.len()];
            let mut upper = length.to_vec();
            lower[split] = length[split] / n * i;
            upper[split] = if i == n - 1 { length[split] } else { length[split] / n * (i + 1) };
            let blen: Vec<usize> = lower.iter().zip(&upper).map(|(l, u)| u - l).collect();
            let mut stride = vec![0; length.len()];
            let mut dist = 1;
            stride[dim] = dist;
            dist *= blen[dim];
            stride[split] = dist;
            dist *= blen[split];
            for s in 0..length.len() {
                if s != dim && s != split {
                    stride[s] = dist;
                    dist *= blen[s];
                }
            }
            Brick { lower, upper, stride, device: b.device }
        })
        .collect())
}

/// Elements of a buffer laid out by `stride` holding `length`: the larger of its count and its extent.
fn room(length: &[usize], stride: &[usize]) -> usize {
    let extent: usize = length.iter().zip(stride).map(|(l, s)| l.saturating_sub(1) * s).sum::<usize>() + 1;
    extent.max(count(length))
}

impl Graph {
    fn add(&mut self, device: c_int, op: Op, after: Vec<usize>) -> usize {
        self.items.push(Item { device, op, after });
        self.items.len() - 1
    }

    /// rocFFT's `C2CField`: each brick's `dims` transformed in turn from `input` into `output`, the last with the
    /// store operations when asked; returns each brick's last item.
    fn c2c_field(
        &mut self,
        field: &[Brick],
        dims: &[usize],
        input: &[Loc],
        output: &[Loc],
        after: &[Vec<usize>],
        store: bool,
    ) -> Vec<Vec<usize>> {
        field
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let mut before = after[i].clone();
                let mut src = input[i];
                for (k, &dim) in dims.iter().enumerate() {
                    let op = Op::Fft {
                        length: b.length(),
                        stride: b.stride.clone(),
                        dim,
                        src,
                        dst: output[i],
                        store: store && k == dims.len() - 1,
                    };
                    before = vec![self.add(b.device, op, before)];
                    src = output[i];
                }
                before
            })
            .collect()
    }

    /// rocFFT's `GlobalTransposeP2P`: every intersection of an input and an output brick packed on the input's
    /// device, sent to the output's and unpacked into the output brick; returns each output brick's items.
    fn transpose(
        &mut self,
        elem: usize,
        from: &[Brick],
        to: &[Brick],
        input: &[Loc],
        output: &[Loc],
        after: &[Vec<usize>],
    ) -> Vec<Vec<usize>> {
        let mut done = vec![Vec::new(); to.len()];
        let mut leased = Vec::new();
        for (i, ib) in from.iter().enumerate() {
            for (o, ob) in to.iter().enumerate() {
                let mut x = ib.intersect(ob);
                if x.count() == 0 {
                    continue;
                }
                let length = x.length();
                x.stride = contiguous(&length);
                let n = count(&length);
                let pack = self.pool.lease(ib.device, n * elem);
                let recv = self.pool.lease(ob.device, n * elem);
                leased.extend([pack, recv]);
                let rel = |b: &Brick| {
                    x.lower.iter().zip(&b.lower).zip(&b.stride).map(|((x, l), s)| (x - l) * s).sum::<usize>()
                };
                let src = Loc { buf: input[i].buf, offset: input[i].offset + rel(ib) };
                let packed = Loc { buf: Buf::Temp(pack), offset: 0 };
                let received = Loc { buf: Buf::Temp(recv), offset: 0 };
                let p = self.add(
                    ib.device,
                    Op::Copy {
                        src,
                        src_stride: to4(&ib.stride),
                        dst: packed,
                        dst_stride: to4(&x.stride),
                        length: to4_len(&length),
                        real: false,
                    },
                    after[i].clone(),
                );
                let s = self.add(ob.device, Op::Send { src: packed, dst: received, elems: n, real: false }, vec![p]);
                let dst = Loc { buf: output[o].buf, offset: output[o].offset + rel(ob) };
                let u = self.add(
                    ob.device,
                    Op::Copy {
                        src: received,
                        src_stride: to4(&x.stride),
                        dst,
                        dst_stride: to4(&ob.stride),
                        length: to4_len(&length),
                        real: false,
                    },
                    vec![s],
                );
                done[o].push(u);
            }
        }
        self.pool.release(&leased);
        done
    }

    /// rocFFT's `BuildOptMultiDevicePlan` for a complex transform out of place of `lengths` (fastest first) and
    /// `batch` from the bricks `inb` to `outb` (the first field of each side), elements of `elem` bytes; `None`
    /// where rocFFT does not build it (no dimension whole in the input, or none whole in the output that is
    /// split in the input), and then the plan gathers the bricks onto one device.
    pub fn build(lengths: &[usize], batch: usize, inb: &[Brick], outb: &[Brick], elem: usize) -> Option<Graph> {
        let (mut cin, mut cout, mut split_both) = (Vec::new(), Vec::new(), Vec::new());
        for (d, &length) in lengths.iter().enumerate() {
            if !split(length, d, inb) {
                cin.push(d);
            } else if !split(length, d, outb) {
                cout.push(d);
            } else {
                split_both.push(d);
            }
        }
        if cin.is_empty() || cout.is_empty() {
            return None;
        }
        let mut g = Graph::default();
        let full: Vec<usize> = lengths.iter().copied().chain([batch]).collect();
        let user_in: Vec<Loc> = (0..inb.len()).map(|i| Loc { buf: Buf::In(i), offset: 0 }).collect();
        let user_out: Vec<Loc> = (0..outb.len()).map(|i| Loc { buf: Buf::Out(i), offset: 0 }).collect();
        // The input's whole dimensions, into temporary bricks (the input is not overwritten).
        let mut temps: Vec<usize> =
            inb.iter().map(|b| g.pool.lease(b.device, room(&b.length(), &b.stride) * elem)).collect();
        let mut current: Vec<Loc> = temps.iter().map(|&t| Loc { buf: Buf::Temp(t), offset: 0 }).collect();
        let none = vec![Vec::new(); inb.len()];
        let mut after = g.c2c_field(inb, &cin, &user_in, &current, &none, false);
        let mut field = inb.to_vec();
        // The dimensions split on both sides: transposed to be whole, then transformed.
        for &dim in &split_both {
            let next = make_dim_contiguous(inb, &full, dim).ok()?;
            let next_temps: Vec<usize> =
                next.iter().map(|b| g.pool.lease(b.device, count(&b.length()) * elem)).collect();
            let next_locs: Vec<Loc> = next_temps.iter().map(|&t| Loc { buf: Buf::Temp(t), offset: 0 }).collect();
            let moved = g.transpose(elem, &field, &next, &current, &next_locs, &after);
            after = g.c2c_field(&next, &[dim], &next_locs, &next_locs, &moved, false);
            g.pool.release(&temps);
            temps = next_temps;
            current = next_locs;
            field = next;
        }
        // To the output bricks, whose whole dimensions are transformed there.
        let moved = g.transpose(elem, &field, outb, &current, &user_out, &after);
        g.c2c_field(outb, &cout, &user_out, &user_out, &moved, true);
        g.pool.release(&temps);
        Some(g)
    }
}

/// One side of a transform whose data lies in fields of bricks: its fields (each brick one buffer pointer, numbered
/// across the fields in order), the field's lengths and its strides in the transform's buffer (fastest first, the
/// batch last), and its elements (real values when `real`, of `elem` bytes).
pub struct FieldSide<'a> {
    pub fields: &'a [crate::transform::Field],
    pub length: Vec<usize>,
    pub stride: Vec<usize>,
    pub real: bool,
    pub elem: usize,
}

/// A plan of `Graph::fields`: its items, and the temporary buffers the transform reads and writes (`None`: the user's
/// buffer of that side).
pub struct Fields {
    pub graph: Graph,
    pub input: Option<usize>,
    pub output: Option<usize>,
}

impl Graph {
    /// Copies `brick` (pointer `index` of its side) to or from its place in a field laid out by `stride` in the
    /// temporary buffer `buf` on `device`: directly on `device` when the brick lies there, else packed on the
    /// brick's device, sent and unpacked (the buffers of each brick its own). Returns the last item.
    #[allow(clippy::too_many_arguments)]
    fn move_brick(
        &mut self,
        device: c_int,
        brick: &Brick,
        index: usize,
        buf: usize,
        side: &FieldSide,
        gather: bool,
        after: Vec<usize>,
    ) -> usize {
        let length = brick.length();
        let at = brick.lower.iter().zip(&side.stride).map(|(l, s)| l * s).sum::<usize>();
        let user = Loc { buf: if gather { Buf::In(index) } else { Buf::Out(index) }, offset: 0 };
        let field = Loc { buf: Buf::Temp(buf), offset: at };
        let real = side.real;
        let copy = |src, src_stride: &[usize], dst, dst_stride: &[usize]| Op::Copy {
            src,
            src_stride: to4(src_stride),
            dst,
            dst_stride: to4(dst_stride),
            length: to4_len(&length),
            real,
        };
        if brick.device == device {
            let op = if gather {
                copy(user, &brick.stride, field, &side.stride)
            } else {
                copy(field, &side.stride, user, &brick.stride)
            };
            return self.add(device, op, after);
        }
        let n = count(&length);
        let packed = contiguous(&length);
        let here = Loc { buf: Buf::Temp(self.pool.lease(device, n * side.elem)), offset: 0 };
        let there = Loc { buf: Buf::Temp(self.pool.lease(brick.device, n * side.elem)), offset: 0 };
        if gather {
            let p = self.add(brick.device, copy(user, &brick.stride, there, &packed), after);
            let s = self.add(device, Op::Send { src: there, dst: here, elems: n, real }, vec![p]);
            self.add(device, copy(here, &packed, field, &side.stride), vec![s])
        } else {
            let p = self.add(device, copy(field, &side.stride, here, &packed), after);
            let s = self.add(brick.device, Op::Send { src: here, dst: there, elems: n, real }, vec![p]);
            self.add(brick.device, copy(there, &packed, user, &brick.stride), vec![s])
        }
    }

    /// The items of a transform on `device` whose sides with fields are gathered into and scattered from buffers
    /// laid out as the description says: every input brick, field after field (a later field's bricks overwriting
    /// an earlier one's where they meet), copied into its place in the input buffer; the transform
    /// (`Op::Transform`) after them; its result copied out to every brick of every output field. In place, with
    /// fields on both sides, the transform runs in one buffer.
    pub fn fields(device: c_int, input: Option<&FieldSide>, output: Option<&FieldSide>, in_place: bool) -> Fields {
        let mut g = Graph::default();
        let bytes = |s: &FieldSide| room(&s.length, &s.stride) * s.elem;
        let shared = in_place && input.is_some() && output.is_some();
        let in_buf = input.map(|s| {
            let b = if shared { bytes(s).max(output.map_or(0, bytes)) } else { bytes(s) };
            g.pool.lease(device, b)
        });
        let out_buf = match (output, shared) {
            (Some(_), true) => in_buf,
            (Some(s), false) => Some(g.pool.lease(device, bytes(s))),
            (None, _) => None,
        };
        let mut gathered = Vec::new();
        if let (Some(side), Some(buf)) = (input, in_buf) {
            for (k, b) in side.fields.iter().flat_map(|f| &f.bricks).enumerate() {
                gathered.push(g.move_brick(device, b, k, buf, side, true, Vec::new()));
            }
        }
        let t = g.add(device, Op::Transform, gathered);
        if let (Some(side), Some(buf)) = (output, out_buf) {
            for (k, b) in side.fields.iter().flat_map(|f| &f.bricks).enumerate() {
                g.move_brick(device, b, k, buf, side, false, vec![t]);
            }
        }
        Fields { graph: g, input: in_buf, output: out_buf }
    }
}

fn to4(v: &[usize]) -> [usize; 4] {
    let mut r = [0; 4];
    r[..v.len()].copy_from_slice(v);
    r
}

fn to4_len(v: &[usize]) -> [usize; 4] {
    let mut r = [1; 4];
    r[..v.len()].copy_from_slice(v);
    r
}

/// How a one-dimensional transform of a brick runs on cuFFT: the plan (dimension `dim` batched over one other
/// dimension) and the offsets (in elements) of each enqueue, one per index of the remaining dimensions.
#[derive(Clone, Debug, PartialEq)]
pub struct Batched {
    pub n: usize,
    pub stride: usize,
    pub batch: usize,
    pub dist: usize,
    pub offsets: Vec<usize>,
}

/// The cuFFT batching of transforming dimension `dim` of a brick of `length` and `stride`: the other dimensions
/// (the batch's included) merged while one is nested in the next in memory, the longest batched and the rest
/// enqueued one index at a time.
pub fn batching(length: &[usize], stride: &[usize], dim: usize) -> Batched {
    let mut others: Vec<(usize, usize)> =
        (0..length.len()).filter(|&d| d != dim && length[d] > 1).map(|d| (length[d], stride[d])).collect();
    others.sort_by_key(|&(_, s)| s);
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (l, s) in others {
        match merged.last_mut() {
            Some((ml, ms)) if *ms * *ml == s => *ml *= l,
            _ => merged.push((l, s)),
        }
    }
    let longest = (0..merged.len()).max_by_key(|&k| merged[k].0);
    let (batch, dist) = longest.map(|k| merged.remove(k)).unwrap_or((1, 1));
    let mut offsets = vec![0];
    for (l, s) in merged {
        offsets = offsets.iter().flat_map(|&o| (0..l).map(move |i| o + i * s)).collect();
    }
    Batched { n: length[dim], stride: stride[dim], batch, dist, offsets }
}

/// A plan's own stream and event on a device.
struct Lane {
    stream: CUstream,
    event: CUevent,
    work: u64,
}

/// A built multi-device plan: its items, its buffers and the cuFFT plans of its transforms, made on their devices.
pub struct MultiPlan {
    pub graph: Graph,
    bufs: Vec<u64>,
    lanes: BTreeMap<c_int, Lane>,
    ffts: Vec<Option<(Arc<cufft::Plan>, Batched)>>,
    precision: u32,
    direction: c_int,
    scale: f64,
}

// SAFETY: the streams, events and buffers are CUDA handles any thread may use; items run under the plan's lock-free
// use from one execution at a time, as rocFFT's plans are.
unsafe impl Send for MultiPlan {}
// SAFETY: as above.
unsafe impl Sync for MultiPlan {}

fn check(r: zlocm_cuda::CUresult) -> Result<(), Status> {
    if r == 0 { Ok(()) } else { Err(rocfft_status_failure) }
}

impl MultiPlan {
    /// Makes the cuFFT plans, buffers, streams and events of `graph` on their devices.
    pub fn new(graph: Graph, precision: u32, direction: c_int, scale: f64) -> Result<MultiPlan, Status> {
        let d = driver().map_err(|_| rocfft_status_failure)?;
        let mut plan = MultiPlan {
            bufs: Vec::new(),
            lanes: BTreeMap::new(),
            ffts: Vec::new(),
            precision,
            direction,
            scale,
            graph,
        };
        let devices: std::collections::BTreeSet<c_int> = plan.graph.items.iter().map(|i| i.device).collect();
        let mut work = BTreeMap::<c_int, usize>::new();
        for item in &plan.graph.items {
            let Op::Fft { length, stride, dim, .. } = &item.op else {
                plan.ffts.push(None);
                continue;
            };
            let _scope = Scope::enter(item.device).map_err(|_| rocfft_status_failure)?;
            let b = batching(length, stride, *dim);
            let (_, _, c) = crate::transform::cufft_types(
                zlocm_fft_sys::rocfft_transform_type_e::rocfft_transform_type_complex_forward,
                precision,
            );
            let shape = cufft::Shape {
                device: item.device,
                n: vec![b.n as i64],
                inembed: vec![b.n as i64],
                istride: b.stride as i64,
                idist: b.dist as i64,
                itype: c,
                onembed: vec![b.n as i64],
                ostride: b.stride as i64,
                odist: b.dist as i64,
                otype: c,
                batch: b.batch as i64,
                etype: c,
            };
            let p = cufft::Plan::get(&shape).map_err(|_| rocfft_status_failure)?;
            let w = work.entry(item.device).or_default();
            *w = (*w).max(p.work);
            plan.ffts.push(Some((p, b)));
        }
        for &dev in &devices {
            let _scope = Scope::enter(dev).map_err(|_| rocfft_status_failure)?;
            let (mut stream, mut event) = (std::ptr::null_mut(), std::ptr::null_mut());
            // SAFETY: the driver writes the stream and event; CU_STREAM_NON_BLOCKING, CU_EVENT_DISABLE_TIMING.
            unsafe {
                check((d.cuStreamCreate)(&mut stream, 1))?;
                check((d.cuEventCreate)(&mut event, 2))?;
            }
            let work = device::alloc(work.get(&dev).copied().unwrap_or(0)).map_err(|_| rocfft_status_failure)?;
            plan.lanes.insert(dev, Lane { stream, event, work });
        }
        for &(dev, bytes) in &plan.graph.pool.bufs {
            let _scope = Scope::enter(dev).map_err(|_| rocfft_status_failure)?;
            plan.bufs.push(device::alloc(bytes).map_err(|_| rocfft_status_failure)?);
        }
        Ok(plan)
    }

    /// The address of temporary buffer `t` (`Fields`' buffers).
    pub fn temp(&self, t: usize) -> u64 {
        self.bufs[t]
    }

    fn address(&self, loc: Loc, input: &[u64], output: &[u64], elem: usize) -> u64 {
        let base = match loc.buf {
            Buf::In(i) => input[i],
            Buf::Out(i) => output[i],
            Buf::Temp(t) => self.bufs[t],
        };
        base + (loc.offset * elem) as u64
    }

    /// Runs the items after the work before on `stream`, joins `stream` to them and waits for them as rocFFT does,
    /// unless `stream` is being captured. `transform` runs `Op::Transform` on the stream it is given. (Executions of
    /// a multi-device plan with callbacks run ROCm's plan, with them fused.)
    ///
    /// # Safety
    /// `input` and `output` hold the user's bricks on their devices.
    pub unsafe fn execute(
        &self,
        input: &[u64],
        output: &[u64],
        stream: CUstream,
        transform: Option<&dyn Fn(CUstream) -> Result<(), Status>>,
    ) -> Result<(), Status> {
        let d = driver().map_err(|_| rocfft_status_failure)?;
        let complex = 2 * real_bytes(self.precision);
        let size = |real: bool| if real { real_bytes(self.precision) } else { complex };
        let mut capturing = 0u32;
        // SAFETY: the program's stream; the driver writes its capture status.
        check(unsafe { (d.cuStreamIsCapturing)(stream, &mut capturing) })?;
        // Every lane after the work before on the program's stream.
        let first = *self.lanes.values().next().map(|l| &l.event).ok_or(rocfft_status_failure)?;
        // SAFETY: the plan's event and streams, the program's stream.
        unsafe {
            check((d.cuEventRecord)(first, stream))?;
            for lane in self.lanes.values() {
                check((d.cuStreamWaitEvent)(lane.stream, first, 0))?;
            }
        }
        for item in &self.graph.items {
            let lane = &self.lanes[&item.device];
            let _scope = Scope::enter(item.device).map_err(|_| rocfft_status_failure)?;
            let mut waited = std::collections::BTreeSet::new();
            for &a in &item.after {
                let from = self.graph.items[a].device;
                if from != item.device && waited.insert(from) {
                    let other = &self.lanes[&from];
                    // SAFETY: the plan's streams and events.
                    unsafe {
                        check((d.cuEventRecord)(other.event, other.stream))?;
                        check((d.cuStreamWaitEvent)(lane.stream, other.event, 0))?;
                    }
                }
            }
            let at = |loc: Loc, real: bool| self.address(loc, input, output, size(real));
            match &item.op {
                Op::Copy { src, src_stride, dst, dst_stride, length, real } => {
                    use zlocm_fft_sys::rocfft_array_type_e::*;
                    let array = if *real { rocfft_array_type_real } else { rocfft_array_type_complex_interleaved };
                    let side = |p: u64, s: &[usize; 4]| {
                        let mut k = KSide::new(array, self.precision, [p, 0], [0; 2], &[]);
                        k.stride = s.map(|v| v as i64);
                        k
                    };
                    launch_copy(
                        side(at(*src, *real), src_stride),
                        side(at(*dst, *real), dst_stride),
                        length.map(|l| l as u64),
                        1.0,
                        lane.stream,
                    )?;
                }
                Op::Send { src, dst, elems, real } => {
                    // SAFETY: both buffers hold the elements (unified addressing tells their devices).
                    unsafe { device::copy_async(at(*dst, *real), at(*src, *real), elems * size(*real), lane.stream) }
                        .map_err(|_| rocfft_status_failure)?;
                }
                Op::Fft { length, stride, src, dst, store, .. } => {
                    let idx = self.graph.items.iter().position(|i| std::ptr::eq(i, item)).unwrap_or(0);
                    let Some((plan, b)) = &self.ffts[idx] else { return Err(rocfft_status_failure) };
                    let from = at(*src, false);
                    let to = at(*dst, false);
                    for &o in &b.offsets {
                        let off = (o * complex) as u64;
                        // SAFETY: the brick's elements at the offsets of the batching, the lane's work area.
                        unsafe {
                            plan.exec(
                                lane.stream,
                                lane.work as *mut _,
                                (from + off) as *mut _,
                                (to + off) as *mut _,
                                self.direction,
                            )
                        }
                        .map_err(|_| rocfft_status_failure)?;
                    }
                    if *store && self.scale != 1.0 {
                        {
                            let mut k = KSide::new(
                                zlocm_fft_sys::rocfft_array_type_e::rocfft_array_type_complex_interleaved,
                                self.precision,
                                [to, 0],
                                [0; 2],
                                &[],
                            );
                            k.stride = to4(stride).map(|v| v as i64);
                            launch_copy(k, k, to4_len(length).map(|l| l as u64), self.scale, lane.stream)?;
                        }
                    }
                }
                Op::Transform => transform.ok_or(rocfft_status_failure)?(lane.stream)?,
            }
        }
        // The program's stream after every lane.
        for (&dev, lane) in &self.lanes {
            let _scope = Scope::enter(dev).map_err(|_| rocfft_status_failure)?;
            // SAFETY: the plan's streams and events, the program's stream.
            unsafe {
                check((d.cuEventRecord)(lane.event, lane.stream))?;
                check((d.cuStreamWaitEvent)(stream, lane.event, 0))?;
            }
        }
        if capturing == 0 {
            for lane in self.lanes.values() {
                // SAFETY: the plan's events, recorded above.
                check(unsafe { (d.cuEventSynchronize)(lane.event) })?;
            }
        }
        Ok(())
    }
}

impl Drop for MultiPlan {
    fn drop(&mut self) {
        let Ok(d) = driver() else { return };
        for (&dev, lane) in &self.lanes {
            if let Ok(_scope) = Scope::enter(dev) {
                // SAFETY: the plan's own stream, event and work area, destroyed once after their work.
                unsafe {
                    (d.cuStreamSynchronize)(lane.stream);
                    (d.cuStreamDestroy_v2)(lane.stream);
                    (d.cuEventDestroy_v2)(lane.event);
                }
                device::free(lane.work);
            }
        }
        for (k, &p) in self.bufs.iter().enumerate() {
            if let Ok(_scope) = Scope::enter(self.graph.pool.bufs[k].0) {
                device::free(p);
            }
        }
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/zlocm-fft/multi.rs"]
mod tests;
