# Block 09 감방 철창 창문

저장소 루트에서 실행한다. Blender 5.3과 Python 3의 NumPy, Pillow를 사용한다.
프로젝트의 `tools/fetch_assets.py` 목록 중 Poly Haven의 CC0 자료
`dirty_concrete`, `gravel_concrete`, `peeling_painted_wall`, `rusty_metal`과
`factory_yard` HDRI의 4K 원본이 필요하다.

```bash
BLENDER=~/App/blender-5.3.0-linux-x64/blender
python3 tools/blender/window_maps.py
"$BLENDER" -b --factory-startup --python-exit-code 1 -P tools/blender/cell_window.py -- game
"$BLENDER" -b --factory-startup --python-exit-code 1 -P tools/blender/cell_window.py -- final
```

- `game`은 GLB를 생성한다. `assets/custom/cell_window/`에 GLB와 PNG 9장을 함께 둔다. 에셋이 없으면 게임은 기존 절차적 창문으로 돌아간다.
- `final`은 텍스처와 HDRI를 포함한 `cell_window.blend`와 `arts/renders/cell_window_final.png`를 만든다. 이 단계는 기존 파일을 덮어쓴다.
- `block`, `clay`, `neutral`, `preview`, `intro`는 각각 구도, 형상, 중립광, 아침 햇빛, 게임 인트로 시점 검수용으로 `/tmp/block09-review/`에 저장한다.
- Blender의 +Y가 감방 바깥이다. GLB는 Y축이 위로 향하며 원점은 창턱 중앙이다. 게임에서는 바닥에서 1.95m 높이에 놓인다. 창문과 뒷벽이 한 세트이고 바깥 풍경과 조명은 게임에서 별도로 그린다.
- GLB의 `steel`, `stone`, `plaster` 노드명으로 같은 이름의 색상(sRGB), 노멀(OpenGL), ORM(선형) 맵을 찾는다. 용접부와 와셔의 `oxide`는 단색이다. ORM의 R은 1로 두고 G에 거칠기, B에 금속성을 넣는다.

실시간 근접 시점을 다시 확인하려면 다음 명령으로 게임을 시작한다.

```bash
PRISON_SCENE=0 PRISON_CAM=0.236,2.133,-3.74,-0.054,2.101,-4.1 cargo run --release
```
