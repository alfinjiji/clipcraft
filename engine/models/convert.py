"""Converts MediaPipe's networks to ONNX: convert.py in.tflite out.onnx

Needs the packages tflite, onnx and numpy. Handles only what these networks use."""
import sys, numpy as np, onnx, tflite
from onnx import helper as h, numpy_helper as nh, TensorProto as T
m = tflite.Model.GetRootAsModel(open(sys.argv[1], 'rb').read(), 0); g = m.Subgraphs(0)
ops = {v: k for k, v in vars(tflite.BuiltinOperator).items() if isinstance(v, int)}
nodes, inits, const, flat = [], [], {}, set()
def data(i):
    t = g.Tensors(i); b = m.Buffers(t.Buffer()).DataAsNumpy()
    if isinstance(b, int) or len(b) == 0: return None
    return np.frombuffer(b.tobytes(), {0: np.float32, 1: np.float16, 2: np.int32}[t.Type()]).reshape(t.ShapeAsNumpy() if t.ShapeLength() else ())
def w(name, a):
    inits.append(nh.from_array(a.astype(np.float32), name)); return name
def inp(i):
    if i in const: a = const[i]
    else:
        a = data(i)
        if a is None: return f't{i}'
    if a.ndim == 4: a = a.transpose(0, 3, 1, 2)
    elif a.ndim == 1: a = a.reshape(1, -1, 1, 1)
    return w(f'c{i}_{len(inits)}', a)
def opt(o, cls):
    x = cls(); t = o.BuiltinOptions(); x.Init(t.Bytes, t.Pos); return x
def act(kind, out):
    if kind == 0: return out, lambda: None
    a = out + '_a'
    def f():
        if kind == 1: nodes.append(h.make_node('Relu', [a], [out]))
        elif kind == 3: nodes.append(h.make_node('Clip', [a, w(a + 'l', np.array(0.)), w(a + 'h', np.array(6.))], [out]))
        else: raise SystemExit(f'activation {kind}')
    return a, f
for k in range(g.OperatorsLength()):
    o = g.Operators(k); c = m.OperatorCodes(o.OpcodeIndex()); custom = c.CustomCode()
    n = custom.decode() if custom else ops[max(c.BuiltinCode(), c.DeprecatedBuiltinCode())]
    I, out = [int(x) for x in o.InputsAsNumpy()], int(o.OutputsAsNumpy()[0]); name = f't{out}'
    val = lambda i: const[i] if i in const else data(i)
    if n == 'DEQUANTIZE': const[out] = data(I[0]).astype(np.float32); continue
    if n in ('CONV_2D', 'DEPTHWISE_CONV_2D'):
        q = opt(o, tflite.Conv2DOptions if n == 'CONV_2D' else tflite.DepthwiseConv2DOptions)
        k_ = val(I[1]); depth = n != 'CONV_2D'
        k_ = k_.transpose(3, 0, 1, 2) if depth else k_.transpose(0, 3, 1, 2)
        a, f = act(q.FusedActivationFunction(), name)
        nodes.append(h.make_node('Conv', [inp(I[0]), w(f'w{k}', k_), w(f'b{k}', val(I[2]))], [a], strides=[q.StrideH(), q.StrideW()],
            dilations=[q.DilationHFactor(), q.DilationWFactor()], group=k_.shape[0] if depth else 1, auto_pad='VALID' if q.Padding() else 'SAME_UPPER')); f()
    elif n in ('ADD', 'MUL'):
        q = opt(o, tflite.AddOptions if n == 'ADD' else tflite.MulOptions); a, f = act(q.FusedActivationFunction(), name)
        nodes.append(h.make_node(n.title(), [inp(i) for i in I], [a])); f()
    elif n == 'PRELU':
        nodes.append(h.make_node('PRelu', [inp(I[0]), w(f'p{k}', val(I[1]).reshape(-1, 1, 1))], [name]))
    elif n == 'MAX_POOL_2D':
        q = opt(o, tflite.Pool2DOptions)
        nodes.append(h.make_node('MaxPool', [inp(I[0])], [name], kernel_shape=[q.FilterHeight(), q.FilterWidth()],
            strides=[q.StrideH(), q.StrideW()], auto_pad='VALID' if q.Padding() else 'SAME_UPPER'))
    elif n == 'PAD':
        p = val(I[1])[[0, 3, 1, 2]]
        inits.append(nh.from_array(np.concatenate([p[:, 0], p[:, 1]]).astype(np.int64), f'pad{k}'))
        nodes.append(h.make_node('Pad', [inp(I[0]), f'pad{k}'], [name]))
    elif n == 'RESHAPE':  # keeps the original order of values
        inits.append(nh.from_array(np.array(g.Tensors(out).ShapeAsNumpy(), np.int64), f'shape{k}'))
        nodes.append(h.make_node('Transpose', [inp(I[0])], [name + 'n'], perm=[0, 2, 3, 1]))
        nodes.append(h.make_node('Reshape', [name + 'n', f'shape{k}'], [name])); flat.add(out)
    elif n == 'RELU': nodes.append(h.make_node('Relu', [inp(I[0])], [name]))
    elif n == 'LOGISTIC': nodes.append(h.make_node('Sigmoid', [inp(I[0])], [name]))
    elif n == 'HARD_SWISH':
        nodes.append(h.make_node('HardSigmoid', [inp(I[0])], [name + 'h'], alpha=1 / 6, beta=.5)); nodes.append(h.make_node('Mul', [inp(I[0]), name + 'h'], [name]))
    elif n in ('MEAN', 'AVERAGE_POOL_2D'):
        s, d = g.Tensors(I[0]).ShapeAsNumpy(), g.Tensors(out).ShapeAsNumpy()
        assert list(d[1:3]) == [1, 1], (s, d)
        nodes.append(h.make_node('GlobalAveragePool', [inp(I[0])], [name]))
    elif n == 'RESIZE_BILINEAR':
        q = opt(o, tflite.ResizeBilinearOptions); s, d = g.Tensors(I[0]).ShapeAsNumpy(), g.Tensors(out).ShapeAsNumpy()
        mode = 'align_corners' if q.AlignCorners() else 'half_pixel' if q.HalfPixelCenters() else 'asymmetric'; print(mode, s, d)
        nodes.append(h.make_node('Resize', [inp(I[0]), '', w(f's{k}', np.array([1, 1, d[1] / s[1], d[2] / s[2]]))], [name], mode='linear', coordinate_transformation_mode=mode))
    elif n == 'Convolution2DTransposeBias':  # out channels, height, width, in channels
        k_ = val(I[1])
        nodes.append(h.make_node('ConvTranspose', [inp(I[0]), w(f'w{k}', k_.transpose(3, 0, 1, 2)), w(f'b{k}', val(I[2]).reshape(-1))], [name], strides=[2, 2]))
    else: raise SystemExit(n)
def v(i):
    s = [int(x) for x in g.Tensors(i).ShapeAsNumpy()]
    if len(s) == 2: s = [s[0], 1, 1, s[1]]
    return h.make_tensor_value_info(f't{i}', T.FLOAT, s if i in flat else [s[0], s[3], s[1], s[2]])
graph = h.make_graph(nodes, 'net', [v(g.Inputs(0))], [v(g.Outputs(i)) for i in range(g.OutputsLength())], inits)
mod = h.make_model(graph, opset_imports=[h.make_opsetid('', 13)], ir_version=8)
onnx.checker.check_model(mod); onnx.save(mod, sys.argv[2])
