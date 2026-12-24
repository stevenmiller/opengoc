# SPDX-License-Identifier: GPL-3.0-or-later
"""Offline decision tapes. Keep real tapes and engine adapters outside Git.

An adapter owns the clock. advance(point) must reach that exact boundary
or raise. snapshot() returns detached JSON data with ordered rosters etc.
Include stage results and save digests at weekly boundaries. apply() returns
the observed outcome with an integer cost, including on rejection. Report an
empty menu with [] or {}. Missing support must raise.
"""

import json
from random import Random


def canonical(value):
    return json.dumps(value, sort_keys=True, allow_nan=False, separators=(",", ":"))


def freeze(value):
    return json.loads(canonical(value))


def require(obj, *keys):
    if not isinstance(obj, dict) or any(k not in obj for k in keys):
        raise ValueError(f"expected fields {keys}")
    return obj


def observed(value, name, *fields):
    if value is None:
        raise ValueError(f"missing observation: {name}")
    if fields:
        require(value, *fields)
        for field in fields:
            if value[field] is None:
                raise ValueError(f"missing observation: {field}")
    return freeze(value)


def snapshot(engine):
    return observed(engine.snapshot(), "snapshot", "cash", "wages", "rng", "crt")


def menu(engine):
    return observed(engine.available(), "menu")


def record(engine, seed, schedule):
    """Each scheduled policy gets only its own RNG and a copy of the menu.

    Use None for a checkpoint without input. Points are [week, tick, phase]
    with numeric phases in execution order. Equal points allow several inputs.
    """
    return _record(engine, seed, schedule)


def lockstep(reference, candidate, seed, schedule):
    """Record a version 1 tape while comparing both endpoints at each boundary.

    Use the same schedule as record(). Both endpoints receive the chosen input
    before either advances again. Divergence.prefix can be used with replay().
    """
    if candidate is None or candidate is reference:
        raise ValueError("expected a separate comparison endpoint")
    return _record(reference, seed, schedule, candidate)


def _record(engine, seed, schedule, candidate=None):
    if type(seed) is not int:
        raise ValueError("expected an integer policy seed")
    policy = Random(seed)
    tape = dict(version=1, initial=observed(engine.identity, "identity"), seed=seed,
                start=snapshot(engine), steps=[])
    if candidate is not None:
        check_start(candidate, tape)
    for index, (point, choose) in enumerate(schedule):
        step = dict(point=freeze(point))
        validate_time(step["point"], tape["steps"])
        engine.advance(freeze(step["point"]))
        if candidate is not None:
            candidate.advance(freeze(step["point"]))
        step["before"] = snapshot(engine)
        step["menu"] = menu(engine)
        tape["steps"].append(step)
        if candidate is not None:
            difference = first_difference("before", step["before"], snapshot(candidate))
            if difference is None:
                difference = first_difference("menu", step["menu"], menu(candidate))
            if difference is not None:
                step.update(action=None, result=None, after=snapshot(engine))
                raise_divergence(tape, index, difference)
        action = choose(policy, freeze(step["menu"])) if choose is not None else None
        step["action"] = freeze(action)
        step["result"] = apply(engine, step["action"])
        if candidate is not None:
            result = apply(candidate, step["action"])
        step["after"] = snapshot(engine)
        if candidate is not None:
            check(tape, index, "result", step["result"], result)
            check(tape, index, "after", step["after"], snapshot(candidate))
    return tape


def validate_time(point, previous):
    if (not isinstance(point, list) or len(point) != 3
            or any(type(n) is not int or n < 0 for n in point)
            or (previous and point < previous[-1]["point"])):
        raise ValueError("invalid decision time")


def apply(engine, action):
    if action is None:
        return None
    require(action, "action", "target", "args")
    result = require(freeze(engine.apply(freeze(action))), "accepted", "cost")
    if type(result["accepted"]) is not bool:
        raise ValueError("unknown action outcome")
    if type(result["cost"]) is not int:
        raise ValueError("expected an observed integer cost")
    return result


class Divergence(AssertionError):
    def __init__(self, index, field, expected, actual, prefix):
        super().__init__(f"step {index} {field}: expected {expected!r}, got {actual!r}")
        self.index, self.field, self.prefix = index, field, prefix
        self.expected, self.actual = expected, actual


def first_difference(field, expected, actual):
    if canonical(expected) == canonical(actual):
        return None
    if isinstance(expected, list) and isinstance(actual, list):
        for i, (left, right) in enumerate(zip(expected, actual)):
            difference = first_difference(f"{field}[{i}]", left, right)
            if difference is not None:
                return difference
    if isinstance(expected, dict) and isinstance(actual, dict):
        for key in expected:
            if key in actual:
                difference = first_difference(f"{field}.{key}", expected[key], actual[key])
                if difference is not None:
                    return difference
    return field, expected, actual


def raise_divergence(tape, index, difference):
    prefix = dict(tape, steps=tape["steps"][:index + 1])
    raise Divergence(index, *difference, freeze(prefix))


def check(tape, index, field, expected, actual):
    difference = first_difference(field, expected, actual)
    if difference is not None:
        raise_divergence(tape, index, difference)


def check_start(engine, tape):
    check(tape, -1, "initial", tape["initial"], observed(engine.identity, "identity"))
    check(tape, -1, "start", tape["start"], snapshot(engine))


def replay(engine, tape):
    """Stop before submitting an input if either state or choices differ."""
    require(tape, "version", "initial", "seed", "start", "steps")
    if type(tape["seed"]) is not int or type(tape["version"]) is not int or tape["version"] != 1:
        raise ValueError("unsupported tape")
    if type(tape["steps"]) is not list:
        raise ValueError("tape steps are not a list")
    check_start(engine, tape)
    previous = []
    for index, step in enumerate(tape["steps"]):
        require(step, "point", "before", "menu", "action", "result", "after")
        validate_time(step["point"], previous)
        engine.advance(freeze(step["point"]))
        check(tape, index, "before", step["before"], snapshot(engine))
        check(tape, index, "menu", step["menu"], menu(engine))
        check(tape, index, "result", step["result"], apply(engine, step["action"]))
        check(tape, index, "after", step["after"], snapshot(engine))
        previous.append(step)
