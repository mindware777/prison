# 에셋 출처와 라이선스

이 프로젝트는 **감옥 수감자로 시작하는 GTA 스타일 3D 오픈월드**를 목표로 한다.
에셋은 `assets/` 아래에 내려받으며, 용량과 라이선스 때문에 **Git에 커밋하지 않는다**.
나중에 [Lore](https://lore.org) 같은 대용량 에셋 저장소로 옮길 예정이다.

## 원칙

1. **CC0를 기본으로 하고, CC BY 4.0을 허용한다.** CC BY 에셋은 저자·출처·라이선스를
   `THIRD_PARTY_ASSETS.md`와 게임 크레딧에 표기한다.
2. **CC0가 아닌 무료 소스**(Fab Standard, Megascans, Mixamo, Sonniss)는 게임에 넣는 것은
   가능하지만 **원본 파일 재배포는 금지**다. 공개 저장소에 올리지 않는다.
3. `assets/`는 `.gitignore`에 등록되어 있다. 스크립트와 이 문서만 커밋한다.
4. Fab/Sketchfab 등 모델별 라이선스는 다운로드 페이지에서 **개별 확인**한다.

## 자동 다운로드

```bash
python3 tools/fetch_assets.py            # 전체 (약 2 GB)
python3 tools/fetch_assets.py --only models
python3 tools/fetch_assets.py --list
```

`fetch_assets.py`는 이미 받은 파일을 md5/크기로 검증하고 건너뛰므로,
중간에 끊겨도 다시 실행하면 이어받는다.

| 소스 | 라이선스 | 내용 | 비고 |
|---|---|---|---|
| [Poly Haven](https://polyhaven.com) | **CC0** | 모델 71종 (4k/2k), PBR 텍스처 12세트(4k), HDRI 5종(4k) | 골목/감옥 야드/공장 키트 |
| [ambientCG](https://ambientcg.com) | **CC0** | 철망·그레이팅·그래피티·물웅덩이 등 8종 | 2K JPG |
| [KinemIQ](https://kinemiq.itch.io/free-game-animations) | **CC0** | 애니메이션 클립 (GLB + FBX) | 걷기/뛰기/전투/좀비 등 |
| [Kenney](https://kenney.nl) | **CC0** | 로우폴리 블록아웃 킷 | `libreworld/assets/kenney`에서 복사 |
| [VitruvianGodot](https://github.com/ibrews/VitruvianGodot) | **CC0** (에셋) / MIT (코드) | 포토리얼 휴먼, FACS 표정 | Godot 4.6 프로젝트 |

### Fab (감옥 전용 보강)

Fab의 무료 리스팅을 카테고리별로 받는다. 전체 목록·선정 이유·ATLAS 검증 결과는
[FAB_ASSETS.md](FAB_ASSETS.md) 참고.

```bash
python3 tools/fetch_fab.py --list
python3 tools/fetch_fab.py
python3 tools/fetch_fab.py --png     # ATLAS용 JPEG→PNG 변환
```

| 에셋 | 판매자 | 라이선스 | 포맷 | 용도 |
|---|---|---|---|---|
| Free Prison Cell Sampler | AssetsFactory | Fab Standard | GLB | 감방 프롭 15종 |
| PSX Prison Kit Free – Cell Block Sampler | heyheythere | CC BY 4.0 | GLB | 감방/블록 구조 |
| Abandoned Prison — Horror Props Bundle | SAMOOSAA | CC BY 4.0 | GLB | 문·벙크·식탁·울타리 |
| Police Station / Police Offices | a9908244 | CC BY 4.0 | GLB | 경비실/경찰서 |
| Metal Food Tray | Kami Rapacz | CC BY 4.0 | GLB | 식당 |
| Laundry / Washing Machine | Elbolillo / Gerardo Justel | CC BY 4.0 | GLB | 세탁실 |
| Tokyo Takeshiba PLATEAU v2 | Authentic Japan 3D Assets | CC BY 4.0 | FBX/BLEND | 도시 블록 |
| FREE Testing Chamber | Larissa Sgobbo | CC BY 4.0 | GLB | 렌더러 검증 |
| Survival Character | Arberry | Fab Standard | FBX | 캐릭터 (스킨 임포터 후) |
| Mall Cop / Zombie / Ninja | Tony Flanagan | CC BY 4.0 | GLB | 애니메이션 테스트 |

### Poly Haven에서 받은 것

- **모델**: `modular_chainlink_fence`, `large_iron_gate`, `large_castle_door`,
  `modular_factory_facade`, `modular_urban_apartments_facade`,
  `concrete_road_barrier`, `modular_fire_escape`, `security_camera_*`,
  `street_lamp_*`, `old_bed_frame`, `korean_public_payphone_01`, `Megaphone_01`,
  `Barrel_*`, `wooden_crate_*`, `plastic_crate_*`, `metal_toolbox`, `Shelf_01`,
  `SchoolDesk_01`, `SchoolChair_01`, `metal_office_desk`, `wall_clock`, `ceiling_fan` 등
- **텍스처**: `asphalt_01`, `concrete`, `concrete_floor`, `concrete_block_wall`,
  `brick_4`, `blue_plaster_weathered`, `rusty_metal`, `painted_metal_shutter`,
  `metal_grate_rusty`, `peeling_painted_wall`, `gravel_concrete`, `dirty_concrete`
- **HDRI**: `courtyard`, `courtyard_night`, `cobblestone_street_night`,
  `factory_yard`, `abandoned_parking`

## 디렉터리 구조

```
assets/
├── polyhaven/
│   ├── models/<model_id>/          # .gltf + .bin + textures/
│   ├── textures/<texture_id>/      # 4k JPG (diff, nor_gl, rough, ao, arm, disp)
│   └── hdris/                      # 4k .hdr
├── ambientcg/<AssetId>/            # 2K JPG 머티리얼/데칼
├── animations/kinemiq/{glb,fbx}/   # CC0 클립
├── characters/VitruvianGodot/      # CC0 휴먼 (수동 클론)
├── fab/<asset>/                    # Fab 무료 에셋 + _fab.json
└── kenney/                         # CC0 블록아웃 킷 (수동 복사)
```

## 수동으로 받는 것

### 1. Quixel Megascans (환경 디테일, 선택)

- 위치: [Fab - Quixel Megascans](https://www.fab.com/sellers/Quixel%20Megascans)
- 라이선스: **Fab Standard License** — 무료, 상업 사용 가능, **CC0 아님**
- Epic 계정으로 Fab/Epic Launcher에서 다운로드
- **원본 파일 재배포·공개 저장소 커밋 금지**. 게임 빌드에 포함하는 것은 허용.
- 감옥 프로젝트 추천: 콘크리트 벽, 녹슨 금속, 자갈, 데칼, 식생

### 2. Mixamo (애니메이션 보충)

- 위치: <https://www.mixamo.com>
- 라이선스: 무료, 상업 사용 가능, **CC0 아님**
- Adobe 계정 필요. 원본 애니메이션 재배포 금지.
- KinemIQ로 부족한 클립(경비병, 권투, 작업 동작 등)만 보충.

### 3. VitruvianGodot (포토리얼 휴먼)

```bash
git clone --depth 1 --filter=blob:none --sparse \
  https://github.com/ibrews/VitruvianGodot.git \
  assets/characters/VitruvianGodot
cd assets/characters/VitruvianGodot
git sparse-checkout set --no-cone '/godot_project/' '/LICENSE' '/NOTICE.md'
```

- 에셋은 CC0, 코드/셰이더는 MIT. `NOTICE.md` 참고.
- Godot 4.6 프로젝트 기준. ATLAS로 옮기려면 GLB 변환과 스킨 임포터가 필요하다.

### 4. Kenney 블록아웃 킷

```bash
cp -r ../libreworld/assets/kenney assets/kenney
```

- 전부 CC0. 차량·건물·캐릭터·자연 로우폴리 프록시.
- GTA6급 비주얼이 아니라 **레벨 레이아웃/프로토타입용**이다.

### 5. Sonniss GDC 오디오 (선택)

- 위치: <https://gdc.sonniss.com>
- 로열티 프리, 상업 사용 가능. **원본 재배포 및 AI 학습 금지**.
- 7 GB 이상이라 필요할 때 수동 다운로드. 감옥 환경음(철문, 발소리, 함성)에 유용.

## 라이선스 함정

- **Fab Standard / Megascans / Mixamo / Sonniss는 CC0가 아니다.** 상업 게임에는 써도 되지만
  원본 파일을 공개 저장소에 올리면 안 된다.
- **CC BY 4.0은 표기가 의무다.** 저자·에셋명·원본 링크·라이선스 링크를
  `THIRD_PARTY_ASSETS.md`와 게임 크레딧에 남긴다.
- **Sketchfab/Fab은 제목과 실제 라이선스가 다를 수 있다.** 다운로드 페이지의
  라이선스 필드를 반드시 확인한다. CC-BY는 출처 표기, CC-BY-NC는 상업 사용 불가.
- **제목이 CC0라도 라이선스 필드가 CC-BY인 경우가 있다**(Wash Basin). 더 보수적인
  라이선스로 취급한다.
- **NoAI 조항이 붙은 에셋**은 라이브러리에서 제외한다(Modern Clothes Dryer).
- **CC0도 상표·초상권까지 없애주지는 않는다.** 실제 자동차 브랜드, 로고,
  실존 인물을 닮은 캐릭터는 별도로 주의한다.
- AI 생성 에셋(Grab3D, Mint, Meshy 커뮤니티)은 CC0라도 품질/권리 리스크가 있어
  히어로 에셋보다는 필러·블록아웃용으로만 쓴다.

## 다음 단계

1. ATLAS에서 감방 1칸 버티컬 슬라이스 (Free Prison Cell Sampler → `atlas-cook`)
2. PSX Cell Block + Abandoned Prison으로 복도/블록 확장
3. 식당/세탁실/운동장/경비실 확장
4. Tokyo Takeshiba FBX → GLB 변환 후 도시 확장
5. ATLAS 스킨/모프타깃 임포터 구현 → 캐릭터/애니메이션
6. Lore 도입 시 `assets/`를 그대로 마이그레이션
