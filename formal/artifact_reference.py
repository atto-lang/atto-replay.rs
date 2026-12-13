"""Experimental host-only envelope; not the normative wire format."""
import hashlib
import json
import unittest

LIMIT = 1 << 20
MAX_EVENTS = 4096


def canonical(value):
    return json.dumps(value, sort_keys=True, separators=(',', ':'), ensure_ascii=True,
                      allow_nan=False).encode('ascii')


def digest(value):
    return hashlib.sha256(canonical(value)).hexdigest()


def unique(pairs):
    obj = {}
    for key, value in pairs:
        if key in obj:
            raise ValueError('duplicate key')
        obj[key] = value
    return obj


def is_digest(value):
    return isinstance(value, str) and len(value) == 64 and all(c in '0123456789abcdef' for c in value)


def encode(build, events, terminal):
    envelope = {'version': 1, 'build': build, 'events': events,
                'count': len(events), 'terminal': terminal, 'digest': digest(events)}
    raw = canonical(envelope)
    decode(raw, build)
    return raw


def decode(raw, expected_build):
    if not isinstance(raw, bytes) or len(raw) > LIMIT:
        raise ValueError('byte budget')
    try:
        obj = json.loads(raw, object_pairs_hook=unique)
    except (RecursionError, UnicodeError, ValueError) as exc:
        raise ValueError('invalid envelope') from exc
    if type(obj) is not dict or set(obj) != {'version', 'build', 'events', 'count', 'terminal', 'digest'}:
        raise ValueError('fields')
    if type(obj['version']) is not int or obj['version'] != 1:
        raise ValueError('version')
    if not is_digest(expected_build) or obj['build'] != expected_build:
        raise ValueError('build identity')
    events = obj['events']
    if type(events) is not list or len(events) > MAX_EVENTS or type(obj['count']) is not int or obj['count'] != len(events):
        raise ValueError('event count')
    for i, event in enumerate(events):
        if type(event) is not list or len(event) != 4 or type(event[0]) is not int or event[0] != i:
            raise ValueError('event sequence')
        if any(type(field) is not str or not field or len(field) > 256 or any(ord(c) < 32 or ord(c) > 126 for c in field) for field in event[1:]):
            raise ValueError('event field')
    if obj['terminal'] not in ('pass', 'fail'):
        raise ValueError('terminal')
    if obj['digest'] != digest(events) or canonical(obj) != raw:
        raise ValueError('digest or noncanonical bytes')
    return obj


class EnvelopeProperties(unittest.TestCase):
    build = 'a' * 64

    def test_generated_roundtrips_and_mutations(self):
        import random
        for seed in range(1024):
            rng = random.Random(seed)
            events = [[i, 'actor', 'send', str(rng.randrange(1000))] for i in range(seed % 17)]
            raw = encode(self.build, events, 'fail')
            self.assertEqual(decode(raw, self.build)['events'], events)
            with self.assertRaises(ValueError):
                decode(raw, 'b' * 64)
            obj = json.loads(raw)
            for key, bad in [('version', True), ('version', 2), ('count', len(events) + 1), ('digest', '0' * 64), ('terminal', 'skipped')]:
                with self.assertRaises(ValueError):
                    decode(canonical({**obj, key: bad}), self.build)
            with self.assertRaises(ValueError):
                decode(raw[:-1], self.build)
            if events:
                obj['events'][0][3] += 'x'
                with self.assertRaises(ValueError):
                    decode(canonical(obj), self.build)

    def test_duplicate_and_bounds(self):
        raw = encode(self.build, [], 'pass')
        for invalid in [b'{"version":1,' + raw[1:], raw + b' ', b' ' * (LIMIT + 1)]:
            with self.assertRaises(ValueError):
                decode(invalid, self.build)
        with self.assertRaises(ValueError):
            encode(self.build, [[i, 'a', 'k', 'v'] for i in range(MAX_EVENTS + 1)], 'pass')


if __name__ == '__main__':
    unittest.main()
