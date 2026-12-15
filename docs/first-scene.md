# 첫 장면: 감방에서 일어나기 — ATLAS 그래픽 목표 #1

주인공이 감방 침대에 앉아 있다가 일어나, 열린 철창 너머 교도소 내부를 바라본다.
경비가 복도를 지나가고, 높은 창의 철창 사이로 햇빛이 비스듬히 들어온다.

## 우선순위 (사용자 지정)

1. **인물의 자연스러운 움직임** — 스킨드 메시, 앉기→일어서기→둘러보기, 클립 블렌딩, 시선(머리) 돌리기
2. **사실적인 재질** — PBR(메탈릭/러프니스), 노멀맵, AO, 4K 스캔 텍스처(Poly Haven / ambientCG)
3. **햇빛과 그림자** — 날카로운 철창 그림자, 볼류메트릭 빛줄기, 따뜻한 직사광 + 차가운 형광등
4. **공간의 깊이** — 다층 감방 블록, 대기 산란/안개, SSAO, 블룸, 원근감 있는 조명 대비

## 엔진(ATLAS)이 갖출 것 — 게임 무관, 재사용

| 단계 | 내용 |
|---|---|
| A. 에셋 | JPEG(baseline) / Radiance HDR 디코더, glTF PBR 재질·탄젠트·스킨, 텍스처 다운스케일·밉맵, sRGB/리니어 구분 |
| B. 렌더러 | PBR(GGX) 셰이딩, 노멀맵, 포인트/스포트 라이트, 조절 가능한 태양 그림자 영역 + 소프트 PCF, IBL(HDRI → SH), GPU 스키닝 |
| C. 후처리 | 깊이 프리패스 + SSAO, 볼류메트릭 햇빛, 블룸, 노출/ACES, 비네트·그레인, FXAA |
| D. 애니메이션 | 스켈레톤 포즈 블렌딩·크로스페이드, 다른 스켈레톤 간 리타게팅(UE↔Mixamo), 룩앳 |
| E. UI | TTF 래스터라이저(한글), 미니맵용 렌더 타깃 |

## 게임(prison)이 할 것

- 감방·복도·다층 블록 레이아웃 (모듈 지오메트리 + PBR 텍스처)
- 주인공(Vitruvian, 주황 수감복) + 경비(Vitruvian, 남색 제복) + 원경 수감자
- KinemIQ 클립 리타게팅: `Idle_sitting` → `Action_stand_up_from_sitting` → `Idle_relaxed` / `Walk_formal`
- 카메라 연출(어깨 너머), 목표 HUD, 미니맵, 조작 안내

## 에셋 매핑

| 대상 | 에셋 |
|---|---|
| 감방 프롭 | Fab **Free Prison Cell Sampler** (벙크, 변기+세면대, 철문, 매트리스, 선반) |
| 감방 구조 | Fab **PSX Prison Kit Free** (벽, 창살, 슬라이딩 문, 이층 벙크) |
| 복도 프롭 | Fab **Abandoned Prison — Horror Props** (창살문, 계단, 서치라이트, 울타리) |
| 벽 | polyhaven `concrete_block_wall` |
| 바닥 | polyhaven `concrete_floor` / `dirty_concrete` |
| 철창·문 | polyhaven `rusty_metal`, `painted_metal_shutter` |
| 침대 | polyhaven `old_bed_frame` (백업) |
| 선반 | polyhaven `Shelf_01` |
| 복도 난간/통로 | ambientCG `MetalWalkway013` |
| 낙서 | ambientCG `GraffitiSet001` |
| 하늘/환경광 | polyhaven `courtyard_4k.hdr` |
| 인물 | Fab **Free Nomad** (CC BY 4.0, 1.68m, 51본, GLB 준비 완료) / 대안 VitruvianGodot |
| 동작 | KinemIQ (UE 스켈레톤 → 리타게팅) |

Fab 에셋의 실제 파일은 `assets/fab/`에 있고, 카테고리·라이선스는
[../FAB_ASSETS.md](../FAB_ASSETS.md)에 정리되어 있다.

## 현재 엔진 격차 (2026-12-15 검증)

- **A. 에셋**: JPEG 디코더 없음 → Fab의 JPEG 베이스컬러는 `tools/glb_png.py`로 PNG
  변환해야 쿡된다. PBR 재질(노멀/러프니스/메탈니스)·탄젠트·스킨·모프타깃 미지원.
- **B. 렌더러**: base color × 태양광 + 환경광, 2048 섀도 1개. PBR/IBL/포인트 라이트/
  GPU 스키닝 없음.
- **C. 후처리**: ACES 톤매핑만. SSAO/볼류메트릭/블룸/FXAA 없음.
- **D. 애니메이션**: 노드 TRS만. 스켈레톤 포즈 블렌딩·리타게팅 없음.
- **E. UI**: 폰트 래스터라이저 있음(`atlas-render/src/font.rs`), 한글 글리프 확인 필요.

즉 이 장면을 만들려면 **A(스킨·PBR·JPEG) → B(PBR/IBL/스키닝) → C(후처리)**
순서로 ATLAS 엔진 작업이 선행되어야 한다. 그 전까지 가능한 것은 감방 프롭
정적 배치 + 태양광/섀도 검증이다.
