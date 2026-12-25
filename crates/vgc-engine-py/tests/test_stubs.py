"""vgc_engine/__init__.pyi says what the compiled module has: the same names, arguments and defaults."""

import ast
from pathlib import Path

import vgc_engine

STUB = ast.parse((Path(__file__).resolve().parents[1] / "python/vgc_engine/__init__.pyi").read_text(encoding="utf-8"))


def signature(f):
    """Like __text_signature__, without `self` and `cls`."""
    a = f.args
    names = [x.arg for x in a.args]
    defaults = [None] * (len(names) - len(a.defaults)) + [ast.literal_eval(d) for d in a.defaults]
    required = len(names) - len(a.defaults)
    out = [(n, i >= required, d) for i, (n, d) in enumerate(zip(names, defaults))]
    return [x for x in out if x[0] not in ("self", "cls")]


def runtime_signature(text):
    args = ast.parse(f"def f{text.replace('$self, ', '').replace('$self', '')}: ...").body[0]
    return signature(args)


def same(stub, text, where):
    want, got = signature(stub), runtime_signature(text)
    # pyo3 prints `...` for a default it can't show.
    got = [(n, o, w[2] if d is ... else d) for (n, o, d), w in zip(got, want)] if len(got) == len(want) else got
    want = [(n, o, None if d is ... else d) for n, o, d in want]
    got = [(n, o, None if d is ... else d) for n, o, d in got]
    assert want == got, where


def test_module_names_and_signatures():
    functions = {n.name: n for n in STUB.body if isinstance(n, ast.FunctionDef)}
    classes = {n.name: n for n in STUB.body if isinstance(n, ast.ClassDef) and not n.name.startswith("_")}
    public = {n for n in dir(vgc_engine) if not n.startswith("_") and n not in ("vgc_engine", "poke_env")}
    assert public == set(functions) | set(classes)
    for name, f in functions.items():
        same(f, getattr(vgc_engine, name).__text_signature__, name)
    for name, c in classes.items():
        cls = getattr(vgc_engine, name)
        members = {}
        for f in c.body:
            if isinstance(f, ast.FunctionDef):
                members.setdefault(f.name, f)
        new = members.pop("__new__", None)
        if new:
            same(new, cls.__text_signature__, name)
        assert {n for n in vars(cls) if not n.startswith("_")} == {n for n in members if not n.startswith("_")}, name
        for member, f in members.items():
            is_property = any(isinstance(d, ast.Name) and d.id == "property" for d in f.decorator_list)
            text = getattr(getattr(cls, member), "__text_signature__", None)
            assert is_property == (text is None), f"{name}.{member}"
            if text:
                same(f, text, f"{name}.{member}")
