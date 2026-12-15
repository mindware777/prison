# Prison

감옥 수감자로 시작하는 **GTA 스타일 3D 오픈월드** 프로젝트.

- 엔진: Godot 4.6 (Forward+), PC 타겟
- 목표: GTA6에 가까운 환경 비주얼, 감옥 블록/야드에서 시작해 도시로 확장
- 현재 단계: 에셋 소싱 및 버티컬 슬라이스 준비

## 에셋

에셋은 `assets/`에 있으며 Git에 커밋하지 않는다 (용량 + 라이선스).
출처·라이선스·수동 다운로드 목록은 [ASSETS.md](ASSETS.md) 참고.

```bash
python3 tools/fetch_assets.py          # CC0 에셋 전체 다운로드 (약 2 GB)
python3 tools/fetch_assets.py --list   # 다운로드 목록 확인
```

- Poly Haven / ambientCG / KinemIQ: **CC0**
- Kenney: **CC0** 블록아웃
- VitruvianGodot: **CC0** 휴먼 (Godot 4.6)
- Quixel Megascans / Mixamo / Sonniss: 무료지만 CC0 아님 → `ASSETS.md` 참고

## 다음 단계

1. Godot 프로젝트 생성 및 `assets/` 임포트 설정
2. 감옥 야드 버티컬 슬라이스: 철망, 콘크리트, 경비등, CCTV
3. 수감자 플레이어: VitruvianGodot + KinemIQ 애니메이션
4. 낮/밤 조명 테스트 (`courtyard`, `courtyard_night` HDRI)
5. Lore 도입 후 `assets/` 마이그레이션
