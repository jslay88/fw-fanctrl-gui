#!/usr/bin/python3
"""Stand-in for the fw-fanctrl CLI, so the GUI can be developed safely.

Implements the JSON commands the app uses against a state file instead of the
real service. Set FAKE_FANCTRL_STATE to choose the file, and delete it to reset.
Put {"down": true} in it to simulate a stopped service.
"""

import json
import os
import random
import sys

STATE = os.environ.get("FAKE_FANCTRL_STATE", "/tmp/fake-fw-fanctrl.json")


def curve(*points):
    return [{"temp": temp, "speed": speed} for temp, speed in points]


def strategy(*points):
    return {"fanSpeedUpdateFrequency": 5, "movingAverageInterval": 30, "speedCurve": curve(*points)}


DEFAULT = {
    "strategy": "balanced",
    "default": True,
    "active": True,
    "config": {
        "$schema": "./config.schema.json",
        "defaultStrategy": "balanced",
        "strategyOnDischarging": "quiet",
        "strategies": {
            "quiet": strategy((0, 0), (50, 15), (65, 30), (85, 100)),
            "balanced": strategy((0, 10), (45, 25), (60, 45), (80, 100)),
            "agile": strategy((0, 15), (40, 35), (60, 60), (75, 100)),
        },
    },
}


def fail(reason):
    print(json.dumps({"status": "error", "reason": reason}))
    sys.exit(0)


def main():
    args = [arg for arg in sys.argv[1:] if arg not in ("--output-format", "JSON")]
    try:
        with open(STATE, encoding="utf-8") as file:
            state = {**DEFAULT, **json.load(file)}
    except FileNotFoundError:
        state = DEFAULT
    if state.get("down"):
        sys.exit("[Error] > An error occurred: connection refused (socket)")

    config = state["config"]
    command, rest = args[0], args[1:]
    if command == "use":
        if rest[0] not in config["strategies"]:
            fail(f"The specified strategy is invalid: {rest[0]}")
        state.update(strategy=rest[0], default=False)
    elif command == "reset":
        state.update(strategy=config["defaultStrategy"], default=True)
    elif command in ("pause", "resume"):
        state["active"] = command == "resume"
    elif command == "set_config":
        state["config"] = config = json.loads(rest[0])
        if state["default"] or state["strategy"] not in config["strategies"]:
            state.update(strategy=config["defaultStrategy"], default=True)
    elif command == "print":
        temperature = round(random.uniform(52, 68), 1)
        print(
            json.dumps(
                {
                    "status": "success",
                    "strategy": state["strategy"],
                    "default": state["default"],
                    "speed": round(temperature - 20),
                    "temperature": temperature,
                    "movingAverageTemperature": 59.3,
                    "effectiveTemperature": round(min(temperature, 59.3), 1),
                    "active": state["active"],
                    "configuration": {"path": "/etc/fw-fanctrl/config.json", "data": config},
                }
            )
        )
        return
    else:
        fail(f"unsupported command: {command}")

    with open(STATE, "w", encoding="utf-8") as file:
        json.dump(state, file)
    print(json.dumps({"status": "success"}))


main()
