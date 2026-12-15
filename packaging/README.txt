EVERWORLD: PRISON {version} — Linux (x86_64)

Run
  ./prison

Requirements
  - A GPU and driver with Vulkan 1.3 (Mesa 23+ or a current NVIDIA/AMD driver)
  - An X11 session, or Wayland with XWayland
  - glibc {glibc} or newer, libasound2 (ALSA; PipeWire/PulseAudio work through it)
  - libcurl 4 (only to download language packs)

Your files
  Settings        ~/.config/prison/settings.cfg
  Language packs  ~/.local/share/prison/lang/
  (XDG_CONFIG_HOME / XDG_DATA_HOME are respected.)

Language
  English is built in. Other languages are downloaded from Options → Language
  and take effect after a restart, like the resolution.

Keys
  WASD move · mouse look · Shift run · E interact · 1/2/3 choose
  Esc menu · N/B next/previous scene · R restart scene · F1 HUD

Credits and licenses: CREDITS.txt and licenses/.

—

실행: ./prison
필요: Vulkan 1.3 GPU 드라이버, X11 (Wayland는 XWayland), glibc {glibc} 이상, libasound2, libcurl 4
설정은 ~/.config/prison/, 언어 팩은 ~/.local/share/prison/lang/ 에 저장된다.
한국어: 설정 → 언어에서 고르면 팩을 받아 설치하고, 재시작하면 적용된다.
