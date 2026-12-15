# Fab 에셋 라이브러리

기존 CC0 라이브러리(Poly Haven / ambientCG / KinemIQ / Kenney / VitruvianGodot)에
없는 **감옥 전용 프롭·구조물·캐릭터**를 Fab에서 보강한다. 에셋은
`assets/fab/<key>/`에 내려받고, Git에는 커밋하지 않는다(`assets/`는 `.gitignore`).

- 자동 다운로드: `python3 tools/fetch_fab.py`
- ATLAS용 PNG 변환까지: `python3 tools/fetch_fab.py --png`
- 목록 확인: `python3 tools/fetch_fab.py --list`
- 카테고리만 받기: `python3 tools/fetch_fab.py --only cell,laundry`
- 메타데이터: 각 에셋 폴더의 `_fab.json` (제목·판매자·라이선스·원본 URL·포맷·크기)
- Unity 패키지(`.unitypackage`)는 자동으로 풀어서 FBX·텍스처를 꺼낸다
- ATLAS 적합성 점검: `python3 tools/fab_report.py --problems`
  (비PNG 텍스처, Draco/meshopt, 스킨, 모프타깃, sparse accessor를 표시)
- 기존에 받은 GLB만 변환: `python3 tools/glb_png.py --in-place assets/fab/<key>`
- FBX→GLB: `python3 tools/fbx_to_glb.py` (바이너리 FBX, Blender). ASCII FBX는
  Assimp로 `glb2` 내보내기 후 `tools/gltf_bake_meshes.py` → `tools/gltf_scale.py`
  → Blender 순서로 처리한다(Free Nomad 예시는 [docs/character-pipeline.md](docs/character-pipeline.md))
- GLB 후처리 도구: `tools/gltf_bake_meshes.py`(메시 노드 변환 베이크),
  `tools/gltf_scale.py`(균일 스케일), `tools/gltf_detach_skinned.py`(스킨드 메시를 씬 루트로)

> Fab의 공개 `download-info` API는 무료 리스팅에 한해 로그인 없이 짧은 수명의
> 서명 URL을 발급한다. 스크립트는 이 URL을 매번 새로 받아 내려받는다.
> 유료 에셋이나 계정 전용 에셋은 대상이 아니다.

## 라이선스 등급

| 등급 | 라이선스 | 게임 내 상업 사용 | 원본 재배포 | Git 커밋 | 표기 |
|---|---|---|---|---|---|
| A | **CC0** | 가능 | 가능 | 가능 | 불필요 |
| A | **CC BY 4.0** | 가능 | 가능 | 가능 | 저자·출처·라이선스 표기 |
| B | **Fab Standard License** (Personal/Professional) | 가능 | **금지** | **금지** | 권장(의무 아님) |
| B | **Megascans** (Fab Standard) | 가능 | **금지** | **금지** | 권장 |
| C | NoAI 등 추가 제한 | 개별 확인 | 개별 확인 | 개별 확인 | 개별 확인 |

Fab EULA 기준으로 **Personal과 Professional 티어는 동일한 권리**를 준다.
상업적 사용과 프로젝트 내 배포는 허용되지만, 에셋 원본을 단독으로 재판매·재배포하는
것은 금지된다. 따라서 B등급은 게임 빌드에 넣는 것은 OK, `assets/fab/`를 공개
저장소나 에셋 팩으로 공유하는 것은 NG다.

CC BY 에셋의 표기는 [THIRD_PARTY_ASSETS.md](THIRD_PARTY_ASSETS.md)에 기록한다.

## 카테고리

### 1. 감방 (cell)

| 에셋 | 판매자 | 라이선스 | 포맷 | 크기 | 상태 | 용도 |
|---|---|---|---|---|---|---|
| **Free Prison Cell Sampler** | AssetsFactory | B (Fab Standard) | GLB | 38.4 MB | 자동 다운로드 | 15종 실사 프롭: 벙크, 변기+세면대, 철문, 매트리스, 거울, 선반, 의자. 실제 미터 스케일, 2K PBR |
| **PSX Prison Kit Free – Cell Block Sampler** | heyheythere | A (CC BY 4.0, AI 보조) | GLB | 0.2 MB | 자동 다운로드 | PS1 스타일 15종: 벽, 창살 출입구, 슬라이딩 문, 2층 벙크, 책상, 변기, 수감복, 식탁. 구조/상호작용 테스트용 |
| **Abandoned Prison — Horror Props Bundle** | SAMOOSAA | A (CC BY 4.0) | GLB | 19.3 MB | 자동 다운로드 | 24종 모듈 프롭: 창살문, 벙크, 망루, 경비 책상, 식탁, 서치라이트, 울타리. 전체 3,314 tris |
| Urban Prison Door / Gate (Megascans) | Quixel | B (Fab Standard) | glTF | 수십 MB | 선택 | 사실적 창살문/게이트. 필요할 때 개별 다운로드 |

- 사용자가 처음 지목한 **Low Poly Prison Free – Cell Block Kit Sampler**(`7ca6edeb…`)는
  현재 Fab에서 404다. 같은 컨셉의 후속 리스팅이 **PSX Prison Kit Free – Cell Block
  Sampler**(`2f67f093…`)이며, 15종 구성과 GLB/FBX/OBJ, Godot 애드온이 포함된다.
- Free Prison Cell Sampler는 "Prison & Police Station Kit"(219종, 유료)의 무료 샘플이다.
  감방 버티컬 슬라이스의 첫 임포트 대상으로 가장 적합하다.

### 2. 복도 / 블록 (corridor)

| 에셋 | 판매자 | 라이선스 | 포맷 | 크기 | 상태 | 용도 |
|---|---|---|---|---|---|---|
| PSX Cell Block Sampler | heyheythere | A (CC BY 4.0) | GLB | 0.2 MB | 자동 다운로드 | 블록 벽, 창살 출입구, 슬라이딩 문, 계단/난간의 기초 |
| Abandoned Prison Props | SAMOOSAA | A (CC BY 4.0) | GLB | 19.3 MB | 자동 다운로드 | 복도에 놓을 문·벙크·책상·울타리 |
| Modular Prison (유료) | 다수 | 유료 | UE/FBX | - | 제외 | 80+ 모듈, 식당·샤워·전화 부스·계단. 예산 확보 시 검토 |
| 기존 Poly Haven / ambientCG | - | A (CC0) | glTF/JPG | - | 보유 | `modular_factory_facade`, `concrete_block_wall`, `metal_grate_rusty` 등 |

- 무료 전용 복도 킷은 없다. **PSX 블록 샘플러 + 기존 CC0 벽/바닥 + Kenney 블록아웃**으로
  복도를 구성하는 것이 현실적이다.
- 전체 PSX Prison Kit(141종, 유료)에는 2층 블록, 메스홀, 통제실, 의무실, 사형수 독방,
  운동장·경비탑이 포함된다. 무료 라이브러리에는 들어오지 않는다.

### 3. 식당 (cafeteria)

| 에셋 | 판매자 | 라이선스 | 포맷 | 크기 | 상태 | 용도 |
|---|---|---|---|---|---|---|
| **Metal Food Tray** | Kami Rapacz | A (CC BY 4.0) | GLB (converted) | 34.1 MB | 자동 다운로드 | 스테인리스 배식 트레이. PBR, 사용감/찌든 때 표현 |
| PSX Cell Block Sampler | heyheythere | A (CC BY 4.0) | GLB | 0.2 MB | 자동 다운로드 | 식탁·스툴·트레이 포함 |
| Abandoned Prison Props | SAMOOSAA | A (CC BY 4.0) | GLB | 19.3 MB | 자동 다운로드 | 메스 테이블 |
| 기존 Poly Haven | - | A (CC0) | glTF | - | 보유 | `SchoolDesk_01`, `SchoolChair_01`, `metal_office_desk` |
| 기존 Kenney | - | A (CC0) | GLB | - | 보유 | 테이블/의자 블록아웃 |

- 무료 감옥 식당 전용 룸 킷은 없다. **식탁·트레이·스툴 + 산업용 주방 프롭**으로
  구성하고, 벽/천장은 CC0 콘크리트 머티리얼로 채운다.

### 4. 세탁실 (laundry)

| 에셋 | 판매자 | 라이선스 | 포맷 | 크기 | 상태 | 용도 |
|---|---|---|---|---|---|---|
| **Laundry** | Elbolillo | A (CC BY 4.0) | GLB (converted) | 8.0 MB | 자동 다운로드 | 레트로 세탁실 장면 |
| **Washing Machine** | Gerardo Justel | A (CC BY 4.0) | GLB (converted) | 58.7 MB | 자동 다운로드 | 4K 텍스처 세탁기 |
| **Wash Basin** | plaggy | A (CC BY 4.0)* | GLB (converted) | 28.9 MB | 자동 다운로드 | 플라스틱 세면대, 4K PBR |
| PSX Cell Block Sampler | heyheythere | A (CC BY 4.0) | GLB | 0.2 MB | 자동 다운로드 | 개어 놓은 수감복 |
| Modern Clothes Dryer | Glowbox3D | C (NoAI 조항) | FBX | 22.9 MB | 제외 | 설명에 "AI 학습 데이터 사용 금지" 조항이 있어 보류 |

\* Fab 라이선스 필드는 CC-BY인데 제목과 설명은 "CC0 1.0"이라고 적혀 있다.
법적으론 더 보수적인 **CC BY 4.0**으로 취급하고 표기한다.

### 5. 운동장 (yard)

| 에셋 | 판매자 | 라이선스 | 포맷 | 크기 | 상태 | 용도 |
|---|---|---|---|---|---|---|
| **modular_chainlink_fence** (기존) | Poly Haven | A (CC0) | glTF | - | 보유 | 운동장 펜스/철망. 이 카테고리의 핵심 |
| Classic Dome Jungle Gym | Cygnos | A (CC BY 4.0) | GLB | 263.8 MB | 자동 다운로드 | 3D 스캔 돔 정글짐. 무겁고 감옥 전용은 아님 |
| Wire Obstacle / Defence Set | Richmond Nti | A (CC BY 4.0) | GLB (converted) | 149.5 MB | 선택 | 철조망/바리케이드. 필요할 때만 |
| Spiky Iron Fence | Get Dead Entertainment | A (CC BY 4.0) | GLB (converted) | 82.6 MB | 선택 | 뾰족 철제 펜스. 대체재 있음 |
| 기존 ambientCG | - | A (CC0) | JPG | - | 보유 | `gravel`, `chainlink`, `grating`, `concrete` |

- **경비탑, 감옥 버스, 농구 골대**는 무료 Fab에서 마땅한 것을 찾지 못했다.
  필요하면 유료 킷 구매 또는 Blender 모델링으로 채운다.
- 울타리는 263MB 스캔보다 **Poly Haven 철망 + CC0 콘크리트/자갈**이 성능과 품질
  모두 낫다.

### 6. 경비실 / 경찰 (guard room)

| 에셋 | 판매자 | 라이선스 | 포맷 | 크기 | 상태 | 용도 |
|---|---|---|---|---|---|---|
| **Police Station** | a9908244 | A (CC BY 4.0) | GLB (converted) | 78.4 MB | 자동 다운로드 | 경찰서 실내 전체 |
| **Police Offices** | a9908244 | A (CC BY 4.0) | GLB (converted) | 85.8 MB | 자동 다운로드 | 경찰서 사무동 확장 |
| PSX Police Station Kit Free | heyheythere | A (CC BY 4.0, AI 보조) | GLB | 0.2 MB | 자동 다운로드 | 레트로 경찰서 블록아웃 |
| free security camera | Z-TR-ZTR | A (CC BY 4.0, AI 생성 지오메트리) | GLB | 67.9 MB | 자동 다운로드 | CCTV. 스캔이라 무거움 |
| 기존 Poly Haven | - | A (CC0) | glTF | - | 보유 | `security_camera_01`, `wall_clock`, `metal_office_desk` |

- 통제실 콘솔, 무기고, 사물함은 전용 무료 에셋이 없다. Police Station/Offices +
  Kenney/블록아웃으로 채우고, 필요하면 개별 프롭을 모델링한다.

### 7. 캐릭터 (characters)

| 에셋 | 판매자 | 라이선스 | 포맷 | 크기 | 상태 | 용도 |
|---|---|---|---|---|---|---|
| **Free Nomad** | Paul N | A (CC BY 4.0) | Unity 패키지 → **GLB 변환 완료** | 76.6 MB → GLB 75.5 MB | **준비 완료 · 쿡 성공** | 20,922 tris, 51본 바이폴드 리그, 1.68m A-포즈, `Take 001` 32프레임, 4K PBR(Albedo/Normal/ORM)+1K hair. 실사형 스캐빈저, **수감자 테스트 타깃**. `Scavenger.glb`, `.amdl` 69 MB |
| **Survival Character** | Arberry | B (Fab Standard) | FBX + 텍스처 | 9.4 MB + 609 MB | FBX만 다운로드 | 남성, 모듈 의상, Epic Skeleton 5.1, 8K 텍스처. **ATLAS 스킨 미지원으로 보류** |
| Mall Cop — Animated | Tony Flanagan | A (CC BY 4.0) | GLB | 15.8 MB | 자동 다운로드 | 애니메이션 내장. 스킨 지원 후 테스트 |
| Zombie Number 6 — Animated | Tony Flanagan | A (CC BY 4.0) | GLB | 78.5 MB | 자동 다운로드 | 애니메이션 내장. 스킨 지원 후 테스트 |
| Ninja Number 6 — Animated | Tony Flanagan | A (CC BY 4.0) | GLB | 43.0 MB | 자동 다운로드 | 애니메이션 내장. 스킨 지원 후 테스트 |
| VitruvianGodot (기존) | ibrews | A (CC0) | Godot 프로젝트 | - | 보유 | 포토리얼 휴먼, FACS. GLB 변환 + 스킨 지원 필요 |
| Mixamo (추후) | Adobe | B (무료, 재배포 금지) | FBX | - | 보류 | 걷기/뛰기/전투 클립 보충 |

- **GTA6급 수감자 캐릭터는 무료로 없다.** 현재 선택지는 (1) Free Nomad(CC BY,
  GTA5급)를 수감복으로 리텍스처, (2) VitruvianGodot + Mixamo, (3) MetaHuman
  (무료지만 CC0가 아니고 UE EULA 적용, `metahuman` 포맷), (4) 외주/에셋 구매다.
- Fab 무료 리스팅 975개를 조사한 결과 **CC0 캐릭터는 0개**였다. 전부 CC BY 4.0이거나
  Fab Standard다.
- MetaHuman(Fab의 Editable Metahuman – Hannah 등)은 GTA6급 얼굴이지만 Fab Standard
  이고 UE 전용 포맷이라 ATLAS에 바로 넣을 수 없다. UE/Maya에서 FBX로 내보내는
  파이프라인이 필요하다.
- ATLAS의 glTF 임포터가 **스킨·모프타깃을 아직 읽지 않는다**. 따라서 캐릭터는
  엔진 쪽 스키닝 지원이 들어오기 전까지는 정적 바인드 포즈로만 보인다.

### 8. 애니메이션 (animations)

| 소스 | 라이선스 | 포맷 | 상태 | 용도 |
|---|---|---|---|---|
| **KinemIQ** (기존) | A (CC0) | GLB + FBX | 보유 | 36종: 걷기/뛰기/전투/좀비 등 |
| Mall Cop / Zombie / Ninja 내장 클립 | A (CC BY 4.0) | GLB | 자동 다운로드 | 캐릭터에 포함된 애니메이션 |
| Mixamo | B (무료, 재배포 금지) | FBX | 보류 | KinemIQ에 없는 동작 보충 |

- ATLAS는 **노드 TRS 애니메이션**(문, 게이트, 조명)은 재생할 수 있지만,
  **스켈레탈 애니메이션**은 스킨 임포트가 없어 아직 불가능하다.
- 첫 상호작용은 캐릭터가 아니라 **슬라이딩 감방 문, 게이트, CCTV 회전**으로
  구현하는 것이 좋다.

### 9. 도시 / 검증 (city / validation)

| 에셋 | 판매자 | 라이선스 | 포맷 | 크기 | 상태 | 용도 |
|---|---|---|---|---|---|---|
| **Tokyo Takeshiba PLATEAU Game-Ready Sample v2** | Authentic Japan 3D Assets | A (CC BY 4.0, AI 보조) | BLEND + FBX + **GLB** | 227.9 MB (GLB 465 MB) | 자동 다운로드 | 600m × 600m 도쿄 블록, 6개 빌딩, 도로/배수/보도, LOD 0/1/2. **GLB 포함, 텍스처 3.61 GB로 쿡 보류** |
| FREE Testing Chamber | Larissa Sgobbo | A (CC BY 4.0) | GLB (converted) | 0.1 MB | 자동 다운로드 | 렌더러 검증용. 바닥/유리/텍스처 없음 |

- Tokyo 패키지에는 465 MB GLB가 들어 있어 FBX 변환은 필요 없다. 텍스처 140장이
  전부 PNG지만 **8K 4장 포함 원본 RGBA만 3.61 GB**라 `.amdl`로 쿡하면 약 3.7 GB가
  된다. 지금은 쿡하지 않고, BC7/KTX2 압축·텍스처 다운스케일/LOD 스트리밍을 먼저
  구현한 뒤 **감옥 블록 → 운동장 → 도시 블록** 순서로 확장한다. `EXT_texture_webp`가
  선언돼 있지만 실제 이미지는 전부 PNG다.

## ATLAS 임포트 현황

현재 ATLAS(`crates/atlas-asset/src/gltf.rs`)가 읽는 것:

- 메시 position / normal / UV, 인덱스
- 머티리얼 **base color factor + base color texture**, `KHR_materials_unlit`
- 노드 TRS, 노드 TRS 애니메이션(STEP/LINEAR, CUBICSPLINE은 선형 근사)
- PNG 텍스처(내장/외부)

아직 읽지 않는 것:

- **스킨(조인트/가중치)**, 모프 타깃, sparse accessor
- normal / metallic-roughness / occlusion / emissive 텍스처
- IBL, PBR BRDF, SSAO, GI 등 렌더러 기능

렌더러는 현재 **base color × 태양광 + 환경광**, 2048 해상도 섀도 1개, ACES
톤매핑 수준이다. GTA6급 비주얼은 엔진 쪽에서 PBR/IBL/그림자/GI/포스트프로세스가
추가로 필요하다.

### 텍스처 포맷: PNG만, 런타임 디코딩 없음

- 게임 런타임은 PNG/JPEG를 읽지 않는다. `atlas-cook`이 소스 텍스처를 **RGBA8 raw**로
  풀어 `.amdl`에 저장하고, 렌더러는 그 raw를 GPU에 올린다(`create_texture`).
- 즉 PNG/JPEG는 **쿡 입력 포맷**일 뿐이다. JPEG 디코더가 없어도 게임에는 지장이 없고,
  소스만 PNG로 통일하면 된다.
- Fab GLB는 JPEG 베이스컬러가 흔하다(샘플러 15개 중 14개). `tools/glb_png.py`로
  PNG로 바꾼 뒤 쿡한다. 무손실 재인코딩이라 추가 화질 손실은 없다.
- 대가: GLB가 조금 커진다(예: 벙크 4.65MB → 5.28MB, +14%).
- 진짜 비용은 따로 있다. `.amdl`은 텍스처를 압축하지 않아 2K 텍스처 1장이 16MB가
  된다(벙크 5.3MB GLB → 17.1MB `.amdl`). 출시 전에 BC7/KTX2 같은 GPU 압축이
  필요하며, 이는 JPEG 지원과 무관한 문제다.

### 검증 결과 (2026-12-15)

다운로드된 Fab 에셋 19개(폴더 기준) 중 GLB가 있는 18개·**GLB 84개**를 점검한 결과:

- **쿡 83개 성공 / 0개 실패** (Tokyo Takeshiba 1개는 쿡 보류 — 위 참고)
- 초기에는 JPEG 베이스컬러 15개(Free Prison Cell Sampler 14 + Police Station 1)가
  실패했으나 `tools/glb_png.py`로 PNG 재작성 후 전부 성공했다.
- `tools/fab_report.py`가 경고한 5개:
  - 스킨 4개(Free Nomad, Mall Cop, Ninja 6, Zombie 6) — GLB에는 스킨·애니메이션이
    정상 저장돼 있고 ATLAS가 아직 스킨을 무시한다는 표시. 쿡은 성공(바인드 포즈).
  - Tokyo 1개 — 실제 이미지는 PNG지만 `EXT_texture_webp` 확장이 선언돼 있음.
- Free Nomad: 11,817v / 20,922t / 4 meshes / 스킨 51본 / `Take 001` 165채널,
  `.amdl` 69 MB (0.83초). 바인드 포즈 높이 1.68m.
- Tokyo 제외 전체 재쿡: `cooked 83, failed 0` (앞선 82개 + Free Nomad 1개).

```bash
# JPEG → PNG 변환 후 재쿡
python3 tools/glb_png.py --in-place assets/fab/free_prison_cell_sampler
cargo run -p atlas-cook --release -- \
  assets/fab/free_prison_cell_sampler /tmp/opencode/cooked_sampler
# cooked 15, failed 0

# Free Nomad (캐릭터 테스트 타깃)
cargo run -p atlas-cook --release -- \
  assets/fab/free_nomad /tmp/opencode/cooked_final/free_nomad
# cooked 1, failed 0
```

### 쿡 방법

```bash
# ATLAS 저장소에서
cargo run -p atlas-cook --release -- \
  /home/kwang/Documents/git-repos/prison/assets/fab \
  /tmp/opencode/cooked_prison

# 결과 요약
cargo run -p atlas-cook --release -- --info /tmp/opencode/cooked_prison/....amdl
```

GLB 소스는 `cooked/....amdl`로 변환된다. FBX는 바이너리면 `tools/fbx_to_glb.py`로,
ASCII면 Assimp로 GLB를 만든 뒤 후처리 도구를 거쳐 같은 과정을 밟는다.

## 권장 버티컬 슬라이스 순서

1. **감방 1칸**: Free Prison Cell Sampler → ATLAS 쿡 → 스케일/머티리얼/문 확인
2. **블록/복도**: PSX Cell Block Sampler + Abandoned Prison 프롭
3. **식당/세탁실**: Metal Food Tray, Laundry, Washing Machine
4. **운동장**: Poly Haven 철망 + ambientCG 자갈/콘크리트 + 경비등
5. **경비실**: Police Station / Police Offices + CCTV
6. **도시**: Tokyo Takeshiba FBX → GLB 변환 후 확장
7. **캐릭터**: ATLAS 스킨 임포트 구현 후 Free Nomad(`Take 001`) → 수감복 리텍스처,
   이후 Mixamo/추가 애니메이션

## 라이선스 주의

- CC BY 에셋은 게임 크레딧과 [THIRD_PARTY_ASSETS.md](THIRD_PARTY_ASSETS.md)에
  **저자, 에셋명, 원본 URL, 라이선스 URL**을 남긴다.
- Fab Standard / Megascans 에셋은 상업 게임에 써도 되지만 **원본 파일을 재배포하면
  안 된다**. `assets/fab/`를 공개 저장소에 올리지 않는다.
- AI 생성/보조 표시가 있는 에셋(PSX 킷, Tokyo, CCTV)은 품질과 권리 리스크를
  별도로 검토한다.
- 제목과 라이선스가 충돌하는 에셋(Wash Basin)은 더 보수적인 라이선스로 취급한다.
- NoAI 조항이 붙은 에셋(Modern Clothes Dryer)은 라이브러리에서 제외했다.
- 유료 킷(전체 PSX Prison Kit, AssetsFactory 219종, Modular Prison)은 포함하지 않았다.

## 원본 링크

- Free Prison Cell Sampler — <https://www.fab.com/listings/80019141-882a-4015-95de-660b36e051fb>
- PSX Prison Kit Free – Cell Block Sampler — <https://www.fab.com/listings/2f67f093-6906-4980-9b9a-9736c565fb32>
- Abandoned Prison — Horror Props Bundle — <https://www.fab.com/listings/fd932a37-34be-4f65-8672-ef037b1db30a>
- PSX Police Station Kit Free — <https://www.fab.com/listings/f3bc6ce2-5ac6-47b7-be7a-2138ada8c22c>
- Police Station — <https://www.fab.com/listings/967d0cd9-2682-4317-9f7d-dd3776bfe309>
- Police Offices — <https://www.fab.com/listings/d50c5a79-350c-4c3e-8e53-e2c44583b8b4>
- free security camera — <https://www.fab.com/listings/781d85f7-274c-49d8-bd05-adef7a1bbe66>
- Classic Dome Jungle Gym — <https://www.fab.com/listings/532e08da-d972-4d1b-83c9-771dd28573c4>
- Metal Food Tray — <https://www.fab.com/listings/fbebe61b-eb0a-4d69-8f5c-6f3394928f69>
- Laundry — <https://www.fab.com/listings/fa515cdd-9f75-443c-8e79-d90cbc433568>
- Washing Machine — <https://www.fab.com/listings/804dff83-39c8-4511-ad2b-248ced2a3be6>
- Wash Basin — <https://www.fab.com/listings/c151750e-dfb3-4065-b615-8416efefeabf>
- Free Nomad — <https://www.fab.com/listings/a0074d85-ecdc-4459-b8dc-d4cc8eae179f>
- Survival Character — <https://www.fab.com/listings/11d20d01-b764-4936-8163-cb20d05c369e>
- Mall Cop — <https://www.fab.com/listings/c83c5052-990e-4ceb-a1e9-93dfc15f4ae6>
- Zombie Number 6 — <https://www.fab.com/listings/e651e65f-3b10-4e0c-b363-b1e72c6204f8>
- Ninja Number 6 — <https://www.fab.com/listings/0241f17c-5b2c-4163-8467-14cb0ba5ee41>
- Tokyo Takeshiba PLATEAU v2 — <https://www.fab.com/listings/a0430014-6808-4291-9199-0e4f49051e9c>
- FREE Testing Chamber — <https://www.fab.com/listings/36a8e613-e2ff-43ad-9158-c0f5ad40272f>
