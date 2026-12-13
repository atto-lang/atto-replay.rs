"""Validate experimental Java guest witness receipts; never certify execution."""
import hashlib
import json
import unittest

LIMIT = 16 * 1024
WITNESS = b'REPLAY-PASS|capacity\nREPLAY-FAIL|generation\n'


def sha(data):
    return hashlib.sha256(data).hexdigest()


def canonical(value):
    return (json.dumps(value, sort_keys=True, separators=(',', ':'), ensure_ascii=True) + '\n').encode('ascii')


def unique(pairs):
    result = {}
    for key, value in pairs:
        if key in result:
            raise ValueError('duplicate key')
        result[key] = value
    return result


def expected_payload(head, tree, fixture_sha, library_sha):
    for value, size in ((head, 40), (tree, 40), (fixture_sha, 64), (library_sha, 64)):
        if type(value) is not str or len(value) != size or any(c not in '0123456789abcdef' for c in value):
            raise ValueError('invalid expected identity')
    return {'schema': 'atto.guest-failure-witness/1', 'backend': 'java',
            'execution_mode': 'jvm-launcher', 'source_head': head, 'source_tree': tree,
            'fixture_sha256': fixture_sha, 'library_sha256': library_sha,
            'property_id': 'generation', 'outcome': 'reproduced-failure',
            'attempts': [{'exit': 1, 'witness_sha256': sha(WITNESS)} for _ in range(2)],
            'scheduler_replay': False, 'full_guest_aot': False}


def envelope(payload):
    return canonical({'payload': payload, 'payload_sha256': sha(canonical(payload))})


def validate(raw, head, tree, fixture_sha, library_sha):
    if type(raw) is not bytes or len(raw) > LIMIT:
        raise ValueError('receipt budget')
    try:
        obj = json.loads(raw, object_pairs_hook=unique)
    except (ValueError, RecursionError) as exc:
        raise ValueError('invalid receipt') from exc
    # Exact canonical bytes also avoid bool/int equality and extra fields.
    expected = expected_payload(head, tree, fixture_sha, library_sha)
    if type(obj) is not dict or raw != envelope(expected):
        raise ValueError('receipt mismatch')
    return 'metadata-valid-only'


class ReceiptTests(unittest.TestCase):
    ids = ('a' * 40, 'b' * 40, sha(b'guest'), sha(b'library'))

    def test_identity_and_scope(self):
        payload = expected_payload(*self.ids)
        raw = envelope(payload)
        self.assertEqual(validate(raw, *self.ids), 'metadata-valid-only')
        for i in range(4):
            ids = list(self.ids)
            ids[i] = 'f' * len(ids[i])
            with self.assertRaises(ValueError):
                validate(raw, *ids)
        for key, value in [('scheduler_replay', True), ('full_guest_aot', True),
                           ('outcome', 'pass'), ('backend', 'llvm'), ('schema', 'other'),
                           ('attempts', []), ('property_id', 'different')]:
            with self.assertRaises(ValueError):
                validate(envelope({**payload, key: value}), *self.ids)

    def test_encoding_and_tampering(self):
        payload = expected_payload(*self.ids)
        raw = envelope(payload)
        changed = {**payload, 'attempts': [{'exit': True, 'witness_sha256': sha(WITNESS)}] * 2}
        for invalid in (raw[:-1], raw + b' ', b' ' * (LIMIT + 1),
                        b'{"payload":null,' + raw[1:], envelope(changed),
                        raw.replace(b'generation', b'wrong')):
            with self.assertRaises(ValueError):
                validate(invalid, *self.ids)


if __name__ == '__main__':
    unittest.main()
