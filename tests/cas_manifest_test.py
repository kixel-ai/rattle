"""Storage-boundary tests. Synthetic bytes here never reach the prover."""

from concurrent.futures import ThreadPoolExecutor
from compression import zstd
import io
import os
import tempfile
import threading
import unittest
from unittest.mock import patch

from tools.cas_manifest import Store, canonical, digest, node, report, restore, walk


class CasManifestTest(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.store = Store(directory.name)

    def save(self, value):
        return self.store.put(canonical(value)), value

    def test_concurrent_publication(self):
        payload = os.urandom(256 * 1024)
        barrier = threading.Barrier(8)
        link = os.link

        def publish(tmp, path):
            barrier.wait()
            link(tmp, path)

        def writer(_):
            ref = self.store.put(payload)
            self.assertEqual(self.store.get(ref), payload)
            return ref

        with patch("os.link", publish), ThreadPoolExecutor(8) as pool:
            refs = set(pool.map(writer, range(8)))
        self.assertEqual(refs, {(digest(payload), len(payload))})
        self.assertEqual(list(self.store.root.iterdir()), [self.store.path(digest(payload))])

    def test_full_address_and_exact_frame(self):
        key, size = self.store.put(b"proof")
        for invalid in [key[-32:], key[:-1], "+" + key[1:], "/" + key[1:]]:
            with self.assertRaisesRegex(ValueError, "bad address"):
                self.store.get((invalid, size))
        path = self.store.path(key)
        frame = path.read_bytes()
        for damaged in [frame[:-1], frame + zstd.compress(b""), zstd.compress(b"other")]:
            path.write_bytes(damaged)
            with self.assertRaises(ValueError):
                self.store.get((key, size))
            with self.assertRaises(ValueError):
                self.store.put(b"proof")
            self.assertEqual(path.read_bytes(), damaged)

    def test_unmovable_stale_destination_never_used_or_replaced(self):
        path = self.store.path(digest(b"current"))
        path.mkdir()
        stale = path / "old"
        stale.write_bytes(b"last run")
        with self.assertRaises(IsADirectoryError):
            self.store.put(b"current")
        self.assertEqual(stale.read_bytes(), b"last run")
        other = self.store.path(digest(b"other"))
        other.symlink_to(stale)
        with self.assertRaises(OSError):
            self.store.put(b"other")

    def test_pass_through_diamond_and_forged_union(self):
        a, b = digest(b"first"), digest(b"second")
        leaf = self.save(node("base", "build", {}, {}, [a]))
        left = self.save(node("left", "build", {}, dict([leaf])))
        right = self.save(node("right", "build", {}, dict([leaf]), [b]))
        root = node("root", "build", {}, dict([left, right]))
        self.assertEqual(canonical(root), canonical(node("root", "build", {}, dict([right, left]))))
        ref, _ = self.save(root)
        loaded = list(walk(self.store, [ref]))
        self.assertEqual(len(loaded), 4)
        self.assertEqual(loaded[-1]["axioms"], sorted([a, b]))
        forged, _ = self.save(dict(root, axioms=[b]))
        with self.assertRaisesRegex(ValueError, "axiom closure"):
            list(walk(self.store, [forged]))
        self.store.path(leaf[0][0]).unlink()
        with self.assertRaises(FileNotFoundError):
            list(walk(self.store, [ref]))

    def test_reconstruction_and_lazy_query_are_separate(self):
        core = self.store.put(b"items")
        empty = self.store.put(b"")
        envelope = self.store.put(b"beforeafter")
        entry = dict(core=core, envelope=envelope, offset=6)
        m = node("stage", "build", {"M": entry}, {}, wrapper=[empty, empty])
        f = io.BytesIO()
        restore(self.store, m, f)
        self.assertEqual(f.getvalue(), b"beforeitemsafter")
        changed = node("stage", "build", {"M": dict(entry, envelope=empty)}, {})
        self.assertNotEqual(canonical(m), canonical(changed))
        self.assertEqual(m["semantic"], changed["semantic"])
        self.store.path(envelope[0]).unlink()
        self.assertIn("5 bytes", report(self.store, entry))
        with self.assertRaises(FileNotFoundError):
            restore(self.store, m, io.BytesIO())

    def test_function_nodes_only_invalidate_their_dependents(self):
        def keys(body):
            leaf = self.save(node("f", "build", {"f": {"core": self.store.put(body)}}, {}))
            caller = node("caller", "build", {}, dict([leaf]))
            other = node("other", "build", {}, {})
            return [m["semantic"] for m in (leaf[1], caller, other)]

        before = keys(b"old")
        after = keys(b"new")
        self.assertEqual([a != b for a, b in zip(before, after)], [True, True, False])
