#!/usr/bin/env python3
"""Generates crates/zlocm-dnn/src/conv/ck_table.rs: every instance MIOpen's grouped-convolution CK solvers search on
gfx950, from composable_kernel's instance lists, and each factory's instances in `DeviceOperationInstanceFactory`
order (the `add_device_*` calls of the gfx950 build, sharded lists in shard order).

Usage: ck_instances.py <composable_kernel root (rocm-libraries' projects/composablekernel)> <output .rs>
                       <origins .rs>

The origins file (tests/integration/common/ck_origins.rs) gives the tests each factory instance's C++ type and the
headers declaring it, so that they can compile composable_kernel's own code for an instance.

Each device operation's template parameters are read from its header (defaults included), each instance list's
tuples substituted, and the type string `GetTypeString` prints is formed from them.
"""
import collections, glob, re, sys

ROOT = sys.argv[1]
INC = ROOT + '/library/include/ck/library/tensor_operation_instance/gpu'
SRC = ROOT + '/library/src/tensor_operation_instance/gpu'

# ----- Parsing the instance lists -----

"""Parse CK instance-list headers and instance sources into ordered instance tuples."""


def strip_comments(t):
    t = re.sub(r'/\*.*?\*/', '', t, flags=re.S)
    t = re.sub(r'//[^\n]*', '', t)
    return t

def preprocess(t, defined):
    """Handle #if/#ifdef/#else/#endif with a tiny evaluator over `defined`."""
    out, stack = [], []
    for line in t.split('\n'):
        s = line.strip()
        m = re.match(r'#\s*(ifdef|ifndef|if|elif|else|endif)\b(.*)', s)
        if m:
            kw, rest = m.group(1), m.group(2).strip()
            active = all(a for a, _ in stack)
            if kw in ('ifdef', 'ifndef', 'if'):
                if kw == 'ifdef': v = rest in defined
                elif kw == 'ifndef': v = rest not in defined
                else: v = evalcond(rest, defined)
                stack.append((v, v))
            elif kw == 'elif':
                cur, taken = stack.pop()
                v = (not taken) and evalcond(rest, defined)
                stack.append((v, taken or v))
            elif kw == 'else':
                cur, taken = stack.pop()
                stack.append((not taken, True))
            else:
                stack.pop()
            continue
        if all(a for a, _ in stack):
            out.append(line)
    return '\n'.join(out)

def evalcond(c, defined):
    c = re.sub(r'defined\s*\(\s*(\w+)\s*\)', lambda m: '1' if m.group(1) in defined else '0', c)
    c = re.sub(r'defined\s+(\w+)', lambda m: '1' if m.group(1) in defined else '0', c)
    c = c.replace('&&', ' and ').replace('||', ' or ').replace('!', ' not ')
    c = re.sub(r'\b([A-Za-z_]\w*)\b', lambda m: m.group(1) if m.group(1) in ('and', 'or', 'not') else str(defined.get(m.group(1), 0)) if isinstance(defined, dict) else '0', c)
    return bool(eval(c))

DEFINED = {'CK_ENABLE_FP32': 1, 'CK_ENABLE_FP16': 1, 'CK_ENABLE_BF16': 1, 'CK_ENABLE_INT8': 1,
           'CK_USE_XDL': 1, 'CK_BUILD_DEPRECATED': 1, 'CK_ENABLE_FP8': 1, 'CK_ENABLE_BF8': 1}

def split_top(s, sep=','):
    """Split on `sep` at angle/paren depth 0."""
    parts, depth, cur = [], 0, []
    for ch in s:
        if ch in '<([{': depth += 1
        elif ch in '>)]}': depth -= 1
        if ch == sep and depth == 0:
            parts.append(''.join(cur).strip()); cur = []
        else:
            cur.append(ch)
    if ''.join(cur).strip():
        parts.append(''.join(cur).strip())
    return parts

def match_angle(t, i):
    """t[i] == '<'; return index of the matching '>'."""
    depth = 0
    for j in range(i, len(t)):
        if t[j] == '<': depth += 1
        elif t[j] == '>':
            depth -= 1
            if depth == 0: return j
    raise ValueError('unbalanced')

def parse_lists():
    """name -> (params [(name, default)], entries [(devop, [args])])"""
    lists = {}
    for f in glob.glob(INC + '/grouped_conv_*/*.hpp'):
        t = preprocess(strip_comments(open(f).read()), DEFINED)
        for m in re.finditer(r'template\s*<', t):
            a = m.end() - 1
            b = match_angle(t, a)
            params = []
            for p in split_top(t[a + 1:b]):
                p = p.strip()
                d = None
                if '=' in p:
                    p, d = [x.strip() for x in p.split('=', 1)]
                params.append((p.split()[-1], d))
            rest = t[b + 1:]
            m2 = re.match(r'\s*using\s+(\w+)\s*=\s*std::tuple\s*<', rest)
            if not m2:
                continue
            name = m2.group(1)
            ta = b + 1 + m2.end() - 1
            tb = match_angle(t, ta)
            body = t[ta + 1:tb]
            entries = []
            for e in split_top(body):
                e = e.strip()
                if not e or e == 'nullptr_t' or e == 'std::nullptr_t':
                    continue
                mm = re.match(r'(\w+)\s*<', e)
                if not mm:
                    raise ValueError((name, e[:80]))
                ia = e.index('<')
                ib = match_angle(e, ia)
                entries.append((mm.group(1), split_top(e[ia + 1:ib])))
            # A list defined again must be the same list (the wmma f16 and i8 headers both define both).
            if name in lists:
                if lists[name][:2] != (params, entries):
                    raise ValueError('dup ' + name)
                continue
            lists[name] = (params, entries, f)
    return lists

def find_block(t, i):
    """t[i] == '{'; return index of matching '}'."""
    depth = 0
    for j in range(i, len(t)):
        if t[j] == '{': depth += 1
        elif t[j] == '}':
            depth -= 1
            if depth == 0: return j
    raise ValueError

def drop_device_branches(body, device='gfx950'):
    """Evaluate `if(ck::get_device_name() ==/!= "x") { ... }` for `device`."""
    while True:
        m = re.search(r'if\s*\(\s*ck::get_device_name\(\)\s*(==|!=)\s*"(\w+)"\s*\)\s*\{', body)
        if not m: return body
        a = m.end() - 1
        b = find_block(body, a)
        keep = (m.group(2) == device) == (m.group(1) == '==')
        body = body[:m.start()] + (body[a + 1:b] if keep else '') + body[b + 1:]

def parse_adds(shards):
    """(fname, ndim) -> [(list_name, args, shard)] where shard is (S, i) or None, in call order."""
    adds = {}
    files = [f for e in ('cpp', 'in') for f in glob.glob(SRC + '/grouped_conv*/**/*.' + e, recursive=True)]
    for f in files:
        t = preprocess(strip_comments(open(f).read()), DEFINED)
        for m in re.finditer(r'void\s+(add_\w+?)(_shard)?\s*\(', t):
            name = m.group(1)
            is_shard = m.group(2) is not None
            # signature: find DeviceXxx<NDim
            sig_end = t.index('{', m.end())
            sig = t[m.end():sig_end]
            # template-shard functions declare 'instances' via a using alias
            nd = re.search(r'Device\w+<\s*(\d)\s*,', sig)
            if nd is None and is_shard:
                alias = re.search(r'(\w+)\s*&\s*instances', sig).group(1)
                am = re.search(r'using\s+' + alias + r'\s*=.*?Device\w+<\s*(\d)\s*,', t, re.S)
                nd = am
            ndim = int(nd.group(1))
            b = find_block(t, sig_end)
            body = drop_device_branches(t[sig_end + 1:b])
            calls = []
            for c in re.finditer(r'add_device_operation_instances\s*\(\s*instances\s*,', body):
                rest = body[c.end():]
                rest = rest.strip()
                mm = re.match(r'(ck::)?util::filter_tuple_by_modulo_t\s*<', rest)
                if mm:
                    ia = rest.index('<'); ib = match_angle(rest, ia)
                    inner = split_top(rest[ia + 1:ib])
                    lst = inner[0]
                    shard = 'SHARD'
                else:
                    lst = rest[:match_angle(rest, rest.index('<')) + 1]
                    shard = None
                mlst = re.match(r"(\w+)\s*<", lst)
                if mlst is None: raise ValueError((f, lst[:200]))
                ln = mlst.group(1)
                la = lst.index('<'); lb = match_angle(lst, la)
                calls.append((ln, split_top(lst[la + 1:lb]), shard))
            for c in re.finditer(r'add_explicit_gemm_device_operation_instances\s*<', body):
                rest = body[c.end() - 1:]
                args = split_top(rest[1:match_angle(rest, 0)])
                lst = args[-1]
                mlst = re.match(r"(\w+)\s*<", lst)
                if mlst is None: raise ValueError((f, lst[:200]))
                ln = mlst.group(1)
                la = lst.index('<'); lb = match_angle(lst, la)
                calls.append((ln, split_top(lst[la + 1:lb]), 'EXPLICIT:' + ','.join(args[:-1])))
            key = (name, ndim)
            if is_shard:
                n = shards.get(name)
                if n is None:
                    raise ValueError('no shard count for ' + name)
                seq = []
                for i in range(n):
                    for (ln, a, s) in calls:
                        seq.append((ln, a, (n, i)))
                calls = seq
            if key in adds:
                raise ValueError('dup ' + str(key) + ' ' + f)
            adds[key] = calls
    return adds

def shard_counts():
    out = {}
    for f in glob.glob(SRC + '/*/CMakeLists.txt'):
        t = open(f).read()
        for m in re.finditer(r'generate_sharded_instantiations\((.*?)\)', t, re.S):
            body = m.group(1)
            name = re.search(r'INSTANCES_NAME\s+(\w+)', body).group(1)
            n = int(re.search(r'NUM_SHARDS\s+(\d+)', body).group(1))
            out['add_' + name] = n
    return out

DEV_DIRS = [ROOT + '/include/ck/tensor_operation/gpu/device/impl']

def devop_params():
    out = {}
    for d in DEV_DIRS:
        for f in glob.glob(d + '/*.hpp'):
            t = strip_comments(open(f).read())
            for m in re.finditer(r'template\s*<', t):
                a = m.end() - 1
                try:
                    b = match_angle(t, a)
                except ValueError:
                    continue
                rest = t[b + 1:b + 300]
                mm = re.match(r'\s*struct\s+(Device\w+)\s*(:|\{|\n)', rest)
                if not mm:
                    continue
                name = mm.group(1)
                if name in out:
                    continue
                params = []
                for p in split_top(t[a + 1:b]):
                    d0 = None
                    if '=' in p:
                        p, d0 = [x.strip() for x in p.split('=', 1)]
                    params.append((p.split()[-1], d0))
                out[name] = params
    return out

def subst(s, env):
    def rep(m):
        w = m.group(0)
        return env.get(w, w)
    prev = None
    while prev != s:
        prev = s
        s = re.sub(r'\b[A-Za-z_]\w*\b', rep, s)
    return s

def expand(lists, devops, ln, args, shard):
    params, entries, _ = lists[ln]
    env = {}
    for i, (p, d) in enumerate(params):
        if i < len(args):
            env[p] = args[i]
        elif d is not None:
            env[p] = subst(d, env)
        else:
            raise ValueError('missing arg %s for %s' % (p, ln))
    out = []
    for idx, (dev, eargs) in enumerate(entries):
        if isinstance(shard, tuple) and idx % shard[0] != shard[1]:
            continue
        dp = devops[dev]
        vals = [subst(a, env) for a in eargs]
        d = {}
        for i, (p, dflt) in enumerate(dp):
            if i < len(vals):
                d[p] = vals[i]
            else:
                d[p] = None if dflt is None else ('DEFAULT:' + dflt)
        if len(vals) > len(dp):
            raise ValueError('too many args for ' + dev)
        out.append((dev, d, ln, idx))
    return out

# ----- Factory orders -----


def fwd2d(t):
    p = 'add_device_grouped_conv2d_fwd_xdl_'
    n = 'nhwgc_gkyxc_nhwgk_' + t
    if t == 'f32':
        return [p + n + '_instances', p + n + '_16x16_instances', p + 'large_tensor_' + n + '_instances',
                p + 'merged_groups_' + n + '_instances', p + n + '_comp_instances', p + n + '_mem_intra_instances',
                p + n + '_mem_inter_instances']
    if t in ('f16', 'bf16'):
        return [p + n + '_instances', p + n + '_16x16_instances', p + 'large_tensor_' + n + '_instances',
                p + 'merged_groups_' + n + '_instances', p + n + '_comp_instances', p + n + '_comp_2x_instances',
                p + n + '_comp_part2_instances', p + n + '_mem_intra_instances', p + n + '_mem_inter_instances',
                p + n + '_direct_load_instances']
    if t == 'int8':
        return [p + n + '_instances', p + 'large_tensor_' + n + '_instances', p + 'merged_groups_' + n + '_instances',
                p + n + '_comp_instances', p + n + '_mem_intra_instances', p + n + '_mem_inter_instances']

def fwd3d(t):
    p = 'add_device_grouped_conv3d_fwd_xdl_'
    n = 'ndhwgc_gkzyxc_ndhwgk_' + t
    if t == 'f32':
        return [p + n + '_instances', p + n + '_16x16_instances', p + 'large_tensor_' + n + '_instances',
                p + 'merged_groups_' + n + '_instances', p + n + '_comp_instances', p + n + '_mem_intra_instances',
                p + n + '_mem_inter_instances']
    if t in ('f16', 'bf16'):
        return [p + n + '_instances', p + n + '_16x16_instances', p + 'large_tensor_' + n + '_instances',
                p + 'merged_groups_' + n + '_instances', p + n + '_comp_instances', p + n + '_mem_intra_instances',
                p + n + '_mem_inter_instances']
    if t == 'int8':
        return [p + n + '_instances']

def fwd3d_ab(t, op):
    return ['add_device_grouped_conv3d_fwd_xdl_%s_ndhwgc_gkzyxc_ndhwgk_%s_instances' % (op, t)]

def bwd(nd, t):
    p = 'add_device_grouped_conv%dd_bwd_data_xdl_' % nd
    n = ('nhwgk_gkyxc_nhwgc_' if nd == 2 else 'ndhwgk_gkzyxc_ndhwgc_') + t
    return [p + n + '_instances', p + n + '_16_16_instances', p + n + '_optimized_loads_instances']

def bwd3d_ab(t, op):
    return ['add_device_grouped_conv3d_bwd_data_xdl_%s_ndhwgk_gkzyxc_ndhwgc_%s_instances' % (op, t)]

def wrw(nd, t):
    p = 'add_device_grouped_conv%dd_bwd_weight_' % nd
    n = ('nhwgc_gkyxc_nhwgk_' if nd == 2 else 'ndhwgc_gkzyxc_ndhwgk_') + t
    out = [p + 'xdl_' + n + '_instances', p + 'xdl_' + n + '_default_pipev2_instances',
           p + 'xdl_' + n + '_default_pipev5_instances', p + 'xdl_' + n + '_pad0_pipev2_instances',
           p + 'xdl_' + n + '_pad0_pipev5_instances']
    if t == 'f32':
        return out
    out += [p + 'two_stage_xdl_' + n + s for s in ('_pipev1_instances', '_pipev1_part2_instances', '_pipev2_instances',
                                                   '_pipev5_instances', '_pipev2_irregular_instances',
                                                   '_pipev5_irregular_instances')]
    e = 'add_device_grouped_convnd_bwd_weight_%s_%s_%s_exp_' % (t, t, t)
    odd = ['odd_mn', 'odd_n', 'odd_m'] if t == 'f16' else ['odd_mn', 'odd_m', 'odd_n']
    out += [e + s + '_instances' for s in ['comp_default', 'comp_mnkpadding', 'mem_v1_default', 'mem_v1_mnkpadding',
                                           'mem_v2_default', 'mem_v2_mnkpadding'] + odd]
    return out

def wrw3d_ab(t, op):
    return ['add_device_grouped_conv3d_bwd_weight_xdl_%s_ndhwgc_gkzyxc_ndhwgk_%s_instances' % (op, t)]

# ----- Instances of each factory -----

lists = parse_lists(); sh = shard_counts(); adds = parse_adds(sh); devops = devop_params()
EXPLICIT_HEADER = 'ck/library/tensor_operation_instance/add_grouped_conv_bwd_wei_exp_device_operation_instance.hpp'
def origin(ln, args, shard):
    """The headers declaring list `ln` and the C++ type of its instance `{}` (with `args`), as the add function
    instantiates it."""
    header = lists[ln][2].split('/library/include/', 1)[1]
    ty = 'std::tuple_element_t<{}, %s<%s>>' % (ln, ', '.join(args))
    if isinstance(shard, str) and shard.startswith('EXPLICIT:'):
        return (EXPLICIT_HEADER + '\n' + header, 'DeviceGroupedConvBwdWeight_Explicit_Xdl<%s, %s>' % (
            ', '.join(a.strip() for a in shard[len('EXPLICIT:'):].split(',')), ty))
    return (header, ty)
def resolve(fn, nd):
    """Each instance of add function `fn`: (device operation, parameters, list, (origin, position))."""
    out = []
    for (ln, args, shard) in adds[(fn, nd)]:
        o = origin(ln, args, shard)
        if isinstance(shard, str) and shard.startswith('EXPLICIT:'):
            for dev, d, l, i in expand(lists, devops, ln, args, None):
                out.append(('EXPLICIT', dict(d, _gemm=dev, _exp=shard), l, (o, i)))
        else:
            out += [(dev, d, l, (o, i)) for dev, d, l, i in expand(lists, devops, ln, args, shard)]
    return out
CASES = []
for t in ['f32', 'f16', 'bf16', 'int8']:
    CASES.append(('fwd', 2, t, 'def', fwd2d(t)))
    CASES.append(('fwd', 3, t, 'def', fwd3d(t)))
for t in ['f32', 'f16', 'bf16']:
    CASES.append(('bwd', 2, t, 'def', bwd(2, t)))
    CASES.append(('bwd', 3, t, 'def', bwd(3, t)))
    CASES.append(('wrw', 2, t, 'def', wrw(2, t)))
    CASES.append(('wrw', 3, t, 'def', wrw(3, t)))
for t in ['f32', 'f16', 'bf16', 'int8']:
    for op in ['bilinear', 'scale']:
        CASES.append(('fwd', 3, t, op, fwd3d_ab(t, op)))
        CASES.append(('bwd', 3, t, op, bwd3d_ab(t, op)))
        CASES.append(('wrw', 3, t, op, wrw3d_ab(t, op)))
# The fusion solvers' factories: forward with a bias and a clamp (`AddClamp`), with a clamp alone (`Clamp`), each in
# the forward factory's order; and with a residual, a bias and RELU (`ScaleAddScaleAddRelu`, 3-dimensional only).
for t in ['f32', 'f16', 'bf16']:
    for op in ['bias_clamp', 'clamp']:
        CASES.append(('fwd', 2, t, op, [f.replace('fwd_xdl_', 'fwd_%s_xdl_' % op) for f in fwd2d(t)]))
        CASES.append(('fwd', 3, t, op, [f.replace('fwd_xdl_', 'fwd_%s_xdl_' % op) for f in fwd3d(t)]))
for t in ['f32', 'f16', 'bf16', 'int8']:
    CASES.append(('fwd', 3, t, 'scaleadd_relu', fwd3d_ab(t, 'scaleadd_scaleadd_relu')))
res = []
for (d, nd, t, ab, fns) in CASES:
    insts = []
    missing = []
    for fn in fns:
        if (fn, nd) not in adds:
            missing.append(fn); continue
        insts += resolve(fn, nd)
    if missing and ab in ('bias_clamp', 'clamp', 'scaleadd_relu'):
        raise ValueError('no instances for %s' % missing)
    res.append(((d, nd, t, ab), insts, missing))

# ----- Records -----

FWD_SPEC = ['Default', 'Filter1x1Pad0', 'Filter1x1Stride1Pad0', 'OddC', 'Filter3x3']
WRW_SPEC = ['Default', 'Filter1x1Stride1Pad0', 'Filter1x1Pad0', 'OddC']
BWD_SPEC = ['Default', 'Filter1x1Stride1Pad0']
GEMM = ['Default', 'MPadding', 'NPadding', 'KPadding', 'MNPadding', 'MKPadding', 'NKPadding', 'MNKPadding']
def spec(v, names, prefix):
    v = v.split('::')[-1]
    for n in names:
        if v in (n, prefix + n): return n
    # aliases like ConvFwd1x1P0, ConvFwd1x1S1P0, ConvBwdWeightFilter1x1Stride1Pad0
    al = {'ConvFwd1x1P0': 'Filter1x1Pad0', 'ConvFwd1x1S1P0': 'Filter1x1Stride1Pad0', 'ConvFwdOddC': 'OddC',
          'ConvFwd3x3': 'Filter3x3', 'ConvBwdWeightFilter1x1Stride1Pad0': 'Filter1x1Stride1Pad0',
          'ConvBwdDataFilter1x1Stride1Pad0': 'Filter1x1Stride1Pad0', 'ConvBwdWeightDefault': 'Default',
          'ConvBwdDataDefault': 'Default', 'ConvFwdDefault': 'Default', 'ConvBwdWeightFilter1x1Pad0': 'Filter1x1Pad0'}
    if v in al and al[v] in names: return al[v]
    raise ValueError('spec ' + v)
def gemm(v):
    v = v.split('::')[-1]
    for n in GEMM:
        if v in (n, 'Gemm' + n): return n
    raise ValueError('gemm ' + v)
def num(v):
    if v is None: raise ValueError('none')
    if v.startswith('DEFAULT:'): v = v[8:]
    v = v.strip()
    if v in ('true',): return 1
    if v in ('false',): return 0
    return int(eval(v.replace('/', '//')))
def sched(v):
    if v is None or 'Intrawave' in v: return 'Intrawave'
    if 'Interwave' in v: return 'Interwave'
    raise ValueError('sched ' + v)
def ver(v):
    if v is None: return 1
    m = re.search(r'v(\d)', v)
    if not m: raise ValueError('ver ' + v)
    return int(m.group(1))
def g(d, *names, default=None):
    for n in names:
        if n in d and d[n] is not None: return d[n]
    if default is not None: return default
    raise KeyError(names)
SIZE = {'f32': 4, 'f16': 2, 'bf16': 2, 'int8': 1}
def prefetch(ver_, block, m, n, kpb, es):
    if ver_ == 1: return 1
    if ver_ == 2:
        wgp = max(4 * 64 // block, 1)
        f = -(-(32768 // wgp) // ((m * es + n * es) * kpb))
        return f if 2 <= f <= 8 else (8 if f > 8 else 2)
    return {3: 2, 4: 3, 5: 3}[ver_]
def record(dev, d, t):
    es = SIZE[t]
    if dev == 'EXPLICIT':
        r = dict(kind='WrwExplicit', block=num(d['BlockSize']), m=num(d['MPerBlock']), n=num(d['NPerBlock']),
                 k=num(d['KPerBlock']), ak1=num(d['AK1']), bk1=num(d['BK1']), xm=num(d['MPerXDL']),
                 xn=num(d['NPerXDL']), mr=num(d['MXdlPerWave']), nr=num(d['NXdlPerWave']), spec='Default',
                 gs=gemm(d['GemmSpec']), avd=num(d['ABlockTransferSrcVectorDim']),
                 asv=num(d['ABlockTransferSrcScalarPerVector']), bvd=num(d['BBlockTransferSrcVectorDim']),
                 bsv=num(d['BBlockTransferSrcScalarPerVector']),
                 csv=num(re.sub(r'S<\s*(\d+).*', r'\1', d['CDEShuffleBlockTransferScalarPerVectors'])),
                 ngm=1, sched=sched(d.get('BlkGemmPipeSched')), ver=ver(d.get('BlkGemmPipelineVer')), adst=0, bdst=0,
                 cshm=num(d['CShuffleMXdlPerWavePerShuffle']), cshn=num(d['CShuffleNXdlPerWavePerShuffle']))
        lay = d['_exp']
        r['pf'] = prefetch(r['ver'], r['block'], r['m'], r['n'], r['k'], es)
        lays = ''.join(d[x].strip()[0] for x in ('ALayout', 'BLayout', 'CLayout'))
        r['s'] = 'DeviceGroupedConvBwdWeight_Explicit_Xdl<DeviceBatchedGemmXdlUniversal<%s, %s> BlkSize: %d, BlkTile: %dx%dx%d, WaveTile: %dx%d, WaveMap: %dx%d, VmemReadVec: %dx%d, BlkGemmPipelineScheduler: %s, BlkGemmPipelineVersion: v%d, BlkGemmPipelinePrefetchStages: %d>' % (
            r['gs'], lays, r['block'], r['m'], r['n'], r['k'], r['xm'], r['xn'], r['mr'], r['nr'], r['asv'], r['bsv'],
            r['sched'], r['ver'], r['pf'])
        return r
    base = dict(block=num(d['BlockSize']), m=num(d['MPerBlock']), n=num(d['NPerBlock']),
                xm=num(d['MPerXDL']), xn=num(d['NPerXDL']), mr=num(d['MXdlPerWave']), nr=num(d['NXdlPerWave']),
                cshm=num(d['CShuffleMXdlPerWavePerShuffle']), cshn=num(d['CShuffleNXdlPerWavePerShuffle']),
                sched=sched(d.get('BlkGemmPipeSched')), ver=ver(d.get('BlkGemmPipelineVer')),
                ngm=num(g(d, 'NumGroupsToMerge', default='1')))
    if dev.startswith('DeviceGroupedConvFwd'):
        kind = {'DeviceGroupedConvFwdMultipleABD_Xdl_CShuffle': 'FwdAbd',
                'DeviceGroupedConvFwdMultipleABD_Xdl_CShuffle_V3': 'FwdV3',
                'DeviceGroupedConvFwdMultipleD_Xdl_CShuffle_Large_Tensor': 'FwdLarge'}[dev]
        dl = num(d.get('DirectLoad') or 'false') if kind == 'FwdV3' else 0
        if dl: kind = 'FwdV3Direct'
        r = dict(base, kind=kind, k=num(d['KPerBlock']), ak1=num(d['AK1']), bk1=num(d['BK1']),
                 spec=spec(d['ConvForwardSpecialization'], FWD_SPEC, 'ConvFwd'), gs=gemm(d['GemmSpec']),
                 avd=num(d['ABlockTransferSrcVectorDim']), asv=num(d['ABlockTransferSrcScalarPerVector']),
                 bvd=num(d['BBlockTransferSrcVectorDim']), bsv=num(d['BBlockTransferSrcScalarPerVector']),
                 csv=num(d['CDEBlockTransferScalarPerVector_NPerBlock']), adst=num(d['ABlockTransferDstScalarPerVector_AK1']),
                 bdst=num(d['BBlockTransferDstScalarPerVector_BK1']))
        if kind == 'FwdAbd' and d.get('LoopSched') and 'Interwave' in d['LoopSched']:
            r['sched'] = 'Interwave'
        name = dev + ('_DirectLoad' if dl else '')
        head = '%s<%d, %d, %d, %d, %s, %d, %d, %d, %d, %d, %d, %d, %d, %d' % (
            name, r['block'], r['m'], r['n'], r['k'], r['spec'], r['xm'], r['xn'], r['mr'], r['nr'], r['asv'], r['bsv'],
            r['csv'], r['cshm'], r['cshn'])
        if kind == 'FwdAbd': r['s'] = head + ', %d>' % r['ngm']
        elif kind == 'FwdLarge': r['s'] = head + '>'
        else: r['s'] = head + ', BlkGemmPipelineScheduler: %s, BlkGemmPipelineVersion: v%d>' % (r['sched'], r['ver'])
        r['pf'] = prefetch(r['ver'], r['block'], r['m'], r['n'], r['k'], es) if kind.startswith('FwdV3') else num(g(d, 'NumGemmKPrefetchStage', default='1'))
        return r
    if dev.startswith('DeviceGroupedConvBwdData'):
        r = dict(base, kind='BwdV1', k=num(d['KPerBlock']), ak1=num(d['AK1']), bk1=num(d['BK1']),
                 spec=spec(d['ConvBackwardDataSpecialization'], BWD_SPEC, 'ConvBwdData'),
                 gs=['Default', 'MPadding', 'NPadding', 'MNPadding'][num(d['DoPadGemmM']) + 2 * num(d['DoPadGemmN'])],
                 avd=num(d['ABlockTransferSrcVectorDim']), asv=num(d['ABlockTransferSrcScalarPerVector']),
                 bvd=num(d['BBlockTransferSrcVectorDim']), bsv=num(d['BBlockTransferSrcScalarPerVector']),
                 csv=num(d['CDEBlockTransferScalarPerVector_NPerBlock']), adst=num(d['ABlockTransferDstScalarPerVector_AK1']),
                 bdst=num(d['BBlockTransferDstScalarPerVector_BK1']), pf=num(g(d, 'NumGemmKPrefetchStage', default='1')))
        if d.get('LoopSched') and 'Interwave' in d['LoopSched']: r['sched'] = 'Interwave'
        r['s'] = '%s<%d, %d, %d, %d, %d, %d, %s, %d, %d, %d, %d, %d, %d, %d, %d>' % (
            dev, r['block'], r['m'], r['n'], r['k'], r['ak1'], r['bk1'], r['spec'], r['xm'], r['xn'], r['mr'], r['nr'],
            r['asv'], r['bsv'], r['cshm'], r['cshn'])
        return r
    kind = {'DeviceGroupedConvBwdWeight_Xdl_CShuffle': 'WrwXdl', 'DeviceGroupedConvBwdWeight_Xdl_CShuffleV3': 'WrwV3',
            'DeviceGroupedConvBwdWeightMultipleD_Xdl_CShuffle': 'WrwMultiD',
            'DeviceGroupedConvBwdWeightTwoStage_Xdl_CShuffle': 'WrwTwoStage'}[dev]
    k = num(g(d, 'K0PerBlock', 'KPerBlock'))
    r = dict(base, kind=kind, k=k, ak1=num(d['K1']), bk1=num(d['K1']),
             spec=spec(d['ConvBackwardWeightSpecialization'], WRW_SPEC, 'ConvBwdWeight'), gs='Default',
             avd=num(d['ABlockTransferSrcVectorDim']), asv=num(d['ABlockTransferSrcScalarPerVector']),
             bvd=num(d['BBlockTransferSrcVectorDim']), bsv=num(d['BBlockTransferSrcScalarPerVector']),
             csv=num(d['CBlockTransferScalarPerVector_NWaveNPerXdl']), adst=num(d['ABlockTransferDstScalarPerVector_K1']),
             bdst=num(d['BBlockTransferDstScalarPerVector_K1']))
    if kind in ('WrwXdl', 'WrwMultiD'): r['pf'] = 1
    else: r['pf'] = prefetch(r['ver'], r['block'], r['m'], r['n'], k, es)
    head = '%s<%d, %d, %d, %d, %s, %d, %d, %d, %d, %d, %d, %d, %d, %d, %d' % (
        dev, r['block'], r['m'], r['n'], k, r['spec'], r['ak1'], r['mr'], r['nr'], r['asv'], r['adst'], r['bsv'],
        r['bdst'], r['cshm'], r['cshn'], r['csv'])
    if kind == 'WrwTwoStage':
        r['s'] = head + ', BlkGemmPipelineScheduler: %s, BlkGemmPipelineVersion: v%d, %d>' % (r['sched'], r['ver'], r['ngm'])
    else:
        r['s'] = head + '>'
    return r

# ----- Rust table -----

SPEC = {'Default': 0, 'Filter1x1Pad0': 1, 'Filter1x1Stride1Pad0': 2, 'OddC': 3, 'Filter3x3': 4}
FIELDS = ['block', 'm', 'n', 'k', 'ak1', 'bk1', 'xm', 'xn', 'mr', 'nr', 'spec', 'gs', 'avd', 'asv', 'bvd', 'bsv', 'csv',
          'ngm', 'sched', 'ver', 'adst', 'bdst', 'cshm', 'cshn', 'pf']
TY = {'f32': 'miopenFloat', 'f16': 'miopenHalf', 'bf16': 'miopenBFloat16', 'int8': 'miopenInt8'}
uniq = {}; order = []; factories = []
for key, insts, missing in res:
    idx = []
    for dev, d, l, _ in insts:
        r = record(dev, d, key[2])
        vals = []
        for f in FIELDS:
            v = r[f]
            if f == 'spec': v = SPEC[v]
            elif f == 'gs': v = GEMM.index(v)
            elif f == 'sched': v = 0 if v == 'Intrawave' else 1
            vals.append(v)
        k = (r['kind'], r['s'], tuple(vals))
        if k not in uniq:
            uniq[k] = len(order); order.append(k)
        idx.append(uniq[k])
    factories.append((key, idx))
out = []
out.append('//! Generated from composable_kernel\'s instance lists by `crates/zlocm-dnn/gen/ck_instances.py`; do not edit.')
out.append('//! Each grouped-convolution instance MIOpen\'s CK solvers search on gfx950 ([`INSTS`]: device operation, type')
out.append('//! string, template parameters) and each factory\'s instances in `GetInstances` order ([`LISTS`]).')
out.append('')
out.append('use super::algo::Dir;')
out.append('use super::ck_grouped::{AlphaBeta, Inst, Kind::*};')
out.append('use zlocm_dnn_sys::miopenDataType_t::*;')
out.append('')
out.append('#[rustfmt::skip]')
out.append('pub(super) static INSTS: [Inst; %d] = [' % len(order))
for kind, s, vals in order:
    out.append('    Inst::new(%s, "%s", [%s]),' % (kind, s, ', '.join(map(str, vals))))
out.append('];')
out.append('')
out.append('/// The instances of each (direction, spatial dimensions, data type, alpha-beta case) factory, as [`INSTS`] indices.')
out.append('#[rustfmt::skip]')
out.append('pub(super) static LISTS: [(Dir, usize, u32, AlphaBeta, &[u16]); %d] = [' % len(factories))
DIR = {'fwd': 'Dir::Fwd', 'bwd': 'Dir::BwdData', 'wrw': 'Dir::BwdFilter'}
AB = {'def': 'AlphaBeta::Default', 'bilinear': 'AlphaBeta::Bilinear', 'scale': 'AlphaBeta::Scale',
      'bias_clamp': 'AlphaBeta::BiasClamp', 'clamp': 'AlphaBeta::Clamp', 'scaleadd_relu': 'AlphaBeta::ScaleAddRelu'}
for (d, nd, t, ab), idx in factories:
    out.append('    (%s, %d, %s, %s, &[' % (DIR[d], nd, TY[t], AB[ab]))
    for i in range(0, len(idx), 24):
        out.append('        ' + ', '.join(map(str, idx[i:i + 24])) + ',')
    out.append('    ]),')
out.append('];')
open(sys.argv[2], 'w').write('\n'.join(out) + '\n')

# ----- Origins (for the tests) -----

types = []; tindex = {}; forigins = []
for key, insts, missing in res:
    pos = []
    for *_, (o, i) in insts:
        if o not in tindex:
            tindex[o] = len(types); types.append(o)
        pos.append((tindex[o], i))
    forigins.append(pos)
def lit(t):
    return '"' + t.replace('\\', '\\\\').replace('"', '\\"').replace('\n', '\\n') + '"'
out = []
out.append('// Generated from composable_kernel\'s instance lists by `crates/zlocm-dnn/gen/ck_instances.py`; do not edit.')
out.append('// Where each instance of zlocm-dnn\'s CK factories (`conv/ck_table.rs`\'s `LISTS`, in its order) comes from in')
out.append('// composable_kernel\'s headers, for the tests that compile composable_kernel\'s own code for an instance.')
out.append('')
out.append('/// The instance types the factories add: (the headers declaring them, one per line; the C++ type in')
out.append('/// `ck::tensor_operation::device::instance` of the instance at position `{}` of an instance list).')
out.append('#[rustfmt::skip]')
out.append('pub static TYPES: [(&str, &str); %d] = [' % len(types))
for h, t in types:
    out.append('    (%s, %s),' % (lit(h), lit(t)))
out.append('];')
out.append('')
out.append('/// Each factory\'s instances in order: ([`TYPES`] index, position in its instance list).')
out.append('#[rustfmt::skip]')
out.append('pub static FACTORIES: [&[(u16, u16)]; %d] = [' % len(forigins))
for pos in forigins:
    out.append('    &[')
    for i in range(0, len(pos), 12):
        out.append('        ' + ' '.join('(%d, %d),' % p for p in pos[i:i + 12]))
    out.append('    ],')
out.append('];')
open(sys.argv[3], 'w').write('\n'.join(out) + '\n')
print(len(order), len(factories), len(types))
