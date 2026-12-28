"""Isolated bounded interpreter for a subset of pure Python. Stdlib only.

The parent keeps expected values. Inputs to this process are untrusted data.
There is no name lookup outside a plain local dictionary and the tables below.
"""

import ast
import json
import math
import operator as op
import sys

ARITH = {
    ast.Add: op.add,
    ast.Sub: op.sub,
    ast.Mult: op.mul,
    ast.Div: op.truediv,
    ast.FloorDiv: op.floordiv,
    ast.Mod: op.mod,
}
COMPARE = {
    ast.Lt: op.lt,
    ast.Gt: op.gt,
    ast.LtE: op.le,
    ast.GtE: op.ge,
    ast.Eq: op.eq,
    ast.NotEq: op.ne,
    ast.In: lambda x, y: x in y,
    ast.NotIn: lambda x, y: x not in y,
}
UNARY = {ast.Not: op.not_, ast.USub: op.neg, ast.UAdd: op.pos}
BUILTIN = {
    "min": min,
    "max": max,
    "abs": abs,
    "round": round,
    "len": len,
    "sorted": sorted,
    "sum": sum,
    "all": all,
    "any": any,
    "int": int,
    "float": float,
    "str": str,
    "bool": bool,
}
STRING = {
    "strip": str.strip,
    "lstrip": str.lstrip,
    "rstrip": str.rstrip,
    "lower": str.lower,
    "upper": str.upper,
    "casefold": str.casefold,
    "split": str.split,
    "join": str.join,
    "replace": str.replace,
    "startswith": str.startswith,
    "endswith": str.endswith,
    "removeprefix": str.removeprefix,
    "removesuffix": str.removesuffix,
    "find": str.find,
    "count": str.count,
    "isdigit": str.isdigit,
    "isalpha": str.isalpha,
    "title": str.title,
}
ALLOWED = (
    ast.Module,
    ast.FunctionDef,
    ast.arguments,
    ast.arg,
    ast.Load,
    ast.Store,
    ast.Name,
    ast.Constant,
    ast.Compare,
    ast.IfExp,
    ast.If,
    ast.Assign,
    ast.Return,
    ast.BinOp,
    ast.BoolOp,
    ast.And,
    ast.Or,
    ast.UnaryOp,
    ast.List,
    ast.Subscript,
    ast.Slice,
    ast.Call,
    ast.Attribute,
    *ARITH,
    *COMPARE,
    *UNARY,
)


def guard(ok):
    if not ok:
        raise ValueError()


def bound(x, depth=0):
    guard(depth <= 5)
    if type(x) is list:
        guard(len(x) <= 256)
        for y in x:
            bound(y, depth + 1)
    elif type(x) is str:
        guard(len(x) <= 4096)
    elif type(x) in (int, float):
        guard(abs(x) < 10**18 and math.isfinite(x))
    else:
        guard(x is None or type(x) is bool)
    if depth == 0:
        guard(len(json.dumps(x, allow_nan=False)) <= 8192)
    return x


def validate(fn):
    nodes = list(ast.walk(fn))
    guard(len(nodes) <= 180)
    for n in nodes:
        guard(type(n) in ALLOWED)
        if isinstance(n, ast.FunctionDef):
            guard(n is fn)
        if isinstance(n, ast.Assign):
            guard(len(n.targets) == 1 and isinstance(n.targets[0], ast.Name))
        if isinstance(n, ast.Name):
            guard(not n.id.startswith("_"))
        if isinstance(n, ast.Attribute):
            guard(n.attr in STRING and any(isinstance(m, ast.Call) and m.func is n for m in nodes))
        if isinstance(n, ast.Call):
            guard(len(n.args) <= 6 and not n.keywords)
            guard(
                isinstance(n.func, ast.Attribute)
                or isinstance(n.func, ast.Name)
                and n.func.id in BUILTIN
            )
        if isinstance(n, ast.Constant):
            bound(n.value)
    return fn


def solve(fn, args):
    env = dict(zip((a.arg for a in fn.args.args), args, strict=True))
    steps = 0

    def visit(n):
        nonlocal steps
        steps += 1
        guard(steps <= 256)
        return bound(expr(n))

    def expr(n):
        if isinstance(n, ast.Constant):
            return n.value
        if isinstance(n, ast.Name):
            return env[n.id]
        if isinstance(n, ast.List):
            return [visit(a) for a in n.elts]
        if isinstance(n, ast.Subscript):
            key = n.slice
            idx = (
                slice(*(visit(x) if x else None for x in (key.lower, key.upper, key.step)))
                if isinstance(key, ast.Slice)
                else visit(key)
            )
            return visit(n.value)[idx]
        if isinstance(n, ast.BinOp):
            x, y = visit(n.left), visit(n.right)
            if not isinstance(n.op, ast.Add):
                guard(type(x) in (int, float) and type(y) in (int, float))
            return ARITH[type(n.op)](x, y)
        if isinstance(n, ast.UnaryOp):
            return UNARY[type(n.op)](visit(n.operand))
        if isinstance(n, ast.BoolOp):
            for item in n.values:
                x = visit(item)
                if bool(x) == isinstance(n.op, ast.Or):
                    break
            return x
        if isinstance(n, ast.IfExp):
            return visit(n.body if visit(n.test) else n.orelse)
        if isinstance(n, ast.Compare):
            x = visit(n.left)
            for operator, right in zip(n.ops, n.comparators, strict=True):
                y = visit(right)
                if not COMPARE[type(operator)](x, y):
                    return False
                x = y
            return True
        if isinstance(n, ast.Call):
            values = [visit(a) for a in n.args]
            if isinstance(n.func, ast.Name):
                guard(n.func.id not in env)
                if n.func.id == "round" and len(values) >= 2:
                    guard(abs(values[1]) <= 20)
                return BUILTIN[n.func.id](*values)
            receiver = visit(n.func.value)
            guard(type(receiver) is str)
            if n.func.attr == "replace" and len(values) >= 2:
                guard((len(receiver) + 1) * (len(values[1]) + 1) <= 32768)
            if n.func.attr == "join" and values:
                guard(len(receiver) * len(values[0]) <= 16384)
            return STRING[n.func.attr](receiver, *values)
        raise ValueError()

    def block(lines):
        for line in lines:
            if isinstance(line, ast.Assign):
                env[line.targets[0].id] = visit(line.value)
            elif isinstance(line, ast.Return):
                return True, visit(line.value) if line.value else None
            elif isinstance(line, ast.If):
                returned, value = block(line.body if visit(line.test) else line.orelse)
                if returned:
                    return True, value
            else:
                raise ValueError()
        return False, None

    return block(fn.body)[1]


def main():
    if sys.platform.startswith("linux"):
        import resource

        resource.setrlimit(resource.RLIMIT_AS, (128 << 20, 128 << 20))
        resource.setrlimit(resource.RLIMIT_CPU, (2, 2))
        resource.setrlimit(resource.RLIMIT_FSIZE, (0, 0))
    request = json.loads(sys.stdin.buffer.read(512_001))
    fn = validate(ast.parse(request["code"]).body[0])
    out = []
    for args in request["inputs"]:
        try:
            out.append({"value": solve(fn, args)})
        except (ValueError, TypeError, KeyError, ArithmeticError, IndexError, RecursionError):
            out.append({"error": "invalid operation"})
    print(json.dumps(out, allow_nan=False))


if __name__ == "__main__":
    try:
        main()
    except Exception:
        sys.exit(2)
