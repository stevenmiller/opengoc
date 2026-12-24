# SPDX-License-Identifier: GPL-3.0-or-later
"""Synthetic adapter contract tests. No game rules or assets required."""

import json
import unittest

from decision_tape import Divergence, canonical, lockstep, record, replay


class Fixture:
    identity = "synthetic"

    def __init__(self):
        self.state = dict(cash=100, wages=0, roster=[], rng=11, crt=13)
        self.offers = [7, 8]
        self.calls = []
        self.decisions = []

    def advance(self, point):
        self.calls.append(point)
        if point == [1, 0, 0]:
            self.state.update(stage=1, save="checkpoint")

    def snapshot(self):
        return self.state

    def available(self):
        return self.offers

    def apply(self, decision):
        self.decisions.append(decision)
        target = decision["target"]
        if target not in self.offers:
            return dict(accepted=False, cost=0)
        self.offers.remove(target)
        self.state["roster"].append(target)
        self.state["cash"] -= 3
        self.state["wages"] += 2
        return dict(accepted=True, cost=3)


def hire(target):
    return dict(action="hire", target=target, args={})


def example_schedule():
    return [
        ([0, 1, 0], lambda rng, menu: hire(rng.choice(menu))),
        ([0, 1, 0], lambda rng, menu: hire(-1)),
        ([1, 0, 0], None),
    ]


def example():
    return record(Fixture(), 42, example_schedule())


class Decisions(unittest.TestCase):
    def test_steps_must_be_a_list(self):
        for steps in ({}, "", None, 0):
            with self.subTest(steps=steps), self.assertRaisesRegex(ValueError, "not a list"):
                replay(Fixture(), dict(example(), steps=steps))

    def test_round_trip(self):
        tape = json.loads(canonical(example()))
        self.assertEqual(tape, example())
        first, rejected, end = tape["steps"]
        self.assertEqual(first["menu"], [7, 8])
        self.assertEqual(first["before"], tape["start"])
        self.assertEqual(first["after"]["cash"], 97)
        self.assertEqual(first["after"]["wages"], 2)
        self.assertFalse(rejected["result"]["accepted"])
        self.assertEqual(rejected["before"], rejected["after"])
        self.assertEqual(end["after"]["rng"], 11)
        self.assertEqual(end["after"]["crt"], 13)
        replay(Fixture(), tape)

    def test_control(self):
        tape = record(Fixture(), 0, [([1, 0, 0], None)])
        other = Fixture()
        replay(other, tape)
        self.assertEqual(other.state["cash"], 100)
        self.assertEqual(other.state["roster"], [])

    def test_stop_before_action(self):
        tape = example()
        for _ in range(2):
            other = Fixture()
            other.offers.reverse()
            with self.assertRaises(Divergence) as caught:
                replay(other, tape)
            self.assertEqual(caught.exception.field, "menu[0]")
            self.assertEqual(other.calls, [[0, 1, 0]])
            self.assertEqual(other.state["roster"], [])
            tape = caught.exception.prefix
            self.assertEqual(len(tape["steps"]), 1)

    def test_fields(self):
        for i, section, key in [(0, "result", "accepted"), (0, "result", "cost"),
                                (0, "after", "cash"), (1, "after", "roster"),
                                (2, "before", "stage"), (2, "before", "save"),
                                (2, "before", "rng"), (2, "before", "crt")]:
            with self.subTest(section=section, key=key):
                tape = example()
                tape["steps"][i][section][key] = None
                with self.assertRaises(Divergence) as caught:
                    replay(Fixture(), tape)
                self.assertEqual(caught.exception.index, i)
                self.assertEqual(caught.exception.field, f"{section}.{key}")

    def test_identity(self):
        other = Fixture()
        other.identity = "different"
        with self.assertRaises(Divergence):
            replay(other, example())
        self.assertFalse(other.calls)

    def test_missing_support_is_not_a_rejection(self):
        class Unsupported(Fixture):
            def apply(self, decision):
                raise NotImplementedError

        with self.assertRaises(NotImplementedError):
            replay(Unsupported(), example())

    def test_missing_observation(self):
        other = Fixture()
        del other.state["crt"]
        with self.assertRaises(ValueError):
            replay(other, example())

    def test_two_unknown_readings_cannot_establish_a_match(self):
        for key in ("cash", "wages", "rng", "crt", "identity", "menu"):
            with self.subTest(key=key):
                left, right = Fixture(), Fixture()
                for engine in (left, right):
                    if key == "identity":
                        engine.identity = None
                    elif key == "menu":
                        engine.available = lambda: None
                    else:
                        engine.state[key] = None
                with self.assertRaises(ValueError):
                    lockstep(left, right, 0, [([0, 0, 0], None)])
                self.assertFalse(left.decisions or right.decisions)

    def test_rejection_needs_a_measured_cost(self):
        class UnknownCost(Fixture):
            def apply(self, decision):
                return dict(accepted=False, cost=self.cost)

        engine = UnknownCost()
        for cost in (None, False):
            engine.cost = cost
            with self.subTest(cost=cost), self.assertRaises(ValueError):
                record(engine, 0, [([0, 0, 0], lambda rng, menu: hire(-1))])

    def test_seed_required(self):
        with self.assertRaises(ValueError):
            record(Fixture(), None, [])

    def test_backwards(self):
        with self.assertRaises(ValueError):
            record(Fixture(), 1, [([1, 0, 0], None), ([0, 1, 2], None)])


class Lockstep(unittest.TestCase):
    def test_distinct_endpoints_and_initial_state(self):
        reference = Fixture()
        with self.assertRaises(ValueError):
            lockstep(reference, reference, 1, example_schedule())
        candidate = Fixture()
        candidate.identity = "different"
        with self.assertRaises(Divergence) as caught:
            lockstep(reference, candidate, 1, example_schedule())
        self.assertEqual(caught.exception.index, -1)
        self.assertEqual(caught.exception.prefix["steps"], [])
        candidate.identity = reference.identity
        candidate.state["cash"] -= 1
        with self.assertRaises(Divergence) as caught:
            lockstep(reference, candidate, 1, example_schedule())
        self.assertEqual(caught.exception.field, "start.cash")
        self.assertFalse(reference.calls or candidate.calls)

    def test_no_action_weekly_save_difference(self):
        class OtherSave(Fixture):
            def advance(self, point):
                super().advance(point)
                self.state["save"] = "different"

        reference, candidate = Fixture(), OtherSave()
        with self.assertRaises(Divergence) as caught:
            lockstep(reference, candidate, 9, [([1, 0, 0], None)])
        self.assertEqual(caught.exception.field, "before.save")
        self.assertFalse(reference.decisions or candidate.decisions)
        self.assert_repeatable(caught.exception, OtherSave)

    def test_pairwise_execution_and_round_trip(self):
        events = []

        class Observed(Fixture):
            def __init__(self, name):
                super().__init__()
                self.name = name

            def advance(self, point):
                events.append((self.name, point))
                super().advance(point)

            def apply(self, decision):
                events.append((self.name, json.loads(canonical(decision))))
                result = super().apply(decision)
                decision["args"]["changed"] = True
                return result

        def choose(rng, menu):
            events.append("choose")
            return hire(rng.choice(menu))

        schedule = example_schedule()
        schedule[0] = schedule[0][0], choose
        tape = lockstep(Observed("left"), Observed("right"), 42, schedule)
        self.assertEqual(tape, example())
        steps = tape["steps"]
        self.assertEqual(events, [
            ("left", [0, 1, 0]), ("right", [0, 1, 0]), "choose",
            ("left", steps[0]["action"]), ("right", steps[0]["action"]),
            ("left", [0, 1, 0]), ("right", [0, 1, 0]),
            ("left", steps[1]["action"]), ("right", steps[1]["action"]),
            ("left", [1, 0, 0]), ("right", [1, 0, 0]),
        ])
        replay(Fixture(), tape)

    def test_menu_divergence_saves_checkpoint_without_an_input(self):
        def different_offers():
            engine = Fixture()
            engine.offers.reverse()
            return engine

        def choose(rng, menu):
            self.fail("policy called with different menus")

        reference, candidate = Fixture(), different_offers()
        schedule = [([0, 1, 0], choose), ([1, 0, 0], None)]
        with self.assertRaises(Divergence) as caught:
            lockstep(reference, candidate, 1, schedule)
        divergence = caught.exception
        self.assertEqual(divergence.field, "menu[0]")
        for engine in (reference, candidate):
            self.assertEqual(engine.calls, [[0, 1, 0]])
            self.assertEqual(engine.decisions, [])
        self.assertEqual(divergence.prefix, record(Fixture(), 1, [([0, 1, 0], None)]))
        self.assert_repeatable(divergence, different_offers)

    def test_prestate_divergence_preserves_previous_input(self):
        class DifferentState(Fixture):
            def advance(self, point):
                super().advance(point)
                if point == [1, 0, 0]:
                    self.state["rng"] += 1

        reference, candidate = Fixture(), DifferentState()
        schedule = [example_schedule()[0], ([1, 0, 0], lambda rng, menu: hire(8))]
        with self.assertRaises(Divergence) as caught:
            lockstep(reference, candidate, 42, schedule)
        divergence = caught.exception
        self.assertEqual((divergence.index, divergence.field), (1, "before.rng"))
        self.assertEqual(reference.decisions, candidate.decisions)
        self.assertEqual(len(reference.decisions), 1)
        self.assertEqual(divergence.prefix["steps"][0], example()["steps"][0])
        self.assertIsNone(divergence.prefix["steps"][1]["action"])
        self.assert_repeatable(divergence, DifferentState)

    def test_outcome_and_after_divergence_stop_both_endpoints(self):
        for field, key in [("result", "accepted"), ("result", "cost"),
                           ("after", "cash"), ("after", "wages"),
                           ("after", "rng"), ("after", "crt")]:
            with self.subTest(field=field, key=key):
                class DifferentOutcome(Fixture):
                    def apply(self, decision):
                        result = super().apply(decision)
                        if field == "after":
                            self.state[key] += 1
                        else:
                            result[key] = False if key == "accepted" else 1
                        return result

                reference, candidate = Fixture(), DifferentOutcome()
                with self.assertRaises(Divergence) as caught:
                    lockstep(reference, candidate, 42, example_schedule())
                divergence = caught.exception
                self.assertEqual((divergence.index, divergence.field), (0, f"{field}.{key}"))
                self.assertEqual(len(divergence.prefix["steps"]), 1)
                for engine in (reference, candidate):
                    self.assertEqual(engine.calls, [[0, 1, 0]])
                    self.assertEqual(engine.decisions, [divergence.prefix["steps"][0]["action"]])
                self.assert_repeatable(divergence, DifferentOutcome)

    def test_unsupported_action_stops_pair(self):
        class Unsupported(Fixture):
            def apply(self, decision):
                raise NotImplementedError("unsupported input")

        for reference, candidate in [(Unsupported(), Fixture()), (Fixture(), Unsupported())]:
            with self.assertRaisesRegex(NotImplementedError, "unsupported input"):
                lockstep(reference, candidate, 42, example_schedule())
            self.assertEqual(reference.calls, [[0, 1, 0]])
            self.assertEqual(candidate.calls, [[0, 1, 0]])

    def assert_repeatable(self, divergence, candidate_factory):
        prefix = json.loads(canonical(divergence.prefix))
        replay(Fixture(), prefix)
        with self.assertRaises(Divergence) as caught:
            replay(candidate_factory(), prefix)
        self.assertEqual(str(caught.exception), str(divergence))
        self.assertEqual(caught.exception.prefix, prefix)


if __name__ == "__main__":
    unittest.main()
