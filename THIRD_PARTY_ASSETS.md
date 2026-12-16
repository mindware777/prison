# Third-Party Assets / Credits

This is the source of the credits for the **CC BY 4.0** assets in the game. CC BY 4.0 requires crediting the author,
asset name, source link, license link and whether it was changed. The same content appears in the game's credits
screen and the release README.

- Full license: <https://creativecommons.org/licenses/by/4.0/>
- Assets are kept in `assets/fab/`; release builds list exactly the files they ship in `CREDITS.txt` (`tools/package.py`).
- For ATLAS, some GLBs had their embedded textures converted to PNG (geometry and materials unchanged).

## CC BY 4.0

| Asset | Author | Source | License | Changes |
|---|---|---|---|---|
| PSX Prison Kit Free – Cell Block Sampler | heyheythere | <https://www.fab.com/listings/2f67f093-6906-4980-9b9a-9736c565fb32> | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | None |
| Abandoned Prison — Horror Props Bundle | SAMOOSAA | <https://www.fab.com/listings/fd932a37-34be-4f65-8672-ef037b1db30a> | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | None |
| PSX Police Station Kit Free – Precinct Kit Sampler | heyheythere | <https://www.fab.com/listings/f3bc6ce2-5ac6-47b7-be7a-2138ada8c22c> | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | None |
| Police Station | a9908244 | <https://www.fab.com/listings/967d0cd9-2682-4317-9f7d-dd3776bfe309> | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | Textures converted to PNG |
| Police Offices | a9908244 | <https://www.fab.com/listings/d50c5a79-350c-4c3e-8e53-e2c44583b8b4> | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | None |
| free security camera | Z-TR-ZTR | <https://www.fab.com/listings/781d85f7-274c-49d8-bd05-adef7a1bbe66> | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | None |
| Classic Dome Jungle Gym | Cygnos | <https://www.fab.com/listings/532e08da-d972-4d1b-83c9-771dd28573c4> | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | None |
| Metal Food Tray | Kami Rapacz | <https://www.fab.com/listings/fbebe61b-eb0a-4d69-8f5c-6f3394928f69> | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | None |
| Laundry | Elbolillo | <https://www.fab.com/listings/fa515cdd-9f75-443c-8e79-d90cbc433568> | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | None |
| Washing Machine | Gerardo Justel | <https://www.fab.com/listings/804dff83-39c8-4511-ad2b-248ced2a3be6> | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | None |
| Wash Basin | plaggy | <https://www.fab.com/listings/c151750e-dfb3-4065-b615-8416efefeabf> | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)* | None |
| Free Nomad | Paul N | <https://www.fab.com/listings/a0074d85-ecdc-4459-b8dc-d4cc8eae179f> | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | FBX and textures extracted from the Unity package, ASCII FBX → GLB, cm → m scale, textures repacked as PNG / ORM, materials rebuilt |
| Mall Cop — Animated | Tony Flanagan | <https://www.fab.com/listings/c83c5052-990e-4ceb-a1e9-93dfc15f4ae6> | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | None |
| Zombie Number 6 — Animated | Tony Flanagan | <https://www.fab.com/listings/e651e65f-3b10-4e0c-b363-b1e72c6204f8> | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | None |
| Ninja Number 6 — Animated | Tony Flanagan | <https://www.fab.com/listings/0241f17c-5b2c-4163-8467-14cb0ba5ee41> | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | None |
| Tokyo Takeshiba PLATEAU Game-Ready Sample v2 | Authentic Japan 3D Assets | <https://www.fab.com/listings/a0430014-6808-4291-9199-0e4f49051e9c> | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | None |
| Sierra Water — foliage atlas (`src/forest.webp`) | Rehan | <https://patch.gg/rehan/sierra-water> | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | Converted to PNG with transparent texels filled from the nearest leaf colour; used as crossed tree cards outside the prison wall |
| FREE Testing Chamber | Larissa Sgobbo | <https://www.fab.com/listings/36a8e613-e2ff-43ad-9158-c0f5ad40272f> | [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) | None |

\* Wash Basin's Fab license field says CC-BY while its title and description say CC0 1.0. It keeps the stricter
CC BY 4.0 credit.

**Tokyo Takeshiba original source** — the original is 「東京都サンプルデータ（竹芝モデル）（2023年度）」 from
Project PLATEAU (国土交通省); Authentic Japan 3D Assets made this derivative (terrain crop, coordinate conversion, LOD
cleanup, GLB conversion). The game credits name the original source along with the adapter in the table above, and
keep the statement that "the original author does not approve or endorse this derivative". The full text is in
`assets/fab/tokyo_takeshiba/v2_0_package/ATTRIBUTION.txt`.

## Fab Standard License (no credit required, no redistribution)

These assets can be used commercially, but the original files can't be redistributed. This repository's `assets/` is
never committed to Git, and they're only used inside game builds. Credit isn't required but is recorded here.

| Asset | Author | Source | License |
|---|---|---|---|
| Free Prison Cell Sampler | AssetsFactory | <https://www.fab.com/listings/80019141-882a-4015-95de-660b36e051fb> | Fab Standard License |
| Survival Character | Arberry | <https://www.fab.com/listings/11d20d01-b764-4936-8163-cb20d05c369e> | Fab Standard License |
| Urban Prison Door / Gate (Megascans) | Quixel | <https://www.fab.com/sellers/Quixel%20Megascans> | Fab Standard License |

## Credits example

```
Third-party assets
- "PSX Prison Kit Free – Cell Block Sampler" by heyheythere — CC BY 4.0
- "Abandoned Prison — Horror Props Bundle" by SAMOOSAA — CC BY 4.0
- "Police Station" / "Police Offices" by a9908244 — CC BY 4.0
...
License: https://creativecommons.org/licenses/by/4.0/
```
