# Example builds

Example characters for trying Doryani. Each `.txt` file holds a Path of Building code: open it, copy the code, click **Import** in Doryani (or Path of Building) and paste. The `.xml` files are the same builds as PoB XML.

They're generated, not real ladder characters: passives go to the nearest notables, attribute passives go to whatever the skills and gear still require, gear has plausible rolls, and supports are the first compatible ones. Regenerate with `cargo run -p pob-parity -- samples`.

| Build | Level | Life | Energy shield | Fire / Cold / Lightning / Chaos res | Main skill (Doryani hit DPS) |
|---|---:|---:|---:|---|---|
| [Spark Stormweaver](sorceress-stormweaver-spark.txt) | 92 | 1591 | 3046 | 60% / 29% / 22% / 12% | Spark (263) |
| [Boneshatter Titan](warrior-titan-boneshatter.txt) | 90 | 2567 | 0 | 19% / 26% / 47% / 15% | Boneshatter (2557) |
| [Lightning Arrow Deadeye](ranger-deadeye-lightning-arrow.txt) | 91 | 1913 | 0 | 40% / 21% / 37% / 12% | Lightning Arrow (1857) |
| [Essence Drain Lich](witch-lich-essence-drain.txt) | 88 | 1597 | 2857 | 52% / 52% / 24% / 38% | Essence Drain (820) |
| [Tempest Flurry Invoker](monk-invoker-tempest-flurry.txt) | 90 | 1759 | 534 | 39% / 26% / 17% / 14% | Tempest Flurry (747) |

DPS is Doryani's own rough estimate of hit DPS (before enemy resistances, accuracy and conversion), not Path of Building's number; import a build to see what Path of Building calculates.
