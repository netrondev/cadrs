#!/usr/bin/env python3
"""Check that every Lean name the documents cite is declared in the library.

A name is text in `code` that has the form of a Lean identifier. A citation may leave off
leading namespaces. File names are passed over, and so are the few other words in `code`,
listed below.
"""
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
DOCUMENTS = ["papers/exact-trim.md", "BRep/README.md"]
NOT_OURS = {"code", "sorry", "frontier", "propext", "Quot.sound", "Classical.choice", "BRep", "Sweep",
            "bubblewrap", "elan", "comparator"}

DECL = re.compile(r"^(?:@\[[^\]]*\]\s*)?(?:private |protected |noncomputable )*"
                  r"(?:theorem|lemma|def|abbrev|structure|inductive)\s+(\S+)", re.M)


def declared():
    names = set()
    for path in (ROOT / "BRep").rglob("*.lean"):
        stack = []
        for line in path.read_text().split("\n"):
            word, _, arg = line.partition(" ")
            if word == "namespace":
                stack.append(arg.strip())
            elif word == "section":
                stack.append("")
            elif word == "end" and stack:
                stack.pop()
            m = DECL.match(line)
            if m:
                full = ".".join([n for n in stack if n] + [m.group(1)])
                parts = full.split(".")
                names.update(".".join(parts[i:]) for i in range(len(parts)))
    return names


def main():
    names = declared()
    bad = []
    count = 0
    for doc in DOCUMENTS:
        text = (ROOT / doc).read_text()
        text = re.sub(r"```.*?```", "", text, flags=re.S)
        for n, line in enumerate(text.split("\n"), start=1):
            for cited in re.findall(r"`([^`]+)`", line):
                if not re.fullmatch(r"[A-Za-z_][\w'.]*", cited) or cited in NOT_OURS:
                    continue
                if re.search(r"\.(lean|py|sh|md|yaml|json|toml)$", cited):
                    continue
                count += 1
                if cited not in names:
                    bad.append(f"{doc}: `{cited}`")
    if bad:
        print("cited but not declared in the library:", *sorted(set(bad)), sep="\n  ")
        sys.exit(1)
    print(f"{count} citations, all declared")


if __name__ == "__main__":
    main()
