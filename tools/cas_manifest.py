"""Offline CAS experiment for trusted, successful Rattle proof builds."""

from compression import zstd
from hashlib import sha256
import json
import os
from pathlib import Path
import re
import stat
import tempfile


def canonical(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), allow_nan=False).encode()


def digest(data):
    return sha256(data).hexdigest()


def require(condition, why):
    if not condition:
        raise ValueError(why)


class Store:
    """The caller pins (SHA-256, raw size) references outside the store."""

    def __init__(self, root):
        self.root = Path(root)
        self.root.mkdir(parents=True, exist_ok=True)

    def path(self, key):
        require(isinstance(key, str) and re.fullmatch("[0-9a-f]{64}", key), "bad address")
        return self.root / key

    def get(self, ref):
        key, size = ref
        require(type(size) is int and size >= 0, "bad size")
        fd = os.open(self.path(key), os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
        with os.fdopen(fd, "rb") as f:
            require(stat.S_ISREG(os.fstat(fd).st_mode), "not a regular file")
            # ZSTD_COMPRESSBOUND from zstd.h, for single-shot frames.
            limit = size + (size >> 8) + (max(0, (128 << 10) - size) >> 11)
            frame = f.read(limit + 1)
        require(len(frame) <= limit, "excess compressed bytes")
        reader = zstd.ZstdDecompressor()
        data = reader.decompress(frame, max_length=size + 1)
        require(reader.eof and not reader.unused_data, "bad frame boundary")
        require(len(data) == size and digest(data) == key, "blob mismatch")
        return data

    def put(self, data):
        ref = (digest(data), len(data))
        path = self.path(ref[0])
        if not os.path.lexists(path):
            # link(2) publishes a closed file like RENAME_NOREPLACE. A loser
            # verifies the winner, including a pre-existing stale entry.
            with tempfile.NamedTemporaryFile(dir=self.root, delete_on_close=False) as tmp:
                tmp.write(zstd.compress(data, level=3))
                tmp.close()
                try:
                    os.link(tmp.name, path)
                    return ref
                except FileExistsError:
                    pass
        self.get(ref)
        return ref


def node(name, build, entries, children, direct=(), wrapper=None):
    """children maps pinned manifest references to verified manifests."""
    axioms = set(direct)
    for child in children.values():
        axioms.update(child["axioms"])
    # Reports and legacy framing belong to the reconstruction recipe only.
    semantic = [name, build, {k: v["core"] for k, v in entries.items()},
                sorted({c["semantic"] for c in children.values()}), sorted(axioms)]
    return dict(schema=1, name=name, build=build, entries=entries, wrapper=wrapper,
                dependencies=sorted(children), direct=sorted(set(direct)), axioms=sorted(axioms),
                semantic=digest(canonical(semantic)))


def walk(store, roots):
    """Read each manifest once. Recompute axiom closure from leaves upwards."""
    seen = {}
    active = set()

    def visit(ref):
        require(ref not in active, "cycle")
        if ref in seen:
            return
        active.add(ref)
        raw = store.get(ref)
        m = json.loads(raw)
        deps = {}
        for child in map(tuple, m["dependencies"]):
            yield from visit(child)
            deps[child] = seen[child]
        expected = node(m["name"], m["build"], m["entries"], deps, m["direct"], m["wrapper"])
        require(raw == canonical(expected), "manifest or axiom closure mismatch")
        active.remove(ref)
        seen[ref] = m
        yield m

    for root in roots:
        yield from visit(tuple(root))


def module(store, data):
    """Split an AnTT 98 file or facade part at the binary kernel-items boundary."""
    require(data.startswith(b"--@ antt-checked 98\n"), "unknown artifact")
    pos = data.index(b"\n--@ body ") + 1
    start = data.index(b"\n", pos) + 1
    require(int(data[pos + len(b"--@ body "):start]) == len(data) - start, "body length")
    fields = {}
    seal = sha256()
    for line in data[:pos].split(b"\n")[:-1]:
        tag, _, value = line[4:].partition(b" ")
        if tag not in (b"head", b"seal", b"digest"):
            seal.update((len(line) + 1).to_bytes(8, "little"))
            seal.update(line)
            seal.update(b"\n")
        fields[tag] = value
    seal.update((len(data) - start).to_bytes(8, "little"))
    seal.update(memoryview(data)[start:])
    require(seal.hexdigest().encode() == fields[b"seal"], "AnTT seal mismatch")
    for field in (b"holes", b"axioms", b"skipped", b"refused"):
        require(fields.get(field, b"[]") == b"[]", "unsupported partial or assumed module")
    reads = fields[b"reads"].split()
    require(reads[0] == b"complete" and len(reads) == 3, "incomplete trace")
    end = len(data) - int(reads[2]) - int(fields[b"shows"]) - int(fields[b"directory"])
    require(start <= end <= len(data), "bad kernel region")
    name = fields[b"module"].decode()
    axioms = [digest(canonical(pair)) for pair in json.loads(fields[b"rests-on"])]
    entry = dict(core=store.put(data[start:end]), offset=start,
                 envelope=store.put(data[:start] + data[end:]))
    return name, entry, axioms


def report(store, entry):
    """Explicit diagnostic query. Never replay a cached elaborator message."""
    body = store.get(entry["core"])
    return f"{digest(body)} ({len(body)} bytes of kernel items)"


def restore(store, manifest, output):
    """Stream exact legacy bytes to a private staging area before calling Rattle."""
    prefix, suffix = manifest["wrapper"]
    output.write(store.get(prefix))
    for entry in manifest["entries"].values():
        header = store.get(entry["envelope"])
        offset = entry["offset"]
        output.write(header[:offset])
        output.write(store.get(entry["core"]))
        output.write(header[offset:])
    output.write(store.get(suffix))


def ingest(store, path, build, children):
    """Read proofs.rt's footer and interface.rs's sorted module table."""
    entries = {}
    direct = set()
    with path.open("rb") as f:
        if path.suffix == ".typing":
            require(f.read() == b"passed\n", "expected sliced typing")
            prefix, suffix = b"passed\n", b""
        else:
            f.seek(-8, os.SEEK_END)
            length = int.from_bytes(f.read(8), "little")
            f.seek(-8 - length, os.SEEK_END)
            numbers = f.read(32)
            header = f.read(int(numbers[16:], 16))
            pos = header.index(0) + 1

            def number():
                nonlocal pos
                pos += 8
                require(pos <= len(header), "short part table")
                return int.from_bytes(header[pos-8:pos], "little")

            start = f.tell()
            f.seek(0)
            prefix = f.read(start)
            for _ in range(number()):
                size = number()
                label = header[pos:pos+size].decode()
                pos += size
                require(not entries or label > next(reversed(entries)), "part order")
                name, entry, axioms = module(store, f.read(number()))
                require(name == label, "wrong module")
                entries[name] = entry
                direct.update(axioms)
            suffix = f.read()
            require(len(suffix) == 40, "unexpected interface footer")
    wrapper = [store.put(prefix), store.put(suffix)]
    m = node(path.name, build, entries, children, direct, wrapper)
    return store.put(canonical(m)), m
