# Prison

감옥 수감자로 시작하는 **GTA 스타일 3D 오픈월드** 프로젝트.

- 엔진: **ATLAS** (Rust + Vulkan 1.3), PC 타겟 — Godot 4.6에서 전환
- 목표: GTA6에 가까운 환경 비주얼, 감옥 블록/야드에서 시작해 도시로 확장
- 현재 단계: Fab 에셋 라이브러리 구축 + ATLAS GLB 임포트/쿡 검증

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
- 지원: 메시, base color 텍스처, 노드 TRS 애니메이션
- 미지원: 스킨/모프타깃, normal/roughness/metallic 텍스처, FBX
- FBX는 바이너리면 `tools/fbx_to_glb.py`(Blender), ASCII면 Assimp + 후처리 도구로 GLB 변환
- ATLAS의 PNG 전용 디코더 때문에 JPEG 베이스컬러는 `tools/glb_png.py`로 변환

## 다음 단계

1. **감방 1칸 버티컬 슬라이스**: Free Prison Cell Sampler → `atlas-cook` → 씬 배치
2. 복도/블록: PSX Cell Block + Abandoned Prison 프롭
3. 식당/세탁실/운동장/경비실 확장
4. Tokyo Takeshiba GLB(465 MB, 텍스처 압축 후) 도시 확장
5. ATLAS 스킨 임포터 + `.amdl` v2 → Free Nomad(`Take 001`)로 애니메이션 검증
6. Lore 도입 후 `assets/` 마이그레이션
