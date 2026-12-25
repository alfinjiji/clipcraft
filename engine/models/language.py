"""Makes the caption file for one more language: language.py tuned.safetensors small-q5_1.bin out.bin

The tuned file holds a Whisper small model that was taught a language. The other is
the plain model from whisper.cpp; it gives the layout, the vocabulary and which parts get smaller.
Needs only numpy. The same files always give the same result, so the app can check it."""
import json, struct, sys, numpy as np

NAMES = {
    "encoder.positional_embedding": "encoder.embed_positions.weight", "decoder.positional_embedding": "decoder.embed_positions.weight",
    "decoder.token_embedding.weight": "decoder.embed_tokens.weight", "encoder.ln_post": "encoder.layer_norm", "decoder.ln": "decoder.layer_norm",
}
PARTS = {
    "attn.query": "self_attn.q_proj", "attn.key": "self_attn.k_proj", "attn.value": "self_attn.v_proj", "attn.out": "self_attn.out_proj",
    "cross_attn.query": "encoder_attn.q_proj", "cross_attn.key": "encoder_attn.k_proj", "cross_attn.value": "encoder_attn.v_proj",
    "cross_attn.out": "encoder_attn.out_proj", "attn_ln": "self_attn_layer_norm", "cross_attn_ln": "encoder_attn_layer_norm",
    "mlp.0": "fc1", "mlp.2": "fc2", "mlp_ln": "final_layer_norm",
}


def original(name):
    """What the tuned file calls a part."""
    if name in NAMES: return "model." + NAMES[name]
    stem, kind = name.rsplit(".", 1)
    if stem in NAMES: return f"model.{NAMES[stem]}.{kind}"
    if ".blocks." in name:
        side, n, part = stem.replace(".blocks.", " ").replace(".", " ", 1).split(" ")
        return f"model.{side}.layers.{n}.{PARTS[part]}.{kind}"
    return "model." + name


def parts(data):
    """The head of a model file, and its parts: name, kind, size, where the numbers are."""
    at = 48
    mels, bins = struct.unpack_from("<2i", data, at); at += 8 + mels * bins * 4
    words, = struct.unpack_from("<i", data, at); at += 4
    for _ in range(words):
        n, = struct.unpack_from("<i", data, at); at += 4 + n
    head, out = at, []
    while at < len(data):
        dims, n, kind = struct.unpack_from("<3i", data, at); at += 12
        shape = struct.unpack_from(f"<{dims}i", data, at); at += 4 * dims
        name = bytes(data[at:at + n]).decode(); at += n
        count = int(np.prod(shape))
        size = {0: count * 4, 1: count * 2, 7: count // 32 * 24}[kind]
        out.append((name, kind, shape, at)); at += size
    return head, out


def smaller(x):
    """Five bits a number, in groups of 32 with a lowest value and a step (ggml's q5_1)."""
    x = x.reshape(-1, 32).astype(np.float32)
    low, high = x.min(1), x.max(1)
    step = (high - low) / np.float32(31)
    inverse = np.divide(np.float32(1), step, out=np.zeros_like(step), where=step != 0)
    q = np.minimum(31, ((x - low[:, None]) * inverse[:, None] + np.float32(0.5)).astype(np.uint8))
    out = np.zeros((len(x), 24), np.uint8)
    out[:, 0:4] = np.stack([step, low], 1).astype("<f2").view(np.uint8).reshape(-1, 4)
    top = ((q >> 4) & 1).astype(np.uint32)
    out[:, 4:8] = (top << np.arange(32, dtype=np.uint32)).sum(1, dtype=np.uint32).astype("<u4").view(np.uint8).reshape(-1, 4)
    out[:, 8:24] = (q[:, :16] & 15) | ((q[:, 16:] & 15) << 4)
    return out.tobytes()


def main(tuned, small, to):
    tuned = np.memmap(tuned, np.uint8, "r")
    n = struct.unpack("<Q", bytes(tuned[:8]))[0]
    index = json.loads(bytes(tuned[8:8 + n]))
    def read(name):
        d = index[name]; a, b = d["data_offsets"]
        kind = {"F32": np.float32, "F16": np.float16}[d["dtype"]]
        return np.frombuffer(bytes(tuned[8 + n + a:8 + n + b]), kind).reshape(d["shape"])
    small = np.memmap(small, np.uint8, "r")
    head, kinds = parts(small)
    with open(to, "wb") as f:
        f.write(bytes(small[:head]))
        for name, kind, shape, _ in kinds:
            x = read(original(name)).astype(np.float32)
            want = tuple(reversed(shape))
            if x.shape != want: x = x.reshape(want)
            f.write(struct.pack("<3i", len(shape), len(name), kind) + struct.pack(f"<{len(shape)}i", *shape) + name.encode())
            f.write({0: lambda: x.astype("<f4").tobytes(), 1: lambda: x.astype("<f2").tobytes(), 7: lambda: smaller(x)}[kind]())


if __name__ == "__main__":
    main(*sys.argv[1:])
