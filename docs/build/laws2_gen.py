#!/usr/bin/env python3
"""Generates content/laws/deeds.ron and words.ron. Usage: laws2_gen.py <out dir>. The language is in laws_dsl.py; base.ron comes from laws_gen.py."""
import os
import re
import sys
import laws_dsl
from laws_dsl import LAWS, check_links, write

HERE = os.path.dirname(os.path.abspath(__file__))
BASE = set(re.findall(r'law: \(key: "([a-z_]+)"', open(os.path.join(HERE, "../../crates/ws-content/content/laws/base.ron")).read()))

HEAD = """\
// {what}
// Written against ws-law as described in docs/build/law.md. Notes and the stability argument: docs/build/laws.md.
// Checked by crates/ws-content/tests/laws_base.rs. Same language as base.ron (see its header).
// Most of these are sequels: a law fed by `LawActive("parent")` that stands beside its parent with an aspect of its own,
// so a habit kept up grows a second and a third act without the first one going away.
[
"""

import laws2_deeds_a, laws2_deeds_b, laws2_deeds_c  # noqa: E402,F401
n = len(LAWS)
try:
    import laws2_words  # noqa: E402,F401
except ModuleNotFoundError:
    pass

if __name__ == "__main__":
    out = sys.argv[1]
    deeds, words = LAWS[:n], LAWS[n:]
    keys = [l["key"] for l in LAWS]
    assert not (set(keys) & BASE), set(keys) & BASE
    assert len(keys) == len(set(keys)), [k for k in keys if keys.count(k) > 1]
    check_links(LAWS, BASE)
    # every LawActive parent exists
    for l in LAWS:
        for f in l["feeds"]:
            m = re.search(r'LawActive\("([a-z_]+)"\)', f)
            assert not m or m.group(1) in BASE or m.group(1) in keys, (l["key"], m.group(1))
    write(os.path.join(out, "deeds.ron"), HEAD.format(what="What deeds and neglect grow into: second and third acts of the base laws, and laws for machines, lamps, mounts, ruins, kitchens and the sea."), deeds)
    if words: write(os.path.join(out, "words.ron"), HEAD.format(what="What a village's beliefs do to the world: one law or more for every predicate, and for the things people most like to say."), words)
