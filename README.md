# Prison

감옥 수감자로 시작하는 **GTA 스타일 3D 오픈월드** 프로젝트.

- 엔진: **ATLAS** (Rust + Vulkan 1.3), PC 타겟 — Godot 4.6에서 전환
- 목표: GTA6에 가까운 환경 비주얼, 감옥 블록/야드에서 시작해 도시로 확장
- 현재 단계: **EVERWORLD: PRISON 데모** — 장면 1~7 전부 플레이 가능 (선택이 다음 장면으로 이어짐, 그래픽은 블록아웃)
- 언어: 영어 기본 내장, 한국어는 설정에서 고르면 언어 팩을 내려받고 재시작 후 적용

## 실행

```bash
python3 tools/make_fonts.py   # 최초 1회: NotoSansKR 가변 폰트 → Regular/Medium/Bold 정적 인스턴스 (fontTools 필요)
cargo run --release           # ../atlas 엔진을 경로 의존성으로 빌드
```

| 키 | 동작 |
|---|---|
| `↑ ↓` · `Enter` | 메뉴 선택 (타이틀: 시작 / 설정 / 종료) |
| `N` / `B` / `R` | 다음 장면 / 이전 장면 / 다시 시작 |
| `1` `2` `3` 또는 `↑ ↓` + `Enter` | 대화 선택지 |
| `Space` | 인트로 건너뛰기 |
| `WASD` · 마우스 · `Shift` · `E` | 이동 · 시점 · 달리기 · 상호작용 |
| `F1` | HUD 켜기/끄기 (영상 촬영용) |
| `F3` | 인구 시뮬레이션 오버레이 (전 수감자·간수 지도, LOD 단계, 비용) |
| `Esc` | 일시 정지 메뉴 (계속 / 설정 / 타이틀 / 종료) |

언어·해상도·음량은 **설정** 메뉴에서 바꾸고 `settings.cfg`에 저장되며, 해상도처럼 **재시작 후 적용**된다.
한국어를 고르면 `lang/ko.lang`을 GitHub(`raw.githubusercontent.com/mindware777/prison/main/lang/`)에서 받아
검증한 뒤 사용자 데이터 폴더(`~/.local/share/prison/lang/`, Windows `%APPDATA%\prison\lang\`)에 설치한다.
수직동기·오디오 장치(`vsync`, `audio_device`)는 `settings.cfg`에서 직접 바꾼다.
Linux는 ALSA(`libasound2`, PipeWire/PulseAudio 환경이면 그쪽으로 연결), Windows는 WASAPI로 소리를 낸다.
장면 설명은 [docs/first-scene.md](docs/first-scene.md)(장면 1)와 [docs/demo.md](docs/demo.md)(장면 2~7, 선택과 결과, 언어 팩), 필요한 엔진 그래픽 기능은
[docs/graphics-todo.md](docs/graphics-todo.md), 교도소 전체 NPC 시뮬레이션 구조는
[docs/sim-architecture.md](docs/sim-architecture.md) (`prison --sim-bench`로 렌더러 없이 하루를 돌려 볼 수 있다).

## 배포 빌드 (Linux)

```bash
python3 tools/package.py      # → dist/prison-<버전>-linux-x86_64.tar.gz
```

`cargo build --profile dist`(LTO·strip) → `prison --bake`로 게임이 실제로 읽는 것만
미리 쿡해서 `data/prison.apak` 하나로 묶는다(원본 에셋·아트·도구는 안 들어간다) →
README·CREDITS·라이선스를 붙여 압축 → 임시 폴더에 풀어 빈 홈으로 실행해 본다.
CREDITS는 팩에 들어간 원본 파일 목록에서 만들어지며, 표기가 없는 파일이 있으면 실패한다
(`tools/package.py`의 `CREDITS`에 추가). 굽기와 검사는 xvfb가 있으면 화면 없이 돈다.

배포본은 실행 파일 옆 `data/prison.apak`만 읽고, 설정은 `~/.config/prison/`,
언어 팩은 `~/.local/share/prison/lang/`에 둔다. 소스 체크아웃에서는 지금처럼
`assets/`·`cooked/`·`settings.cfg`를 쓴다.

## 데모 자동 녹화

```bash
python3 tools/record_demo.py
```

현재 데모 순서대로 게임을 자동 진행하며 녹화하고, FilmCraft CLI로 약 5분짜리
`demo/everworld-prison-demo.mp4`와 편집 가능한 `demo/everworld-prison-demo.fcproj`를 만든다.
기본값은 빠른 초안용 640×360 · 15fps · 900kbps이며, `--width 1920 --height 1080 --fps 30 --bitrate-kbps 12000`으로 고화질 출력도 가능하다.
원본 구간 클립·로그는 `demo/clips/`, FilmCraft 명령 로그는 `demo/build.log`,
검증 결과는 `demo/verification.json`에 남는다. 주요 옵션: `--target-seconds 300`,
`--output-dir demo`, `--width 640`, `--height 360`, `--fps 15`, `--bitrate-kbps 900`,
`--record-only`, `--assemble-only`, `--timescale 1.0`, `--audio`, `--build`.

## 에셋

에셋은 `assets/`에 있으며 Git에 커밋하지 않는다 (용량 + 라이선스).
출처·라이선스·수동 다운로드 목록은 [ASSETS.md](ASSETS.md),
Fab 카테고리 라이브러리는 [FAB_ASSETS.md](FAB_ASSETS.md),
CC BY 표기는 [THIRD_PARTY_ASSETS.md](THIRD_PARTY_ASSETS.md),
캐릭터 변환·스킨 계획은 [docs/character-pipeline.md](docs/character-pipeline.md) 참고.

- 캐릭터 테스트 타깃: Free Nomad `assets/fab/free_nomad/Scavenger.glb`
  (CC BY 4.0, 1.68m, 51본, `Take 001`, 4K PBR — 스킨 지원 후 사용)

```bash
python3 tools/fetch_assets.py          # CC0 에셋 전체 다운로드 (약 2 GB)
python3 tools/fetch_assets.py --list   # 다운로드 목록 확인

python3 tools/fetch_fab.py             # Fab 무료 에셋 (GLB)
python3 tools/fetch_fab.py --png       # + ATLAS용 PNG 텍스처 변환
```

- Poly Haven / ambientCG / KinemIQ / Kenney / VitruvianGodot: **CC0**
- Fab CC BY 4.0: 출처 표기 후 사용 (`THIRD_PARTY_ASSETS.md`)
- Fab Standard / Megascans / Mixamo: 상업 사용 가능, **원본 재배포 금지** → Git 커밋 금지

## ATLAS 임포트 상태

- 네이티브 glTF/GLB 임포터: `atlas-asset/src/gltf.rs`
- 지원: 메시, base color 텍스처(PNG/baseline JPEG), 노드 TRS 애니메이션, **스킨**(JOINTS/WEIGHTS, 역바인드)
- 미지원: 모프타깃, normal/roughness/metallic 텍스처, progressive JPEG, FBX
- FBX는 바이너리면 `tools/fbx_to_glb.py`(Blender), ASCII면 Assimp + 후처리 도구로 GLB 변환

## 다음 단계

1. **감방 1칸 버티컬 슬라이스**: Free Prison Cell Sampler → `atlas-cook` → 씬 배치
2. 복도/블록: PSX Cell Block + Abandoned Prison 프롭
3. 식당/세탁실/운동장/경비실 확장
4. Tokyo Takeshiba GLB(465 MB, 텍스처 압축 후) 도시 확장
5. ATLAS 스킨 임포터 + `.amdl` v2 → Free Nomad(`Take 001`)로 애니메이션 검증
6. Lore 도입 후 `assets/` 마이그레이션
