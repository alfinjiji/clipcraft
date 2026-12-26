"""Makes the file for translating captions: translate.py model.safetensors sentencepiece.bpe.model vocab.json tokenization_small100.py out.bin

The model is SMaLL-100, which knows a hundred languages. Every row of its tables becomes one step and
numbers of 8 bits. Needs only numpy. The same files always give the same result, so the app can check it."""
import json, re, struct, sys, numpy as np

LAYERS = 12, 3


def pieces(data):
    """The parts of words with how likely they are, from a SentencePiece file."""
    def number(at):
        out = shift = 0
        while True:
            b = data[at]; at += 1; out |= (b & 127) << shift; shift += 7
            if b < 128: return out, at
    out, at = {}, 0
    while at < len(data):
        tag, at = number(at); n, at = number(at)
        if tag == 10:
            part, i, text, score = data[at:at + n], 0, b"", 0.0
            while i < len(part):
                kind = part[i]; i += 1
                if kind == 10: size = part[i]; text = part[i + 1:i + 1 + size]; i += 1 + size
                elif kind == 21: score, = struct.unpack_from("<f", part, i); i += 4
                else: i += 1
            out[text.decode()] = score
        at += n
    return out


def names():
    yield "shared"
    for side, count in zip(("encoder", "decoder"), LAYERS):
        for i in range(count):
            for kind in ("self_attn", "encoder_attn")[:1 if side == "encoder" else 2]:
                yield f"{side}.layers.{i}.{kind}_layer_norm"
                for p in "qkv": yield f"{side}.layers.{i}.{kind}.{p}_proj"
                yield f"{side}.layers.{i}.{kind}.out_proj"
            for p in ("final_layer_norm", "fc1", "fc2"): yield f"{side}.layers.{i}.{p}"
        yield f"{side}.layer_norm"


def main(model, words, ids, code, to):
    model = np.memmap(model, np.uint8, "r")
    n, = struct.unpack("<Q", bytes(model[:8]))
    index = json.loads(bytes(model[8:8 + n]))
    def read(name):
        d = index["model." + name]; a, b = d["data_offsets"]
        assert d["dtype"] == "F32"
        return np.frombuffer(bytes(model[8 + n + a:8 + n + b]), "<f4").reshape(d["shape"])
    score = pieces(open(words, "rb").read())
    ids = {v: k for k, v in json.load(open(ids, encoding="utf-8")).items()}
    code = open(code, encoding="utf-8").read()
    start = code.index('"m2m100": [')
    languages = re.findall(r'"(\w+)"', code[start:code.index("]", start)])[1:]
    assert len(languages) == 100 and len(ids) == 128004
    with open(to, "wb") as f:
        def even(): f.write(b"\0" * (-f.tell() % 4))
        f.write(b"ClipCraft translation 1\n" + struct.pack("<2I", len(ids), len(languages)))
        for i in range(len(ids)):
            text = ids[i].encode()
            f.write(struct.pack("<fB", score.get(ids[i], -1e9) if i > 3 else -1e9, len(text)) + text)
        for l in languages: f.write(bytes([len(l)]) + l.encode())
        even()
        for name in names():
            x = read(name + ".weight")
            if x.ndim == 2:
                step = np.abs(x).max(1, keepdims=True) / np.float32(127)
                f.write(step.astype("<f4").tobytes())
                f.write(np.rint(np.divide(x, step, out=np.zeros_like(x), where=step != 0)).astype(np.int8).tobytes()); even()
            else:
                f.write(x.tobytes())
            if name != "shared": f.write(read(name + ".bias").tobytes())


if __name__ == "__main__":
    main(*sys.argv[1:])
