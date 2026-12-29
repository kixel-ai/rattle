"""Replay the seven sliced library typing checks from a trusted local Bazel build."""

import argparse
from compression import zstd
import hashlib
import json
import os
from pathlib import Path
import resource
import shutil
import subprocess
import tempfile
import time

from cas_manifest import Store, canonical, digest, ingest, module, require, restore, walk

CRATES = "core os access heap global alloc std".split()
STEPS = ("contracts", "theorem", "typing")
SIDECARS = ("below", "layouts", "records")


def actions(log):
    # --execution_log_json_file emits adjacent JSON objects, one per spawn.
    decoder = json.JSONDecoder()
    data = log.read_text()
    at = 0
    by_name = {}
    while at < len(data):
        action, at = decoder.raw_decode(data, at)
        while at < len(data) and data[at].isspace():
            at += 1
        if action["mnemonic"] not in ("RattleContracts", "RattleTheorem", "RattleTyping"):
            continue
        args = action["commandArgs"]
        name = Path(args[args.index("--output") + 1]).name
        if name in {f"{c}.{s}" for c in CRATES for s in STEPS}:
            require(name not in by_name and not action.get("exitCode", 0), name)
            by_name[name] = (args, {e["name"]: e["value"] for e in action["environmentVariables"]})
    return {f"{c}.{s}": by_name[f"{c}.{s}"] for c in CRATES for s in STEPS}


def file_hash(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def footprint(paths):
    stats = [path.stat() for path in paths]
    return dict(files=len(stats), bytes=sum(s.st_size for s in stats),
                allocated=sum(s.st_blocks * 512 for s in stats))


def measure(label, started, **work):
    print(json.dumps(dict(label=label, seconds=time.monotonic() - started,
                          self_kib=resource.getrusage(resource.RUSAGE_SELF).ru_maxrss,
                          child_kib=resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss,
                          **work)), flush=True)


def pack(bin_dir, commands, paths, work):
    store = Store(work / "blobs")
    build = digest(canonical([file_hash(bin_dir / "rattle"), file_hash(bin_dir / "bazel/logic.hashes")]))
    results = {}
    start = time.monotonic()
    for name, (args, _) in commands.items():
        deps = [Path(a).name for a in args if a.endswith((".contracts", ".theorem"))]
        children = dict(results[d] for d in deps if d != name)
        ref, m = ingest(store, paths[name], build, children)
        require(not m["axioms"], "unexpected axiom")
        results[name] = ref, m
    roots = [results[f"{c}.typing"][0] for c in CRATES]
    (work / "roots").write_bytes(canonical(roots))
    entries = [e for _, m in results.values() for e in m["entries"].values()]
    measure("pack", start, parts=len(entries), cores=len({e["core"] for e in entries}),
            **footprint([work / "roots", *store.root.iterdir()]))
    return roots


def materialize(store, roots, directory, paths):
    made = {}
    for m in walk(store, roots):
        name = m["name"]
        require(name in paths and name not in made and not m["axioms"], name)
        target = directory / name
        with target.open("xb") as f:
            restore(store, m, f)
        made[name] = target
    require(made.keys() == paths.keys(), "missing stages")
    return made


def check(bin_dir, commands, paths, work, roots, variant):
    with tempfile.TemporaryDirectory(dir=work) as scratch:
        directory = Path(scratch)
        for state in ("cold", "warm"):
            # Give each measurement a fresh process and RSS high-water mark.
            pid = os.fork()
            if pid:
                require(os.waitpid(pid, 0)[1] == 0, variant + " trial failed")
                continue
            store = Store(work / "blobs")
            start = time.monotonic()
            inputs = paths
            if variant == "cas":
                inputs = materialize(store, roots, directory, paths)
                for c in CRATES:
                    layout = f"{c}.contracts.layouts"
                    (directory / layout).symlink_to(bin_dir / "library" / c / layout)
            loaded = time.monotonic()
            for crate in CRATES:
                name = crate + ".typing"
                original, env = commands[name]
                args = original.copy()
                # Always invoke the built compiler, with outputs private to this trial.
                require(args[1] == "typing" and "--sliced" in args, name)
                args[0] = str(bin_dir / "rattle")
                for i, a in enumerate(args):
                    if a.endswith((".contracts", ".theorem")):
                        args[i] = str(inputs[Path(a).name])
                output = directory / (name + ".checked")
                args[args.index("--output") + 1] = str(output)
                subprocess.run(args, cwd=bin_dir.parents[2], env=env, check=True)
                require(output.read_bytes() == b"passed\n", name)
            measure(variant + "-" + state, start, checks=len(CRATES), errors=0,
                    load_seconds=loaded - start)
            if variant == "cas":
                for path in inputs.values():
                    path.unlink()
                for p in directory.glob("*.layouts"):
                    p.unlink()
            os._exit(0)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("bin", type=Path, help="bazel-bin")
    parser.add_argument("log", type=Path, help="trusted Bazel execution JSON")
    parser.add_argument("work", type=Path, help="new scratch directory")
    args = parser.parse_args()
    bin_dir, work = args.bin.resolve(), args.work.resolve()
    work.mkdir()
    commands = actions(args.log)
    paths = {name: bin_dir / "library" / name.split(".")[0] / name for name in commands}
    sides = [p.with_name(p.name + "." + s) for p in paths.values()
             if p.suffix == ".contracts" for s in SIDECARS]
    caches = [f for path in paths.values() for f in path.with_name(path.name + ".cache").rglob("*")
              if f.is_file()]
    print(json.dumps(dict(live=footprint(paths.values()), sides=footprint(sides),
                          caches=footprint(caches))), flush=True)
    roots = pack(bin_dir, commands, paths, work)
    store = Store(work / "blobs")
    with tempfile.TemporaryDirectory(dir=work) as scratch:
        outputs = materialize(store, roots, Path(scratch), paths)
        for name, path in outputs.items():
            require(file_hash(path) == file_hash(paths[name]), name)
    print(json.dumps(dict(roundtrips=len(paths), errors=0)), flush=True)
    # Independent disk control, same codec, without changing the encoding.
    with tempfile.TemporaryDirectory(dir=work) as scratch:
        for p in paths.values():
            with p.open("rb") as src, zstd.open(Path(scratch) / p.name, "wb", level=3) as dst:
                shutil.copyfileobj(src, dst)
        print(json.dumps(dict(compressed=footprint(Path(scratch).iterdir()))), flush=True)
    for trial in range(5):
        for variant in (("legacy", "cas") if trial % 2 == 0 else ("cas", "legacy")):
            check(bin_dir, commands, paths, work, roots, variant)
    # Recheck-only files are not part of the live store. Measure importing
    # their cores through the very same adapter after the live comparison.
    count = 0
    start = time.monotonic()
    for p in caches:
        if p.suffix == ".oantt":
            _, e, axioms = module(store, p.read_bytes())
            require(not axioms, str(p))
            store.get(e["core"])
            count += 1
    measure("standalone", start, checked=count, **footprint(store.root.iterdir()))


if __name__ == "__main__":
    main()
