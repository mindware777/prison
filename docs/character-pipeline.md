# 캐릭터 파이프라인 — 수감자에서 GTA급 휴먼까지

플레이어 캐릭터의 소스, 라이선스, FBX→GLB 변환, ATLAS 스킨 지원 계획을 정리한다.
대상은 감옥 버티컬 슬라이스의 **주인공 수감자 1명 + 경비 NPC 1명**이다.

## 결론

- **GTA6급 휴먼을 무료·CC0로 구할 수는 없다.** Fab 무료 리스팅 975개에 CC0 캐릭터는
  0개였고, GTA6급 얼굴은 MetaHuman(CC0 아님, UE EULA)뿐이다.
- 1차 목표는 **Free Nomad(CC BY 4.0, GTA5급)** 를 수감복으로 리텍스처해 플레이어로
  쓰는 것이다. 라이선스 표기는 [../THIRD_PARTY_ASSETS.md](../THIRD_PARTY_ASSETS.md)에 있다.
- 2차로 MetaHuman을 FBX로 내보내 히어로 얼굴에 쓰거나, 외주/구매로 대체한다.
- **Free Nomad는 GLB 변환·쿡까지 준비 완료**다(스킨·애니메이션 포함, 1.68m).
  다만 ATLAS는 아직 스킨을 읽지 않으므로 바인드 포즈 정적 메시로만 보인다.
  스킨 지원이 들어오면 같은 GLB를 그대로 써서 `Take 001`을 재생할 수 있다.

## 후보 비교

| 후보 | 라이선스 | 품질 | 포맷 | 판단 |
|---|---|---|---|---|
| **Free Nomad** (Paul N) | CC BY 4.0 | GTA5 초중반 | Unity 패키지: ASCII FBX + 4K PBR | **1차 플레이어, 준비 완료** |
| MakeHuman / MPFB | 코드 AGPL, 에셋·수출물 **CC0** | GTA5 이하, 얼굴·머리 구식 | GLB/FBX | CC0가 필요할 때 대안 |
| MetaHuman (Hannah 등) | Fab Standard / UE EULA, **CC0 아님** | **GTA6급** | `metahuman` (uasset+DNA) | 히어로 얼굴, FBX 변환 필요 |
| Survival Character | Fab Standard | 중상 | FBX + 8K | 보류(재배포 금지, 스킨 후 검토) |
| Kenney / Quaternius | CC0 | 스타일라이즈드 | GLB, 리깅·애니 포함 | 스킨 테스트용 |
| VitruvianGodot | CC0 | 중 | GLB, Mixamo 리그 | 기존 CC0 라이브러리 |

## Free Nomad 준비 내역

`assets/fab/free_nomad/`:

- `_fab.json` — 메타데이터 (CC BY 4.0, 원본 URL)
- `Homeless_people/Free_Scavenger/` — Unity 패키지에서 추출한 원본
  - `FBX/Scavenger.fbx` (9.4 MB, **ASCII FBX 7.7** — Blender 4.5/5.3 모두 임포트 불가)
  - `Textures/` — Albedo(21 MB), Normal(34 MB), AO(7 MB),
    MetallicSmoothness(10 MB), hair.tga(4 MB) 모두 4K/1K
  - `Materials/*.mat`, `Prefab/`, `Animation/` — Unity 전용 설정(참고용)
- `Textures/Scavenger_ORM.png` — `tools/free_nomad_textures.py`로 생성
  (R=AO, G=1−smoothness=러프니스, B=metallic). glTF ORM 규격에 맞춘 것
- `Textures/Scavenger_hair.png` — TGA를 PNG로 변환
- **`Scavenger.glb` (75.5 MB / 73 MiB)** — 변환 완료, ATLAS 쿡 입력

검증된 `Scavenger.glb` 사양:

- 11,817 정점 / 20,922 삼각형, 메시 2개(몸+백팩) / 4 프리미티브
- **스킨 1개, 조인트 51개** (3ds Max Biped 계열 명명: `Scavenger_ Pelvis` 등)
- 애니메이션 `Take 001` (165채널, 1.33초 = 32프레임 @24fps)
- **1.68m Y-up A-포즈 바인드**, 정점은 미터 단위, IBMs는 미터 기준
- 재질 3개:
  - `Scavenger_Body` — Albedo(4K, sRGB) + Normal(4K) + ORM(4K, occlusion 포함)
  - `Scavenger_Eyes` — 원본은 투명 검정이었으나 어둡고 약간 광택 있는 불투명으로 대체
  - `Scavenger_Hair` — 1K, `alphaMode: MASK`, `alphaCutoff: 0.113`, double-sided
- 내장 텍스처 4장 전부 PNG
- ATLAS 쿡 결과: `Scavenger.amdl` **69 MB** (0.83초). 스킨/애니메이션은 아직
  `.amdl`에 들어가지 않으며, 베이스컬러 2장(Albedo 4K, Hair 1K)만 쿡된다.
  Normal/ORM은 GLB에 남아 있어 PBR 임포터 구현 후 바로 쓸 수 있다.

## 변환 파이프라인 (재현)

Blender는 ASCII FBX를 못 읽으므로 **Assimp 5.4**로 ASCII FBX → GLB를 먼저 만든다.
시스템에 Assimp가 없으면 Debian 패키지를 풀어서 쓸 수 있다.

```bash
# 0. 에셋 받기 + 파생 텍스처 (ORM, hair PNG)
python3 tools/fetch_fab.py --only free_nomad
python3 tools/free_nomad_textures.py

# 1. Assimp 준비 (sudo 불필요)
mkdir -p /tmp/opencode/assimp && cd /tmp/opencode/assimp
apt-get download assimp-utils libassimp5 libdraco8 libminizip1t64 libpugixml1v5
for deb in *.deb; do dpkg-deb -x "$deb" ./root; done
export LD_LIBRARY_PATH=$PWD/root/usr/lib/x86_64-linux-gnu
ASSIMP=$PWD/root/usr/bin/assimp

# 2. ASCII FBX -> GLB (cm, Z-up, PreRotation 헬퍼 노드 포함)
cd /home/kwang/Documents/git-repos/prison
SRC=assets/fab/free_nomad/Homeless_people/Free_Scavenger/FBX/Scavenger.fbx
"$ASSIMP" export "$SRC" /tmp/opencode/nomad_step0.glb -f glb2

# 3. 메시 노드의 PreRotation을 정점에 베이크 (스킨 바인드 공간과 정렬)
python3 tools/gltf_bake_meshes.py /tmp/opencode/nomad_step0.glb -o /tmp/opencode/nomad_step1.glb

# 4. cm -> m (정점·노드·애니메이션 translation·IBM translation 일괄 스케일)
python3 tools/gltf_scale.py /tmp/opencode/nomad_step1.glb --scale 0.01 -o /tmp/opencode/nomad_step2.glb

# 5. Blender: UV 1세트만 유지, 버텍스컬러 유지, PBR/헤어/눈 재질 구성, GLB 내보내기
~/App/blender-5.3.0-linux-x64/blender -b --factory-startup \
  --python tools/free_nomad_blender.py -- \
  /tmp/opencode/nomad_step2.glb assets/fab/free_nomad/Scavenger.glb

# 6. 스킨드 메시 노드를 씬 루트로 분리 (ATLAS 정적 렌더용)
python3 tools/gltf_detach_skinned.py assets/fab/free_nomad/Scavenger.glb
python3 tools/glb_png.py --in-place assets/fab/free_nomad
python3 tools/fab_report.py --problems

# 7. ATLAS 쿡
cargo run -p atlas-cook --release -- \
  assets/fab/free_nomad /tmp/opencode/cooked_final/free_nomad
```

각 단계의 이유:

- **Assimp**: Blender의 FBX 임포터는 바이너리 전용이다. Free Nomad FBX는 ASCII라
  Assimp로만 읽힌다. Assimp는 스킨·애니메이션을 보존해 GLB로 내보낸다.
- **gltf_bake_meshes.py**: FBX 익스포트가 메시 노드에 붙인 `PreRotation`(-90° X)은
  glTF 스킨에서는 무시된다. 정점을 Y-up 바인드 공간으로 회전시켜야 스킨 결과가
  바로 선다.
- **gltf_scale.py**: FBX가 cm 단위라 정점·관절·IBM·애니메이션 이동값을 모두 0.01배.
  회전과 스케일 팩터는 건드리지 않는다.
- **free_nomad_blender.py**: Assimp GLB의 재질은 텍스처 경로가 깨져 있고 UV 5세트를
  싣는다. 원본 Unity 맵으로 재질을 다시 연결하고 UV0/버텍스컬러만 남긴다.
  Blender는 스킨드 메시를 아마추어 노드 아래에 붙이므로 정적 렌더가 기울지 않게
  **gltf_detach_skinned.py**로 씬 루트로 옮긴다(스킨 명세상 메시 노드 변환은 무시되므로
  스키닝 동작은 동일하다).

## ATLAS 스킨 지원 계획

현재 상태(2026-12-15):

- `crates/atlas-asset/src/gltf.rs`: `JOINTS_0`/`WEIGHTS_0`, `skins`, `node.skin`을
  무시한다. Free Nomad는 바인드 포즈로만 들어온다.
- `crates/atlas-asset/src/model.rs`: `.amdl` v1 정점은 36바이트(position/normal/uv/
  color)이고 조인트·가중치·역바인드 행렬을 저장할 자리가 없다.
- `crates/atlas-render`: GPU 스키닝, 본 팔레트 업로드가 없다.

포맷 v2에 필요한 것:

1. **정점**: `joints: [u8; 4]`, `weights: [u8; 4]`(unorm8) 추가 → 36 → 44바이트.
   가중치 합이 255가 되도록 정규화한다.
2. **스킨 테이블**: `joints: Vec<u32>`(노드 인덱스), `inverse_bind: Vec<Mat4>`.
3. **노드**: `skin: Option<u32>` — 어떤 스킨으로 이 메시를 변형할지.
4. **임포터**: `skins[].joints`, `skins[].inverseBindMatrices`(기본값 단위행렬),
   `node.skin`, `JOINTS_0`/`WEIGHTS_0` accessor를 읽는다.
5. **렌더러**: 프레임마다 `joint_world × inverse_bind` 팔레트를 만들고, 정점 셰이더에서
   4개 조인트를 가중 합성한다. 팔레트는 UBO 또는 푸시 상수로 올린다.
6. **애니메이션**: glTF 애니메이션은 이미 노드 TRS를 움직인다. 스킨이 붙으면
   본 노드의 TRS 애니메이션이 메시를 변형한다. 별도 리타게팅은 후속 작업이다.

`MODEL_VERSION`을 2로 올리면 기존 `.amdl`은 자동 재쿡된다.

## 검증 절차

완료된 검증:

- `tools/fab_report.py`: Free Nomad 1 GLB, 11,817v / 20,922t / 3 material / 1 anim,
  스킨 1개(`!! 1 skin(s) ignored` — ATLAS 한계 표시).
- `atlas-cook`: 4 meshes, 11,817 vertices, 20,922 triangles, `.amdl` 69 MB,
  바인드 포즈 bounds X -0.65..0.65, Y -0.02..1.66, Z -0.28..0.27 (높이 1.68m).
- Blender 5.3 재임포트: Z-up으로 바로 서고(1.68m), 아마추어 51본, `Take 001`
  0..32프레임에서 메시가 정상 변형.
- Cycles 프리뷰 렌더(전신·얼굴·16프레임 포즈): 얼굴/수염/모자/후드/백팩/피부
  텍스처와 헤어 알파가 정상 표시.

스킨 지원 후 확인할 것:

1. 바인드 포즈에서 T/A-포즈가 유지되는지, `Take 001` 재생 시 팔·다리가 따라오는지.
2. 관절이 꺾일 때 메시가 찢어지거나 반대쪽으로 휘지 않는지.
3. 수감복 리텍스처: Albedo를 주황/회색으로 교체하고 크레딧에 원본을 표기한다.

## 애니메이션 소스

- Free Nomad 내장 `Take 001`: 걷기 1클립(1.33초, 32프레임). 바로 플레이어 이동
  프로토타입에 쓸 수 있다.
- **KinemIQ**(CC0, 기존 라이브러리): 걷기·앉기·일어서기 등 기본 클립. 리타게팅 필요.
- **Mixamo**(무료, Adobe 약관): 상업 사용 가능하지만 원본 애니메이션 재배포는 금지.
  게임 빌드에 넣는 것은 허용. 리타게팅 대상 리그에 맞춰 다운로드한다.

## 크레딧

Free Nomad 사용 시 게임 크레딧과 배포 README에 다음을 넣는다.

```
"Free Nomad" by Paul N — CC BY 4.0
https://www.fab.com/listings/a0074d85-ecdc-4459-b8dc-d4cc8eae179f
Changes: FBX→GLB conversion (Assimp + Blender), textures re-encoded to PNG
and repacked to ORM, prison-uniform reskin.
```
