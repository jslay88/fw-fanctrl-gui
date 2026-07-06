# Community fan curves

A collection of ready-to-use fan strategies for
[Framework Fan Control](../README.md). Each `.json` file in this directory is a
single-strategy export: in the app, open the **Fan Curves** tab, click
**Import...**, pick a file, review the curve, and hit **Apply configuration**.
Name collisions are resolved automatically (`quiet` becomes `quiet-2`), so
importing never overwrites an existing strategy.

## Profiles

| Profile               | Use case                                                                                                                                      | Warnings                                                                                                                                                     |
| --------------------- | --------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| [quiet](./quiet.json) | Silent operation for browsing, writing, and light work. Fans stay off below 60°C and ramp steeply only past 75°C.                             | Lets the chassis run warm under sustained load; not recommended as the strategy for long compiles or gaming. Pairs well as a default or on-battery strategy. |
| [max](./max.json)     | Fans locked at 100% at all times. Useful for benchmarking, sustained heavy loads, or as a charging strategy to keep battery temperature down. | Loud, constantly. Increases fan wear if used as a permanent default.                                                                                         |

## Submitting your own

Contributions are welcome — open a pull request that adds your curve:

1. Design and test the strategy in the app, then use **Export selected** in the
   Fan Curves tab to produce the file.
2. Name the file after the strategy (`my-profile.json`) and keep the `name`
   field inside the file matching the filename.
3. Add a row to the table above describing the use case and any warnings
   (noise, heat under load, battery impact, hardware generation it was tuned
   on, etc.).
4. Keep it honest: curves that stay slow at high temperatures will trip the
   app's overheat warning, and reviewers will ask about anything that looks
   thermally risky.

Formal requirements (checked on import): temperatures strictly ascending,
temperature and speed within 0-100, and optional `fanSpeedUpdateFrequency` /
`movingAverageInterval` values positive. A minimal file looks like:

```json
{
  "format": "fw-fanctrl-gui/strategy",
  "name": "my-profile",
  "strategy": {
    "fanSpeedUpdateFrequency": 5,
    "movingAverageInterval": 30,
    "speedCurve": [
      { "temp": 0, "speed": 0 },
      { "temp": 85, "speed": 100 }
    ]
  }
}
```
