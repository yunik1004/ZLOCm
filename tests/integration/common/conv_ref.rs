//! A CPU reference convolution for the zlocm-dnn tests: forward, backward data and backward weights of any
//! dimension count, grouped, padded, strided and dilated, accumulated in double precision.
#![allow(dead_code)]

/// A convolution in cuDNN's roles: x [N, C, s...], w [K, C / g, k...], y [N, K, o...].
#[derive(Clone)]
pub struct Shape {
    pub n: usize,
    pub c: usize,
    pub k: usize,
    pub g: usize,
    pub input: Vec<usize>,
    pub kernel: Vec<usize>,
    pub pad: Vec<usize>,
    pub stride: Vec<usize>,
    pub dil: Vec<usize>,
}

impl Shape {
    pub fn out(&self) -> Vec<usize> {
        (0..self.input.len())
            .map(|i| (self.input[i] + 2 * self.pad[i] - self.dil[i] * (self.kernel[i] - 1) - 1) / self.stride[i] + 1)
            .collect()
    }
    pub fn xl(&self) -> Vec<usize> {
        [vec![self.n, self.c], self.input.clone()].concat()
    }
    pub fn wl(&self) -> Vec<usize> {
        [vec![self.k, self.c / self.g], self.kernel.clone()].concat()
    }
    pub fn yl(&self) -> Vec<usize> {
        [vec![self.n, self.k], self.out()].concat()
    }
}

pub fn numel(l: &[usize]) -> usize {
    l.iter().product()
}

/// Every (x index, w index, y index) the convolution multiplies, as flat packed indices.
pub fn taps(s: &Shape) -> Vec<(usize, usize, usize)> {
    let o = s.out();
    let sd = s.input.len();
    let mut v = Vec::new();
    let (cg, kg) = (s.c / s.g, s.k / s.g);
    let osp = numel(&o);
    let ksp = numel(&s.kernel);
    let isp = numel(&s.input);
    for n in 0..s.n {
        for k in 0..s.k {
            let g = k / kg;
            for op in 0..osp {
                let mut oi = vec![0; sd];
                let mut t = op;
                for d in (0..sd).rev() {
                    oi[d] = t % o[d];
                    t /= o[d];
                }
                for c in 0..cg {
                    'k: for kp in 0..ksp {
                        let mut ki = vec![0; sd];
                        let mut t = kp;
                        for d in (0..sd).rev() {
                            ki[d] = t % s.kernel[d];
                            t /= s.kernel[d];
                        }
                        let mut ip = 0;
                        for d in 0..sd {
                            let i = (oi[d] * s.stride[d] + ki[d] * s.dil[d]) as isize - s.pad[d] as isize;
                            if i < 0 || i >= s.input[d] as isize {
                                continue 'k;
                            }
                            ip = ip * s.input[d] + i as usize;
                        }
                        let xi = (n * s.c + g * cg + c) * isp + ip;
                        let wi = (k * cg + c) * ksp + kp;
                        let yi = (n * s.k + k) * osp + op;
                        v.push((xi, wi, yi));
                    }
                }
            }
        }
    }
    v
}

pub fn ref_fwd(s: &Shape, x: &[f32], w: &[f32]) -> Vec<f32> {
    let mut y = vec![0f64; numel(&s.yl())];
    for (xi, wi, yi) in taps(s) {
        y[yi] += x[xi] as f64 * w[wi] as f64;
    }
    y.into_iter().map(|v| v as f32).collect()
}

pub fn ref_bwd_data(s: &Shape, dy: &[f32], w: &[f32]) -> Vec<f32> {
    let mut dx = vec![0f64; numel(&s.xl())];
    for (xi, wi, yi) in taps(s) {
        dx[xi] += dy[yi] as f64 * w[wi] as f64;
    }
    dx.into_iter().map(|v| v as f32).collect()
}

pub fn ref_bwd_weights(s: &Shape, dy: &[f32], x: &[f32]) -> Vec<f32> {
    let mut dw = vec![0f64; numel(&s.wl())];
    for (xi, wi, yi) in taps(s) {
        dw[wi] += dy[yi] as f64 * x[xi] as f64;
    }
    dw.into_iter().map(|v| v as f32).collect()
}
